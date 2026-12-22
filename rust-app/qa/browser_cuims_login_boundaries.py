#!/usr/bin/env python3
"""Use the real section asset against intercepted, synthetic CUIMS DOM only."""
import argparse
import html
import json
from pathlib import Path

from playwright.sync_api import sync_playwright

ORIGIN = "https://students.cuchd.in"
UID = '<dl><dt>Student UID</dt><dd>TEST001</dd></dl>'
MARKS = """<h2>Internal Marks</h2>
<table><thead><tr><th>Course Name</th><th>Course Code</th><th>Exam</th><th>Obtained</th><th>Max Marks</th></tr></thead>
<tbody><tr><td>Sample Course</td><td>CS101</td><td>Mid Term</td><td>9</td><td>10</td></tr></tbody></table>"""
HIDDEN_CONTROLS = """
<input type="hidden" name="uid" value="DO_NOT_READ">
<div hidden><input type="password" value="DO_NOT_READ"></div>
<div style="display:none"><input name="CaptchaAnswer" value="DO_NOT_READ"></div>
<div style="visibility:hidden"><input autocomplete="one-time-code" value="DO_NOT_READ"></div>
<div style="opacity:0"><input autocomplete="username" value="DO_NOT_READ"></div>
"""
CAPTCHA = '<input aria-label="Captcha code" value="DO_NOT_READ">'
ASSET = Path(__file__).resolve().parents[1] / "android/src/main/assets/cuims_visible_section.js"


def page(body, identity=UID):
    return f"<!doctype html><meta charset=utf-8><h1>Dashboard</h1>{identity}{body}"


def frame(body, visible=True):
    return '<iframe ' + ("" if visible else "hidden ") + 'srcdoc="' + html.escape(body, quote=True) + '"></iframe>'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chromium", required=True)
    args = parser.parse_args()
    expression = "args => (" + ASSET.read_text() + ")(...args)"
    sources, external, passed = {}, [], []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.chromium, headless=True)
        context = browser.new_context(service_workers="block")

        def intercept(route):
            content = sources.get(route.request.url)
            if content is None:
                external.append(route.request.url)
                route.abort()
            else:
                route.fulfill(status=200, content_type="text/html; charset=utf-8", body=content)

        context.route("**/*", intercept)
        tab = context.new_page()

        def check(name, body, *, action="identity", error=None, path=None, focus=None):
            url = ORIGIN + (path or "/fixtures/" + name)
            sources[url] = body
            tab.goto(url, wait_until="load")
            if focus:
                tab.locator(focus).focus()
            raw = tab.evaluate(expression, [action, None if action == "identity" else "marks", ORIGIN])
            actual = json.loads(raw)
            assert "DO_NOT_READ" not in raw, (name, actual)
            if error:
                assert actual == {"ok": False, "error": error}, (name, actual)
            else:
                assert actual.get("ok") is True and actual.get("origin") == ORIGIN and actual.get("studentUid") == "TEST001", (name, actual)
                if action == "capture":
                    assert actual["section"] == "marks" and len(actual["tables"]) == 1, (name, actual)
                if action == "link":
                    assert actual["route"] == "/student/academic/InternalMarks.aspx", (name, actual)
            passed.append(name)

        check("identity_with_hidden_server_and_dialog_controls", page(HIDDEN_CONTROLS))
        check("capture_with_hidden_controls", page(HIDDEN_CONTROLS + MARKS), action="capture")
        check("link_with_hidden_controls", page(HIDDEN_CONTROLS + '<nav><a href="/student/academic/InternalMarks.aspx">Internal Marks</a></nav>'), action="link")
        check("hidden_inputs_do_not_supply_student_identity", page(HIDDEN_CONTROLS, identity=""), error="missing_student_uid")
        check("hidden_credentials_do_not_override_main_account_mismatch", page(HIDDEN_CONTROLS + '<p>Student UID: TEST002</p>'), error="ambiguous_student_uid")
        check("visible_password", page('<input type="password" value="DO_NOT_READ">'), error="sign_in")
        check("visible_uid_prompt", page('<input name="uid" value="DO_NOT_READ">'), error="sign_in")
        check("visible_otp", page('<input autocomplete="one-time-code" value="DO_NOT_READ">'), error="sign_in")
        check("visible_captcha", page(CAPTCHA), error="sign_in")
        check("aria_hidden_but_rendered", page('<div aria-hidden="true">' + CAPTCHA + '</div>'), error="sign_in")
        check("visible_child_overrides_hidden_visibility", page('<div style="visibility:hidden"><input name="uid" style="visibility:visible" value="DO_NOT_READ"></div>'), error="sign_in")
        check("transparent_but_focused_credential", page('<input id="activeSecret" type="password" style="opacity:0" value="DO_NOT_READ">'), focus="#activeSecret", error="sign_in")
        check("visible_same_origin_frame_challenge", page(frame(page(CAPTCHA, identity=""))), error="sign_in")
        check("hidden_control_inside_visible_same_origin_frame", page(frame(page(HIDDEN_CONTROLS, identity=""))))
        check("challenge_in_hidden_frame_does_not_redirect", page(frame(page(CAPTCHA, identity=""), visible=False)))
        check("same_origin_child_identity_cannot_admit", page(frame(page(HIDDEN_CONTROLS)), identity=""), error="missing_student_uid")
        check("sign_in_path_still_rejected", page(HIDDEN_CONTROLS), path="/portal/StudentLogin.aspx", error="sign_in")
        check("visible_expired_session_prompt_still_rejected", page("<p>Your session has expired.</p>"), error="sign_in")
        context.close()
        browser.close()
    assert not external, external
    print(json.dumps({"passed": len(passed), "external_requests": 0, "checks": passed}))


if __name__ == "__main__":
    main()
