#!/usr/bin/env python3
"""Offline synthetic Chromium -> actual CUIMS JS -> real JNI -> reopened SQLite."""
import argparse
from contextlib import closing
import json
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile

from playwright.sync_api import sync_playwright


HERE = Path(__file__).resolve().parent
APP = HERE.parents[1]
CLASS = "com.aryan.custudentportal.rustpreview.MainActivity"
ORIGIN = "https://students.cuchd.in"
URL = ORIGIN + "/fixtures/manual-attendance"
UID_A = "QAFIXTURE001"
UID_B = "QAFIXTURE002"
HTML = f"""<!doctype html><html lang="en"><meta charset="utf-8">
<h1>Subject Wise Attendance</h1>
<dl><dt>Student UID</dt><dd id="fixture-uid">{UID_A}</dd><dt>Mentor UID</dt><dd>MENTORNOTCAPTURED88</dd></dl>
<table><thead><tr><th>Subject</th><th>Present</th><th>Total</th><th>Attendance %</th><th>Unrelated</th></tr></thead>
<tbody><tr><td>Synthetic Art</td><td id="attended">8</td><td>10</td><td id="percent">80%</td>
<td>PRIVATE_SYNTHETIC_CELL</td></tr>
<tr><td>Synthetic Science</td><td>0</td><td>5</td><td>0%</td><td>PRIVATE_SYNTHETIC_CELL</td></tr>
<tr hidden><td>HIDDEN_SYNTHETIC_COURSE</td><td>5</td><td>6</td><td>83%</td><td>PRIVATE_SYNTHETIC_CELL</td></tr>
</tbody></table></html>"""


def capture(chromium, root):
    script = (APP / "android/src/main/assets/cuims_attendance_capture.js").read_text()
    external_attempts = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=chromium, headless=True)
        ctx = browser.new_context(service_workers="block")
        def intercept(route):
            if route.request.url != URL:
                external_attempts.append(route.request.url)
                route.abort()
                return
            route.fulfill(status=200, content_type="text/html; charset=utf-8", body=HTML,
                          headers={"Cache-Control": "no-store"})
        ctx.route("**/*", intercept)
        page = ctx.new_page()
        response = page.goto(URL, wait_until="domcontentloaded")
        if response is None or response.status != 200:
            raise RuntimeError("synthetic official-origin page was not intercepted")
        def payload(uid, present, percentage):
            wire = page.evaluate(script)
            observed = json.loads(wire)
            expected = {
                "ok": True, "origin": ORIGIN, "studentUid": uid, "truncated": False, "rejectedRows": 0,
                "tables": [{"headers": ["Subject", "Present", "Total", "Attendance %"],
                            "rows": [["Synthetic Art", present, "10", percentage],
                                     ["Synthetic Science", "0", "5", "0%"]]}],
            }
            if observed != expected:
                raise AssertionError("actual capture asset did not return the exact visible sanitized fixture")
            return wire
        first = payload(UID_A, "8", "80%")
        fresh = payload(UID_A, "8", "80%")
        if fresh.encode() != first.encode():
            raise AssertionError("fresh capture did not match the unchanged synthetic document")
        page.eval_on_selector("#attended", "(n) => n.textContent = '9'")
        page.eval_on_selector("#percent", "(n) => n.textContent = '90%'")
        altered = payload(UID_A, "9", "90%")
        page.eval_on_selector("#attended", "(n) => n.textContent = '8'")
        page.eval_on_selector("#percent", "(n) => n.textContent = '80%'")
        page.eval_on_selector("#fixture-uid", f"(n) => n.textContent = '{UID_B}'")
        other = payload(UID_B, "8", "80%")
        version = browser.version
        ctx.close()
        browser.close()
    if external_attempts:
        raise AssertionError("unexpected document requests were blocked by the offline fixture")
    paths = []
    for name, wire in zip(("first", "fresh-wrapped", "altered", "other-account"),
                          (first, json.dumps(fresh), altered, other), strict=True):
        item = root / (name + ".json")
        item.write_text(wire, encoding="utf-8")
        paths.append(item)
    return version, paths


def verify_sqlite(root):
    # Reopen the real Rust-created academic database read-only after JVM exit.
    saved = root / "saved"
    candidates = list(saved.glob("cuims-*.sqlite"))
    if len(candidates) != 1 or list(saved.glob("academic-*.db")):
        raise AssertionError("expected one CUIMS-only account database and no mixed legacy store")
    with closing(sqlite3.connect(candidates[0].resolve().as_uri() + "?mode=ro", uri=True)) as connection:
        if (connection.execute("PRAGMA application_id").fetchone() != (0x43554F31,)
                or connection.execute("SELECT slot,length(binding) FROM cuims_authority").fetchall() != [(1, 16)]):
            raise AssertionError("reopened database is not an owner-bound CUIMS authority store")
        actual = connection.execute(
            "SELECT name,baseAttended,baseTotal,source FROM subjects ORDER BY name"
        ).fetchall()
        if actual != [("Synthetic Art", 8, 10, "cuims-webview"),
                      ("Synthetic Science", 0, 5, "cuims-webview")]:
            raise AssertionError("reopened SQLite rows differ from reviewed totals")
        observations = connection.execute("SELECT at,source,detail,count FROM sync_log").fetchall()
        if (len(observations) != 1 or observations[0][0] <= 0
                or observations[0][1:] != ("cuims-webview", ",Attendance,", 2)):
            raise AssertionError("expected one real attendance save receipt, count 2")
    for case in ("edited", "other_account", "next_generation", "other_origin", "cancelled", "closed"):
        if not (root / case).is_dir() or any((root / case).iterdir()):
            raise AssertionError(f"{case}: unexpected filesystem writes")


def main():
    opt = argparse.ArgumentParser(description=__doc__)
    opt.add_argument("--library", type=Path, required=True, help="Exact cargo build --features host-jni-qa libcu_portal.so")
    opt.add_argument("--chromium", required=True)
    opt.add_argument("--java", default="java")
    opt.add_argument("--javac", default="javac")
    opt.add_argument("--ecj", type=Path, help="Optional local ECJ jar instead of javac")
    ns = opt.parse_args()
    library = ns.library.resolve(strict=True)
    command_java = shutil.which(ns.java)
    command_javac = shutil.which(ns.javac) if ns.ecj is None else None
    chromium = shutil.which(ns.chromium)
    if not command_java or not chromium or (ns.ecj is None and not command_javac):
        opt.error("local headless Chromium and Java + javac (or ECJ) are required; no pass recorded")
    with tempfile.TemporaryDirectory(prefix="cu-attendance-jni-qa-") as path:
        tmp = Path(path)
        version, files = capture(chromium, tmp)
        classes = tmp / "classes"
        classes.mkdir(mode=0o700)
        source = HERE / "MainActivity.java"
        compiler = ((command_java, "-jar", str(ns.ecj.resolve(strict=True)), "-17")
                    if ns.ecj else (command_javac, "--release", "17"))
        subprocess.run((*compiler, "-encoding", "UTF-8", "-d", str(classes), str(source)),
                       check=True, timeout=45)
        root = tmp / "isolated-no-backup"
        root.mkdir(mode=0o700)
        result = subprocess.run((command_java, "-cp", str(classes), CLASS, str(library),
                                 str(root), *map(str, files)), text=True, capture_output=True, timeout=45)
        if result.returncode != 0:
            if result.stderr:
                print(result.stderr)
            raise RuntimeError("actual Java ↔ Rust JNI acceptance failed")
        summary = re.fullmatch(r"AttendanceJniHost: (\d+) checks passed", result.stdout.strip())
        if not summary or not int(summary[1]):
            raise RuntimeError("missing JVM fixture receipt")
        verify_sqlite(root)
        print(json.dumps({"surface": "synthetic Chromium + desktop JVM + real Rust JNI and SQLite",
                          "chromium": version, "capture_samples": 4, "jvm_checks": int(summary[1]),
                          "external_requests": 0, "persisted_rows": 2, "save_receipts": 1,
                          "denied_sandboxes_untouched": 6}))


if __name__ == "__main__":
    main()
