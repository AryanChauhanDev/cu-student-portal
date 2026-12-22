#!/usr/bin/env python3
"""Bounded pre-identity Profile discovery. Synthetic intercepted pages only."""
import argparse
import html
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

ASSETS = Path(__file__).resolve().parents[1] / "android/src/main/assets"
ORIGIN = "https://students.cuchd.in"
PATH = "/student/frmStudentProfile.aspx"
UID = "QA001234"
OTHER = "QA005678"
IDENTITY = f"<p>Student UID: {UID}</p>"
LINK = f'<nav><a href="{PATH}">My Profile</a></nav>'

def anchor(href=PATH, label="My Profile", attrs=""):
    return f'<nav><a href="{html.escape(href, quote=True)}" {attrs}>{label}</a></nav>'

def frame(body):
    return '<iframe srcdoc="' + html.escape(body, quote=True) + '"></iframe>'

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chromium", required=True)
    parser.add_argument("--assets", type=Path, default=ASSETS)
    opts = parser.parse_args()
    script = "args => (" + (opts.assets / "cuims_visible_section.js").read_text() + ")(...args)"
    success = {"ok": True, "origin": ORIGIN, "section": "profile", "path": PATH}
    unavailable = {"ok": False, "error": "section_unavailable"}
    cases = []
    def add(name, body, error=None, path=PATH, url=None, origin=ORIGIN, section="profile"):
        reply = {"ok": False, "error": error} if error else dict(success, origin=origin, path=path)
        cases.append((name, body, reply, url or ORIGIN + "/student/dashboard.aspx", origin, section))
    add("observed_historical_profile", LINK)
    add("observed_same_origin_absolute", anchor(ORIGIN + PATH))
    add("observed_relative_profile", anchor("frmStudentProfile.aspx"))
    add("webforms_wrapper_is_not_submitted", '<form method="post">' + LINK + '</form>')
    add("exact_duplicate_link_one_route", LINK + LINK)
    add("uppercase_exact_historical_leaf", anchor("/student/FRMSTUDENTPROFILE.ASPX"), path="/student/FRMSTUDENTPROFILE.ASPX")
    add("older_exact_account_details", anchor("/UIMS/frmAccountStudentDetails.aspx"), path="/UIMS/frmAccountStudentDetails.aspx")
    add("older_path_not_general_directory", anchor("/UIMS/MyProfile.aspx"), "section_unavailable")
    add("older_path_not_relocated", anchor("/student/frmAccountStudentDetails.aspx"), "section_unavailable")
    add("older_path_not_extensionless", anchor("/UIMS/frmAccountStudentDetails"), "section_unavailable")
    add("old_safe_profile_path", anchor("/student/MyProfile.aspx"), path="/student/MyProfile.aspx")
    add("old_normalized_profile_path", anchor("/student/my-profile.aspx"), path="/student/my-profile.aspx")
    add("other_official_origin", anchor(PATH), url="https://uims.cuchd.in/student/dashboard.aspx", origin="https://uims.cuchd.in")
    add("inactive_template_password", LINK + '<section hidden><input type="password" value="SENTINEL-DO-NOT-READ"></section>')
    add("invisible_identity_not_used", LINK + f'<p hidden>Student UID: {UID}</p>')
    add("hidden_link_not_observed", '<div hidden>' + LINK + '</div>', "section_unavailable")
    add("closed_navigation_not_opened", '<nav><details><summary>Academics</summary>' + LINK + '</details></nav>', "section_unavailable")
    add("aria_hidden_link", anchor(attrs='aria-hidden="true"'), "section_unavailable")
    add("opacity_zero", anchor(attrs='style="opacity:0"'), "section_unavailable")
    add("display_none", anchor(attrs='style="display:none"'), "section_unavailable")
    add("inert_navigation", '<div inert>' + LINK + '</div>', "section_unavailable")
    add("editable_navigation", '<div contenteditable="true">' + LINK + '</div>', "section_unavailable")
    add("no_visible_label", anchor(label="", attrs='aria-label="My Profile"'), "section_unavailable")
    add("unrelated_label", anchor(label="Account settings"), "section_unavailable")
    add("mentor_profile_label", anchor(label="Mentor Profile"), "section_unavailable")
    add("href_javascript_not_called", anchor("javascript:__doPostBack('profile','')"), "section_unavailable")
    add("postback_handler_not_called", anchor(attrs='onclick="__doPostBack(1,2)"'), "section_unavailable")
    add("other_event_not_called", anchor(attrs='onpointerdown="__doPostBack(1,2)"'), "section_unavailable")
    add("post_button_not_submitted", '<form method="post"><button formaction="' + PATH + '">My Profile</button></form>', "section_unavailable")
    add("static_button_not_supported", '<button type="button" data-href="' + PATH + '">My Profile</button>', "section_unavailable")
    add("anchor_data_method_rejected", anchor(attrs='data-method="post"'), "section_unavailable")
    add("conflicting_destination", anchor(attrs='data-href="/account/delete"'), "section_unavailable")
    add("anchor_role_button", anchor(attrs='role="button"'), "section_unavailable")
    add("disabled_navigation", anchor(attrs='aria-disabled="true"'), "section_unavailable")
    add("download_navigation", anchor(attrs='download'), "section_unavailable")
    add("new_window", anchor(attrs='target="_blank"'), "section_unavailable")
    add("control_inside_link", anchor(label='My Profile<input value="SENTINEL-DO-NOT-READ">'), "section_unavailable")
    add("foreign_origin", anchor("https://example.invalid" + PATH), "section_unavailable")
    add("other_official_origin_not_same_origin", anchor("https://uims.cuchd.in" + PATH), "section_unavailable")
    add("protocol_relative", anchor("//students.cuchd.in" + PATH), "section_unavailable")
    add("http_downgrade", anchor("http://students.cuchd.in" + PATH), "section_unavailable")
    add("userinfo_url", anchor("https://guest@students.cuchd.in" + PATH), "section_unavailable")
    add("base_href_not_followed", '<base href="https://example.invalid/">' + LINK, "section_unavailable")
    add("query_not_accepted", anchor(PATH + "?mode=edit"), "section_unavailable")
    add("fragment_not_accepted", anchor(PATH + "#profile"), "section_unavailable")
    add("encoded_route_not_accepted", anchor("/student/%66rmStudentProfile.aspx"), "section_unavailable")
    add("path_traversal_not_normalized", anchor("/student/../student/frmStudentProfile.aspx"), "section_unavailable")
    add("relative_dot_not_normalized", anchor("./frmStudentProfile.aspx"), "section_unavailable")
    add("backslash_not_normalized", anchor("/student/" + chr(92) + "frmStudentProfile.aspx"), "section_unavailable")
    add("duplicate_slash_not_normalized", anchor("/student//frmStudentProfile.aspx"), "section_unavailable")
    add("noncanonical_directory", anchor("/admin/frmStudentProfile.aspx"), "section_unavailable")
    add("too_many_directories", anchor("/student/student/student/student/student/frmStudentProfile.aspx"), "section_unavailable")
    add("historical_alias_requires_aspx", anchor("/student/frmStudentProfile"), "section_unavailable")
    add("historical_alias_not_hyphen_normalized", anchor("/student/frm-student-profile.aspx"), "section_unavailable")
    add("historical_alias_not_underscore_normalized", anchor("/student/frm_student_profile.aspx"), "section_unavailable")
    add("edit_profile_not_allowed", anchor("/student/EditProfile.aspx"), "section_unavailable")
    add("same_current_path", LINK, "section_unavailable", url=ORIGIN + PATH)
    add("same_current_case_folded", LINK, "section_unavailable", url=ORIGIN + PATH.upper())
    add("two_distinct_safe_routes", LINK + anchor("/student/MyProfile.aspx"), "ambiguous_section")
    add("missing_link", "<h1>Dashboard</h1>", "section_unavailable")
    add("visible_password", LINK + '<input type="password" value="SENTINEL-DO-NOT-READ">', "sign_in")
    add("visible_uid_input", LINK + '<input name="uid" value="SENTINEL-DO-NOT-READ">', "sign_in")
    add("visible_captcha", LINK + '<input name="captcha" value="SENTINEL-DO-NOT-READ">', "sign_in")
    add("visible_challenge", LINK + '<p>Enter your UID</p>', "sign_in")
    add("auth_path", LINK, "sign_in", url=ORIGIN + "/Login.aspx")
    add("child_sign_in", LINK + frame('<input type="password" value="SENTINEL-DO-NOT-READ">'), "sign_in")
    add("identity_already_visible", LINK + IDENTITY, "identity_already_visible")
    add("child_identity_not_bootstrap_authority", LINK + frame(IDENTITY), "identity_already_visible")
    add("conflicting_top_identity", LINK + IDENTITY + f'<p>Student UID: {OTHER}</p>', "ambiguous_student_uid")
    add("conflicting_child_identity", LINK + IDENTITY + frame(f'<p>Student UID: {OTHER}</p>'), "ambiguous_student_uid")
    add("malformed_identity", LINK + '<p>Student UID: not an identity</p>', "ambiguous_student_uid")
    add("child_profile_link_not_used", frame(LINK), "section_unavailable")
    add("link_limit", LINK * 601, "capture_limit")
    def collapsed(contents=LINK, controller="Academics", ref="#fixtureAcademic", target_id="fixtureAcademic", extra="", sidebar_attrs=""):
        return ('<style>.collapse{display:none}</style><div id="uims_sidebar" ' + sidebar_attrs + '><ul id="menu-content">'
            + '<li data-toggle="collapse" data-target="' + ref + '"><a class="a-uims-nav" href="javascript:void(0);">' + controller + '</a></li>'
            + '<ul id="' + target_id + '" class="sub-menu collapse" ' + extra + '>' + contents + '</ul></ul></div>')
    metadata_link = '<li><a class="a-uims-nav" href="' + PATH + '">My Profile</a></li>'
    add("collapsed_static_navigation_metadata", collapsed(metadata_link))
    add("collapsed_aria_hidden_target_metadata", collapsed(metadata_link, extra='aria-hidden="true"'))
    add("collapsed_without_visible_controller", collapsed(metadata_link).replace('<li data-toggle', '<li style="display:none" data-toggle'), "section_unavailable")
    add("collapsed_unknown_controller", collapsed(metadata_link, controller="Data records"), "section_unavailable")
    add("collapsed_mismatched_target", collapsed(metadata_link, ref="#other"), "section_unavailable")
    add("collapsed_duplicate_target", collapsed(metadata_link) + '<ul id="fixtureAcademic"></ul>', "section_unavailable")
    add("collapsed_duplicate_controller", collapsed(metadata_link).replace('</ul></div>', '<li data-toggle="collapse" data-target="#fixtureAcademic">Academics</li></ul></div>'), "section_unavailable")
    add("collapsed_not_immediate_sibling", collapsed(metadata_link).replace('</li><ul id=', '</li><li>Other</li><ul id='), "section_unavailable")
    add("collapsed_event_handler", collapsed(metadata_link, extra='onclick="__doPostBack(1,2)"'), "section_unavailable")
    add("collapsed_controller_script", collapsed(metadata_link).replace('javascript:void(0);','javascript:__doPostBack(1,2)'), "section_unavailable")
    add("collapsed_mixed_data_rejected", collapsed(metadata_link + '<li><table><tr><td>Private data</td></tr></table></li>'), "section_unavailable")
    add("collapsed_control_rejected", collapsed(metadata_link + '<li><input type="hidden" value="SENTINEL-DO-NOT-READ"></li>'), "section_unavailable")
    add("collapsed_hidden_sidebar", collapsed(metadata_link, sidebar_attrs='hidden'), "section_unavailable")
    add("collapsed_explicitly_hidden_target", collapsed(metadata_link, extra='hidden'), "section_unavailable")
    add("collapsed_explicitly_hidden_anchor", collapsed(metadata_link.replace('<a ', '<a aria-hidden="true" '), extra='aria-hidden="true"'), "section_unavailable")
    add("collapsed_without_known_anchor_class", collapsed(metadata_link.replace('class="a-uims-nav"','')), "section_unavailable")
    add("collapsed_two_different_profile_routes", collapsed(metadata_link + metadata_link.replace(PATH,'/student/MyProfile.aspx')), "ambiguous_section")
    add("wrong_section", LINK, "wrong_section", section="marks")
    add("wrong_expected_origin", LINK, "wrong_origin", origin="https://uims.cuchd.in")
    add("foreign_document_origin", LINK, "wrong_origin", url="https://example.invalid/dashboard", origin="https://example.invalid")

    forbidden = []
    results = []
    active_fixture = {}
    with sync_playwright() as pw:
        with pw.chromium.launch(executable_path=opts.chromium, headless=True) as browser:
            context = browser.new_context(service_workers="block")
            def intercept(route):
                if route.request.url == active_fixture.get("url"):
                    route.fulfill(content_type="text/html", body=active_fixture["body"])
                else:
                    forbidden.append(route.request.url)
                    route.abort()
            context.route("**/*", intercept)
            tab = context.new_page()
            for name, body, expected, url, origin, section in cases:
                active_fixture.update(url=url, body="<!doctype html><h1>Dashboard</h1>" + body)
                tab.goto(url)
                before = tab.content()
                tab.evaluate("""() => {
                  window.__forbiddenAccess = [];
                  const no = name => () => { window.__forbiddenAccess.push(name); throw Error(name); };
                  for (const [prototype, field] of [[HTMLInputElement.prototype,'value'],[HTMLTextAreaElement.prototype,'value'],[Document.prototype,'cookie']]) {
                    Object.defineProperty(prototype, field, {configurable:true,get:no(field),set:no(field)});
                  }
                  window.fetch=no('fetch'); window.XMLHttpRequest=no('XHR'); window.__doPostBack=no('postback');
                  HTMLElement.prototype.click=no('click'); HTMLFormElement.prototype.submit=no('submit');
                  HTMLFormElement.prototype.requestSubmit=no('requestSubmit');
                  Storage.prototype.getItem=no('storage'); Storage.prototype.setItem=no('storage');
                }""")
                actual = json.loads(tab.evaluate(script, ["profile-bootstrap-link", section, origin]))
                assert actual == expected, (name, actual, expected)
                assert not tab.evaluate("window.__forbiddenAccess"), (name, tab.evaluate("window.__forbiddenAccess"))
                assert tab.url == url and tab.content() == before, (name, "mutated or navigated")
                results.append(name)
            # Authenticated ordinary route discovery must also understand the
            # exact historical Profile filename, retaining the student binding.
            active_fixture.update(url=ORIGIN + "/student/dashboard.aspx", body="<!doctype html>" + IDENTITY + LINK)
            tab.goto(active_fixture["url"])
            linked = json.loads(tab.evaluate(script, ["link", "profile", ORIGIN]))
            assert linked == {"ok":True,"origin":ORIGIN,"studentUid":UID,"section":"profile","route":PATH}, linked
            results.append("authenticated_exact_historical_profile_link")
    assert not forbidden, forbidden
    print(json.dumps({"checks":len(results),"outside_fixture_requests":0,"fixtures":"synthetic only","side_effects":0}))

if __name__ == "__main__":
    main()
