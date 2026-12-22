#!/usr/bin/env python3
"""Synthetic-only regression of historical CUIMS My Profile UID/Name structure.

No personal values, cookies, credentials, or live CUIMS requests are used.
Run --assets against the released assets to reproduce the missing UID baseline.
"""
import argparse
import html
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

ASSETS = Path(__file__).resolve().parents[1] / "android/src/main/assets"
UID, OTHER = "QA001234", "QA005678"
NAME = "Fixture Student"
PROFILE = "/uims/frmStudentProfile.aspx" # unsupported directory must be rejected
GOOD_PATH = "/Student/frmStudentProfile.aspx"
HEAD = "<h2>My Profile</h2>"
LINK = '<nav><a href="/student/academic/InternalMarks.aspx">Internal Marks</a></nav>'
PAIR = f"<span>UID:</span><span>{UID}</span><span>Name:</span><span>{NAME}</span>"
TABLE = f"<table><tr><th>UID:</th><td>{UID}</td></tr><tr><th>Name:</th><td>{NAME}</td></tr></table>"

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chromium", required=True)
    parser.add_argument("--assets", type=Path, default=ASSETS)
    opts = parser.parse_args()
    script = "args => (" + (opts.assets / "cuims_visible_section.js").read_text() + ")(...args)"
    cases = [
        ("table", GOOD_PATH, HEAD+TABLE, None),
        ("table_lowercase_uid", GOOD_PATH, HEAD+TABLE.replace(UID,UID.lower()), None),
        ("definition_list", GOOD_PATH, HEAD+f"<dl><dt>UID:</dt><dd>{UID}</dd><dt>Name:</dt><dd>{NAME}</dd></dl>", None),
        ("sibling_fields", GOOD_PATH, HEAD+"<div>"+PAIR+"</div>", None),
        ("inline_fields", GOOD_PATH, HEAD+f"<section><p>UID: {UID}</p><p>Name: {NAME}</p></section>", None),
        ("wrapped_table_cells", GOOD_PATH, HEAD+f"<table><tr><td><span>UID:</span></td><td><span>{UID}</span></td></tr><tr><td><span>Name:</span></td><td><span>{NAME}</span></td></tr></table>", None),
        ("colon_cell", GOOD_PATH, HEAD+f"<table><tr><td>UID</td><td>:</td><td>{UID}</td></tr><tr><td>Name</td><td>:</td><td>{NAME}</td></tr></table>", None),
        ("transparent_is_not_parent", GOOD_PATH, HEAD+'<div class="bg-transparent">'+PAIR+'</div>', None),
        ("all_th_header_without_thead", GOOD_PATH, HEAD+f'<table><tr><th>UID</th><th>Name</th></tr><tr><td>{UID}</td><td>{NAME}</td></tr></table>', None),
        ("paired_fields_in_one_mixed_row", GOOD_PATH, HEAD+f'<table><tr><th>UID:</th><td>{UID}</td><th>Name:</th><td>{NAME}</td></tr></table>', None),
        ("all_th_header_no_data", GOOD_PATH, HEAD+'<table><tr><th>UID</th><th>Name</th></tr></table>', "ambiguous_student_uid"),
        ("exact_historical_account_route", "/UIMS/frmAccountStudentDetails.aspx", HEAD+TABLE, None),
        ("historical_route_case", "/uims/frmaccountstudentdetails.aspx", HEAD+TABLE, None),
        ("historical_route_name_only", "/UIMS/frmAccountStudentDetails.aspx", HEAD+f'<div class="user-n-mob">{NAME}</div>', "missing_student_uid"),
        ("historical_route_without_heading", "/UIMS/frmAccountStudentDetails.aspx", TABLE, "missing_student_uid"),
        ("historical_route_wrong_prefix", "/student/frmAccountStudentDetails.aspx", HEAD+TABLE, "missing_student_uid"),
        ("historical_route_lookalike", "/UIMS/frmAccountStudentDetailsEdit.aspx", HEAD+TABLE, "missing_student_uid"),
        ("historical_route_query", "/UIMS/frmAccountStudentDetails.aspx?uid="+UID, HEAD+TABLE, "missing_student_uid"),
        ("mixed_bold_field_text", GOOD_PATH, HEAD+f'<div><p><b>UID:</b> {UID}</p><p><b>Name:</b> {NAME}</p></div>', None),
        ("mixed_table_cell_text", GOOD_PATH, HEAD+f'<table><tr><td><span>UID:</span> {UID}</td></tr><tr><td><span>Name:</span> {NAME}</td></tr></table>', None),
        ("mixed_nested_label", GOOD_PATH, HEAD+f'<div><p><span><b>UID:</b></span> {UID}</p><p><span><b>Name:</b></span> {NAME}</p></div>', None),
        ("mixed_hidden_value_descendant", GOOD_PATH, HEAD+f'<div><p><b>UID:</b><span hidden>{UID}</span></p><p><b>Name:</b> {NAME}</p></div>', "ambiguous_student_uid"),
        ("mixed_editable_parent", GOOD_PATH, HEAD+f'<div><p contenteditable="true"><b>UID:</b> {UID}</p><p><b>Name:</b> {NAME}</p></div>', "missing_student_uid"),
        ("mixed_control_sibling", GOOD_PATH, HEAD+f'<div><p><b>UID:</b> {UID}<input value="NEVER_READ"></p><p><b>Name:</b> {NAME}</p></div>', "ambiguous_student_uid"),
        ("mixed_other_prefix", GOOD_PATH, HEAD+f'<div><p>Mentor <b>UID:</b> {UID}</p><p><b>Name:</b> {NAME}</p></div>', "ambiguous_student_uid"),
        ("mixed_other_field_suffix", GOOD_PATH, HEAD+f'<div><p><b>UID:</b> {UID} Name: {NAME}</p><p><b>Name:</b> {NAME}</p></div>', "ambiguous_student_uid"),
        ("mixed_conflict", GOOD_PATH, HEAD+f'<div><p><b>UID:</b> {UID}</p><p><b>Name:</b> {NAME}</p></div><p>Student UID: {OTHER}</p>', "ambiguous_student_uid"),
        ("webforms_wrapper", GOOD_PATH, '<form>'+HEAD+TABLE+'<input type="hidden" name="__VIEWSTATE" value="NOT_READ"></form>', None),
        ("hidden_old_credentials", GOOD_PATH, HEAD+TABLE+'<input type="password" hidden value="NOT_READ">', None),
        ("profile_caption", GOOD_PATH, TABLE.replace("<table>","<table><caption>My Profile</caption>"), None),
        ("h5_heading", GOOD_PATH, "<h5>Student Profile</h5>"+TABLE, None),
        ("profile_legend", GOOD_PATH, '<fieldset><legend>My Profile</legend>'+TABLE+'</fieldset>', None),
        ("same_explicit_uid", GOOD_PATH, HEAD+TABLE+f"<p>Student UID: {UID}</p>", None),
        ("same_repeated_profile", GOOD_PATH, HEAD+TABLE+TABLE, None),
        ("other_valid_profile_route", "/student/StudentProfile.aspx", HEAD+TABLE, None),
        ("mentor_after_profile", GOOD_PATH, HEAD+TABLE+f"<h3>Mentor Details</h3><div><span>UID:</span><span>{OTHER}</span><span>Name:</span><span>Fixture Mentor</span></div>", None),
        ("missing_name", GOOD_PATH, HEAD+f"<div><span>UID:</span><span>{UID}</span></div>", "missing_student_uid"),
        ("missing_heading", GOOD_PATH, TABLE, "missing_student_uid"),
        ("wrong_heading", GOOD_PATH, "<h2>Mentor Profile</h2>"+TABLE, "missing_student_uid"),
        ("bare_dashboard_uid", "/student/StudentHome.aspx", HEAD+TABLE, "missing_student_uid"),
        ("attendance_page_not_profile", "/student/Attendance.aspx", HEAD+TABLE, "missing_student_uid"),
        ("unapproved_directory", PROFILE, HEAD+TABLE, "missing_student_uid"),
        ("lookalike_profile_path", "/student/NotStudentProfile.aspx", HEAD+TABLE, "missing_student_uid"),
        ("profile_query", GOOD_PATH+"?student="+UID, HEAD+TABLE, "missing_student_uid"),
        ("profile_fragment", GOOD_PATH+"#profile", HEAD+TABLE, "missing_student_uid"),
        ("name_in_separate_semantic_group", GOOD_PATH, HEAD+f'<div><section><p>UID: {UID}</p></section><section><p>Name: {NAME}</p></section></div>', "missing_student_uid"),
        ("mentor_heading_in_profile_caption", GOOD_PATH, f'<table><caption>My Profile</caption><tr><td colspan="2"><h3>Mentor Details</h3></td></tr><tr><th>UID:</th><td>{UID}</td></tr><tr><th>Name:</th><td>{NAME}</td></tr></table>', "missing_student_uid"),
        ("name_elsewhere", GOOD_PATH, HEAD+f"<div><span>UID:</span><span>{UID}</span></div><div><p>Name: {NAME}</p></div>", "missing_student_uid"),
        ("hidden_uid", GOOD_PATH, HEAD+TABLE.replace(f"<td>{UID}</td>",f"<td hidden>{UID}</td>"), "ambiguous_student_uid"),
        ("hidden_uid_descendant", GOOD_PATH, HEAD+TABLE.replace(f"<td>{UID}</td>",f'<td><span aria-hidden="true">{UID}</span></td>'), "ambiguous_student_uid"),
        ("hidden_name", GOOD_PATH, HEAD+TABLE.replace(f"<td>{NAME}</td>",f"<td hidden>{NAME}</td>"), "ambiguous_student_uid"),
        ("hidden_profile", GOOD_PATH, '<div hidden>'+HEAD+TABLE+'</div>', "missing_student_uid"),
        ("editable_uid", GOOD_PATH, HEAD+TABLE.replace(f"<td>{UID}</td>",f'<td contenteditable="true">{UID}</td>'), "ambiguous_student_uid"),
        ("input_uid", GOOD_PATH, HEAD+TABLE.replace(f"<td>{UID}</td>",f'<td><input value="{UID}"></td>'), "ambiguous_student_uid"),
        ("linked_uid", GOOD_PATH, HEAD+TABLE.replace(f"<td>{UID}</td>",f'<td><a href="/">{UID}</a></td>'), "ambiguous_student_uid"),
        ("blank_uid", GOOD_PATH, HEAD+TABLE.replace(UID,""), "ambiguous_student_uid"),
        ("new_admission_placeholder", GOOD_PATH, HEAD+TABLE.replace(UID,"New Admission"), "ambiguous_student_uid"),
        ("invalid_name", GOOD_PATH, HEAD+TABLE.replace(NAME,"Not Available"), "ambiguous_student_uid"),
        ("conflicting_generic_uid", GOOD_PATH, HEAD+TABLE+TABLE.replace(UID,OTHER), "ambiguous_student_uid"),
        ("conflicting_explicit_uid", GOOD_PATH, HEAD+TABLE+f"<p>Student UID: {OTHER}</p>", "ambiguous_student_uid"),
        ("mentor_metadata", GOOD_PATH, HEAD+'<div class="mentor-details">'+PAIR+'</div>', "missing_student_uid"),
        ("faculty_metadata", GOOD_PATH, HEAD+'<div aria-label="Faculty profile">'+PAIR+'</div>', "missing_student_uid"),
        ("mentor_label_only", GOOD_PATH, HEAD+TABLE.replace("UID:","Mentor UID:"), "missing_student_uid"),
        ("visible_password", GOOD_PATH, HEAD+TABLE+'<input type="password">', "sign_in"),
        ("visible_captcha", GOOD_PATH, HEAD+TABLE+'<input name="captcha">', "sign_in"),
        ("child_only_profile", GOOD_PATH, '<iframe srcdoc="'+html.escape(HEAD+TABLE,quote=True)+'"></iframe>', "missing_student_uid"),
        ("opaque_profile", GOOD_PATH, '<iframe sandbox srcdoc="'+html.escape(HEAD+TABLE,quote=True)+'"></iframe>', "missing_student_uid"),
        ("hidden_heading", GOOD_PATH, '<h2 hidden>My Profile</h2>'+TABLE, "missing_student_uid"),
        ("name_conflict_one_group", GOOD_PATH, HEAD+'<div>'+PAIR+'<p>Name: Other Fixture</p></div>', "ambiguous_student_uid"),
        ("single_wide_profile_row", GOOD_PATH, HEAD+f'<table><thead><tr><th>UID</th><th>Name</th></tr></thead><tbody><tr><td>{UID}</td><td>{NAME}</td></tr></tbody></table>', None),
        ("wide_profile_multiple_rows", GOOD_PATH, HEAD+f'<table><thead><tr><th>UID</th><th>Name</th></tr></thead><tbody><tr><td>{UID}</td><td>{NAME}</td></tr><tr><td>{OTHER}</td><td>Other Fixture</td></tr></tbody></table>', "ambiguous_student_uid"),
        ("camelcase_mentor_container", GOOD_PATH, HEAD+'<div id="MentorInfo">'+PAIR+'</div>', "missing_student_uid"),
        ("plain_div_not_heading", GOOD_PATH, '<div>My Profile</div>'+TABLE, "missing_student_uid"),
        ("navigation_label_not_heading", GOOD_PATH, '<nav><a href="/student/frmStudentProfile.aspx">My Profile</a></nav>'+TABLE, "missing_student_uid"),
    ]
    for title_class in ("panel-heading","panel-title","page-header","page-title","box-title","card-header"):
        cases.append((title_class,GOOD_PATH,f'<div class="{title_class}">My Profile</div>'+TABLE,None))
        cases.append((title_class+"_mentor_boundary",GOOD_PATH,f'<div class="{title_class}">My Profile</div><div class="{title_class}">Mentor Details</div>'+TABLE,"missing_student_uid"))
    requests=[]
    checks=[]
    with sync_playwright() as pw:
        with pw.chromium.launch(executable_path=opts.chromium,headless=True) as browser:
            context=browser.new_context(service_workers="block")
            active={}
            def route_request(route):
                body=active.get(route.request.url)
                if body is None:
                    requests.append(route.request.url)
                    route.abort()
                else:
                    route.fulfill(content_type="text/html",body=body)
            context.route("**/*",route_request)
            page=context.new_page()
            for origin in ("https://students.cuchd.in","https://uims.cuchd.in"):
                for name,path,markup,error in cases:
                    url=origin+path
                    active.clear()
                    active[url.split("#",1)[0]]="<!doctype html>"+markup+LINK
                    page.goto(url)
                    page.evaluate("""() => {
                        window.privateReads=0;
                        Object.defineProperty(document,'cookie',{get(){window.privateReads++; throw Error('cookie read')}});
                        Object.defineProperty(HTMLInputElement.prototype,'value',{get(){window.privateReads++; throw Error('input value read')}});
                    }""")
                    for action,section in (("identity",None),("capture","profile"),("link","marks")):
                        result=json.loads(page.evaluate(script,[action,section,origin]))
                        if error:
                            assert result=={"ok":False,"error":error},(name,action,result)
                        else:
                            assert result.get("ok") and result.get("studentUid")==UID,(name,action,result)
                            if action=="capture":
                                assert ["Student Name",NAME] in result["profile"],(name,result)
                            elif action=="link":
                                assert result["route"]=="/student/academic/InternalMarks.aspx",result
                        assert page.evaluate("window.privateReads")==0,name
                        checks.append((origin,name,action))
            context.close()
    assert not requests,requests
    print(json.dumps({"checks":len(checks),"cases":len(cases),"origins":2,"private_value_reads":0,"outside_fixture_requests":0}))

if __name__=="__main__":
    main()
