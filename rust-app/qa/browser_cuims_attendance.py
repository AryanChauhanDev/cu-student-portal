#!/usr/bin/env python3
"""Run the actual static CUIMS attendance capture asset on synthetic Chromium pages only."""
import argparse
import html
import json
import shutil
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import sync_playwright

ASSET = Path(__file__).resolve().parents[1] / "android/src/main/assets/cuims_attendance_capture.js"
STUDENTS = "https://students.cuchd.in"
UIMS = "https://uims.cuchd.in"
FOREIGN = "https://not-cuims.invalid"
GOOD_ID = '<dl><dt>Student UID</dt><dd>test001</dd><dt>Mentor UID</dt><dd>TEACH900</dd></dl>'
ROW = ("Alg &amp; Applications", "CS101", "9", "13", "69.23", "NOT_FOR_CAPTURE")
HEAD = ("Course Name", "Subject Code", "Present", "Total", "Attendance %", "Portal Token")
COLUMNS = ["Subject", "Course Code", "Present", "Total", "Attendance %"]

def table(rows=(ROW,), headers=HEAD, extra=""):
    def cells(parts, tag):
        def one(part):
            if isinstance(part, tuple):
                data, attrs = part
                return f"<{tag} {attrs}>{data}</{tag}>"
            return f"<{tag}>{part}</{tag}>"
        return "".join(one(part) for part in parts)
    return (
        f"<table {extra}><thead><tr>{cells(headers, 'th')}</tr></thead><tbody>"
        + "".join("<tr>" + cells(row, "td") + "</tr>" for row in rows) + "</tbody></table>"
    )

def fixture(contents="", title="Subject Wise Attendance", identity=GOOD_ID, pre=""):
    return f"<!doctype html><meta charset=utf-8><h1>{title}</h1>{pre}{identity}{contents}"

def error(key):
    return {"ok": False, "error": key}

def ok(origin=STUDENTS, rows=None, headers=COLUMNS, truncated=False, rejected=0):
    if rows is None:
        rows = [["Alg & Applications", "CS101", "9", "13", "69.23"]]
    return {"ok": True, "origin": origin, "studentUid": "TEST001", "tables":
            [{"headers": headers, "rows": rows}], "truncated": truncated, "rejectedRows": rejected}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chromium", default="chromium")
    arg = parser.parse_args()
    browser_binary = shutil.which(arg.chromium)
    if browser_binary is None:
        raise SystemExit("Chromium missing; no pass claim.")
    js = ASSET.read_text()
    pages = {}
    checks = []
    attempted_external = []
    observed_requests = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=browser_binary, headless=True)
        ctx = browser.new_context(service_workers="block")
        def response(route):
            url = route.request.url
            if url not in pages:
                attempted_external.append(url)
                route.abort()
                return
            observed_requests.append(urlsplit(url).path)
            route.fulfill(status=200, content_type="text/html; charset=utf-8",
                          headers={"Cache-Control": "no-store"}, body=pages[url])
        ctx.route("**/*", response)
        page = ctx.new_page()
        def case(name, body, expected, origin=STUDENTS, path=None):
            url = origin + (path or f"/fixtures/{name}")
            pages[url] = body
            page.goto(url, wait_until="domcontentloaded")
            result = page.evaluate(js)
            assert isinstance(result, str), (name, type(result))
            assert "NOT_FOR_CAPTURE" not in result and "TEACH900" not in result, name
            assert json.loads(result) == expected, (name, expected, result)
            checks.append(name)
        case("present_counts", fixture(table()), ok())
        case("legacy_host", fixture(table()), ok(origin=UIMS), UIMS)
        case("untrusted_host", fixture(table()), error("wrong_origin"), FOREIGN)
        case("look_alike_host", fixture(table()), error("wrong_origin"), "https://students.cuchd.in.fake.invalid")
        case("password_page", fixture(table(), pre='<input type=password value="FIXTURE_PASSWORD">'), error("sign_in"))
        case("code_challenge_only", fixture(table(), pre='<input aria-label="Captcha code" value="FIXTURE_CAPTCHA">'),
             error("sign_in"))
        case("auth_path", fixture(table()), error("sign_in"), path="/portal/StudentLogin.aspx")
        case("challenge_heading", fixture('<h2>Please Sign in again</h2>' + table()), error("sign_in"))
        case("missing_identity", fixture(table(), identity='<dl><dt>Mentor UID</dt><dd>test001</dd></dl>'),
             error("missing_student_uid"))
        case("hidden_identity", fixture(table(), identity='<div style="display:none">' + GOOD_ID + "</div>"),
             error("missing_student_uid"))
        case("conflicting_identity", fixture(table(), identity=GOOD_ID + '<p>Student UID: TEST002</p>'),
             error("ambiguous_student_uid"))
        case("blank_visible_identity_label", fixture(table(), identity=GOOD_ID + '<dl><dt>Student UID</dt><dd></dd></dl>'),
             error("ambiguous_student_uid"))
        wide = ('<table><thead><tr><th>Student UID</th><th>Name</th></tr></thead>'
                '<tbody><tr><td>TEST001</td><td>NOT_FOR_CAPTURE</td></tr></tbody></table>')
        case("wide_profile", fixture(table(), identity=wide), ok())
        case("inline_identity", fixture(table(), identity='<p>Student UID: test001</p>'), ok())
        hidden_row = ("Hidden subject", "PRIVATE", ("25", 'style="visibility:hidden"'), "26", "96", "NOT_FOR_CAPTURE")
        case("hidden_required_cell", fixture(table((ROW, hidden_row))), ok(truncated=True, rejected=1))
        hidden_unknown = ROW[:-1] + (("NOT_FOR_CAPTURE", 'aria-hidden="true"'),)
        case("hidden_unknown_cell", fixture(table((hidden_unknown,))), ok())
        case("hidden_table", fixture(table(extra='style="display:none"')), error("attendance_table_missing"))
        case("undisclosed_table", fixture('<details><summary>Records</summary>' + table() + "</details>"),
             error("attendance_table_missing"))
        case("ambiguous_tables", fixture(table() + table()), error("ambiguous_attendance_table"))
        case("nonattendance_title", fixture(table(), title="Marks"), error("attendance_page_unverified"))
        case("unrelated_section_under_dashboard", fixture("<h2>Marks</h2>" + table()), error("attendance_table_missing"))
        captioned = table().replace("<table >", "<table><caption>Attendance Summary</caption>", 1)
        case("explicit_attendance_caption", fixture(captioned, title="Student Home"), ok())
        case("visible_session_prompt", fixture("<p>Your session expired.</p>" + table()), error("sign_in"))
        case("duplicate_semantic_header", fixture(table((ROW[:-1] + ("9",),), headers=HEAD[:-1] + ("Attended",))),
             error("ambiguous_attendance_table"))
        case("reordered_columns", fixture(table((("15", "X101", "Valid Course", "12", "NOT_FOR_CAPTURE"),),
             headers=("Total Classes Conducted", "Subject Code", "Course Name", "Lectures Attended", "Private Data"))),
             ok(rows=[["Valid Course", "X101", "12", "15"]], headers=["Subject","Course Code","Present","Total"]))
        case("combined_code_and_raw_absent_observations", fixture(table((("SYN101: Algorithms", "20", "4", "80%"),),
             headers=("Subject Code and Name","Total Classes Conducted","Absent Lectures","Attendance (%)"))),
             ok(rows=[["Algorithms","SYN101","20","4","80%"]], headers=["Subject","Course Code","Total","Absent","Attendance %"]))
        case("percent_only_not_fabricated_counts", fixture(table((("Synthetic Course", "0%"),),
             headers=("Course", "Attendance (%)"))),
             ok(rows=[["Synthetic Course","0%"]],headers=["Subject","Attendance %"]))
        bad_rows = (
            ("Missing Score", "CS102", "", "13", "69.23", "NOT_FOR_CAPTURE"),
            ("Invalid Percent", "CS103", "13", "18", "111%", "NOT_FOR_CAPTURE"),
            ("Injected &lt;script&gt;", "CS104", "13", "18", "72.23", "NOT_FOR_CAPTURE"),
            ("Embedded controls", "CS105", '<input type=text name=x value="NOT_FOR_CAPTURE">8', "13", "61", "NOT_FOR_CAPTURE"),
        )
        case("invalid_or_unrelated_fields", fixture(table((ROW,) + bad_rows)),
             ok(truncated=True, rejected=4))
        case("bound_row_count", fixture(table(tuple((f"Measure {i}", f"CO{i}", "0", "13", "0", "NOT_FOR_CAPTURE")
             for i in range(201)))), ok(rows=[[f"Measure {i}", f"CO{i}", "0", "13", "0"] for i in range(200)],
                                       truncated=True))
        contents = '<iframe srcdoc="' + html.escape(fixture(table()), quote=True) + '"></iframe>'
        case("ignore_same_origin_iframe", fixture(contents, identity=""), error("missing_student_uid"))
        assert len(page.frames) == 2
        assert json.loads(page.frames[1].evaluate(js)) == error("not_main_frame")
        checks.append("explicit_subframe_denial")
        case("exact_page_shape_excludes_auth_widget", fixture(table(), pre='<input name="userid" value="FIXTURE_USER">'),
             error("sign_in"))
        assert not attempted_external, attempted_external
        print(json.dumps({"passed": len(checks), "fixtures": checks, "external_requests": 0,
                          "synthetic_intercepts": len(observed_requests), "chromium": browser.version}))
        browser.close()

if __name__ == "__main__":
    main()
