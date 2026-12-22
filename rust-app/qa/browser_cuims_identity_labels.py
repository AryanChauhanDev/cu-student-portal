#!/usr/bin/env python3
"""Test the packaged identity extractors with synthetic, locally served pages only."""
import argparse
import html
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

ASSETS = Path(__file__).resolve().parents[1] / "android/src/main/assets"
ORIGIN = "https://students.cuchd.in"
UID = "QA001234"
OTHER = "QA005678"
PAIR = f"<span>Student UID:</span><span>{UID}</span>"
TABLE = (
    "<table><thead><tr><th>Course Name</th><th>Present</th><th>Total</th></tr></thead>"
    "<tbody><tr><td>Fixture Physics</td><td>3</td><td>4</td></tr></tbody></table>"
)
LINK = '<nav><a href="/student/academic/InternalMarks.aspx">Internal Marks</a></nav>'


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--chromium", required=True)
    args.add_argument("--assets", type=Path, default=ASSETS, help="Override only to demonstrate an old baseline.")
    opts = args.parse_args()
    section = "args => (" + (opts.assets / "cuims_visible_section.js").read_text() + ")(...args)"
    attendance = (opts.assets / "cuims_attendance_capture.js").read_text()
    cases = [
        ("paired_span_colon", PAIR, None),
        ("paired_definition_colon", f"<dl><dt>Student UID:</dt><dd>{UID}</dd></dl>", None),
        ("paired_table_colon", f"<table><tr><th>Student UID:</th><td>{UID}</td></tr></table>", None),
        ("paired_long_label_colon", f"<span>Student University ID:</span><span>{UID.lower()}</span>", None),
        ("existing_colonless_pair", f"<dl><dt>Student UID</dt><dd>{UID}</dd></dl>", None),
        ("existing_inline_uid", f"<p>Student UID: {UID.lower()}</p>", None),
        ("blank_value", "<dl><dt>Student UID:</dt><dd></dd></dl>", "ambiguous_student_uid"),
        ("hidden_value", f"<span>Student UID:</span><span hidden>{UID}</span>", "ambiguous_student_uid"),
        ("editable_value", f'<span>Student UID:</span><span contenteditable="true">{UID}</span>', "ambiguous_student_uid"),
        ("linked_value", f'<span>Student UID:</span><a href="/profile">{UID}</a>', "ambiguous_student_uid"),
        ("missing_adjacent_value", "<dl><dt>Student UID:</dt></dl>", "ambiguous_student_uid"),
        ("invalid_inline_not_rescued", f'<span>Student UID: not an id</span><span>{UID}</span>', "ambiguous_student_uid"),
        ("wrong_second_value", PAIR + f"<p>Student UID: {OTHER}</p>", "ambiguous_student_uid"),
        ("blank_second_label_not_ignored", PAIR + "<dl><dt>Student UID:</dt><dd></dd></dl>", "ambiguous_student_uid"),
        ("bare_uid_not_enough", f"<span>UID:</span><span>{UID}</span>", "missing_student_uid"),
        ("mentor_id_not_enough", f"<span>Mentor UID:</span><span>{UID}</span>", "missing_student_uid"),
        ("hidden_identity_not_enough", f'<div hidden>{PAIR}</div>', "missing_student_uid"),
        ("child_identity_not_enough", '<iframe srcdoc="' + html.escape(PAIR, quote=True) + '"></iframe>', "missing_student_uid"),
        ("visible_password_stays_blocked", PAIR + '<input type="password">', "sign_in"),
    ]
    fixtures = {
        ORIGIN + "/fixtures/" + case: f"<!doctype html>{identity}<h1>Subject Wise Attendance</h1>{TABLE}{LINK}"
        for case, identity, _ in cases
    }
    external = []
    checks = []
    with sync_playwright() as pw:
        with pw.chromium.launch(executable_path=opts.chromium, headless=True) as browser:
            context = browser.new_context(service_workers="block")
            def route_request(route):
                payload = fixtures.get(route.request.url)
                if payload is None:
                    external.append(route.request.url)
                    route.abort()
                else:
                    route.fulfill(content_type="text/html", body=payload)
            context.route("**/*", route_request)
            tab = context.new_page()
            for case, _, error in cases:
                tab.goto(ORIGIN + "/fixtures/" + case)
                replies = {
                    "identity": json.loads(tab.evaluate(section, ["identity", None, ORIGIN])),
                    "auto_attendance": json.loads(tab.evaluate(section, ["capture", "attendance", ORIGIN])),
                    "auto_marks_link": json.loads(tab.evaluate(section, ["link", "marks", ORIGIN])),
                    "manual_review": json.loads(tab.evaluate(attendance)),
                }
                for action, reply in replies.items():
                    if error:
                        assert reply == {"ok": False, "error": error}, (case, action, reply)
                    else:
                        assert reply["ok"] and reply["studentUid"] == UID and reply["origin"] == ORIGIN, (case, action, reply)
                        if action == "auto_marks_link":
                            assert reply["route"] == "/student/academic/InternalMarks.aspx", reply
                        if action in {"auto_attendance", "manual_review"}:
                            assert reply["tables"][0]["rows"] == [["Fixture Physics", "3", "4"]], reply
                    checks.append((case, action))
    assert not external, external
    print(json.dumps({"checks": len(checks), "cases": len(cases), "outside_fixture_requests": 0}))


if __name__ == "__main__":
    main()
