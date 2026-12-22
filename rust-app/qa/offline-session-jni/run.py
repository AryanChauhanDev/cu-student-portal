#!/usr/bin/env python3
"""Real host JNI/SQLite offline read gate; OS success is explicitly simulated."""
import argparse
from contextlib import closing
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
MATCH = "com.aryan.custudentportal.rustpreview.MainActivity"
fixture_source = HERE.parent / "attendance-jni/run.py"
spec = spec_from_file_location("known_manual_capture_fixture", fixture_source)
capture_module = module_from_spec(spec)
spec.loader.exec_module(capture_module)


def verify_storage(root):
    for label in ("first", "different"):
        scope = root / label
        files = list(scope.glob("cuims-*.sqlite"))
        if (len(files) != 1 or not re.fullmatch(r"cuims-[0-9a-f]{32}\.sqlite", files[0].name)
                or files[0].is_symlink() or any(scope.glob("academic-*"))
                or any(scope.glob("cuims-*.sqlite-*"))):
            raise AssertionError("expected one owner-bound CUIMS database, without mixed cache or sidecars")
        with closing(sqlite3.connect(files[0].resolve().as_uri() + "?mode=ro", uri=True)) as db:
            if (db.execute("SELECT slot, lower(hex(binding)) FROM cuims_authority").fetchall()
                    != [(1, files[0].stem.removeprefix("cuims-"))]
                    or db.execute("PRAGMA application_id").fetchone() != (0x43554F31,)
                    or db.execute("PRAGMA journal_mode").fetchone() != ("delete",)):
                raise AssertionError("SQLite file is not the exact CUIMS owner namespace")
            rows = db.execute("SELECT name,baseAttended,baseTotal,source FROM subjects ORDER BY name").fetchall()
            if rows != [("Synthetic Art", 8, 10, "cuims-webview"), ("Synthetic Science", 0, 5, "cuims-webview")]:
                raise AssertionError("unexpected post-read SQLite contents")
            if db.execute("SELECT source,detail,count FROM sync_log").fetchall() != [("cuims-webview", ",Attendance,", 2)]:
                raise AssertionError("expected one real seed receipt, no offline read receipt or mutation")
    if any((root / "unbound").iterdir()):
        raise AssertionError("offline unlock created state without a confirmed account")


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--library", type=Path, required=True)
    args.add_argument("--chromium", required=True)
    args.add_argument("--java", default="java")
    args.add_argument("--javac", default="javac")
    args.add_argument("--require-subjects", action="store_true", help="Fail independently on missing Subjects parity")
    ns = args.parse_args()
    library = ns.library.resolve(strict=True)
    java, javac, browser = map(shutil.which, (ns.java, ns.javac, ns.chromium))
    if not java or not javac or not browser:
        args.error("local Java/JDK and Chromium required")
    with tempfile.TemporaryDirectory(prefix="cu-offline-session-jni-") as stage:
        tmp = Path(stage)
        chromium, paths = capture_module.capture(browser, tmp)
        first, verified, _, second = paths
        wrapped_second = tmp / "other-wrapped.json"
        wrapped_second.write_text(json.dumps(second.read_text(encoding="utf-8")), encoding="utf-8")
        out = tmp / "class"
        out.mkdir(mode=0o700)
        subprocess.run((javac, "--release", "17", "-d", str(out), str(HERE / "MainActivity.java"), str(HERE.parent / "explicit-pin-fixture/NativePinPrompt.java")),
                       check=True, timeout=40)
        private = tmp / "private"
        private.mkdir(mode=0o700)
        process = subprocess.run((java, "-cp", str(out), MATCH, str(library), str(private),
                                  *map(str, (first, verified, second, wrapped_second))),
                                 text=True, capture_output=True, timeout=40)
        if process.returncode:
            if process.stderr:
                print(process.stderr)
            raise RuntimeError("actual offline read JNI was not verified")
        count = re.fullmatch(r"OfflineSessionJni: (\d+) checks passed; subjects=(true|false); sqlite-sidecars=(\d+)", process.stdout.strip())
        if not count or not int(count[1]) or int(count[3]) != 0:
            raise RuntimeError("host read receipt missing")
        verify_storage(private)
        subjects = count[2] == "true"
        print(json.dumps({
            "surface": "synthetic Chromium / desktop JVM / Rust JNI / read-only SQLite",
            "chromium": chromium, "jvm_checks": int(count[1]), "simulated_os_verification": True,
            "actual_android_credential_proof": False, "persistent_db_or_registry_mutation": False,
            "new_sqlite_wal_or_shm_sidecars": int(count[3]),
            "verified_seed_rows": 4, "read_seed_accounts": 1, "preserved_seed_accounts": 2,
            "external_requests": 0, "subjects_route_renders_saved_rows": subjects,
        }))
        if ns.require_subjects and not subjects:
            raise SystemExit("Subjects parity incomplete: unlocked stored subjects do not render at the Subjects route.")


if __name__ == "__main__":
    main()
