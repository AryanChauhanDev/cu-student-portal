#!/usr/bin/env python3
"""Exercise the actual official-section asset using only local intercepted fixtures."""
import argparse
import html
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

here = Path(__file__).resolve()
root = here.parents[2]
asset = here.parents[1] / "android/src/main/assets/cuims_visible_section.js"
fixture_json = root / "app/src/test/resources/portal-pages.json"
canonical = "https://students.cuchd.in"
official_uid = '<dl><dt>Student UID</dt><dd>TEST001</dd><dt>Mentor UID</dt><dd>FAC001</dd></dl>'
section_titles = {
    "profile": "Student Details", "attendance": "Attendance (Subject Wise)", "timetable": "Class Time Table",
    "marks": "Internal Assessment", "syllabus": "Course Content", "result": "Semester Grade Card",
    "date-sheet": "Exam Schedule", "notices": "Announcements", "messages": "Inbox", "fees": "Fee Details",
    "leaves": "Leave Status", "hostel-mess": "Hostel and Mess",
}

def page(title, body, identity=official_uid):
    return f"<!doctype html><meta charset=utf-8><h1>{title}</h1>{identity}{body}"

def table(rows):
    head, *body=rows
    wrap=lambda tag,data: "".join(f"<{tag}>{html.escape(value)}</{tag}>" for value in data)
    return (
        "<table><thead><tr>"+wrap("th",head)+"</tr></thead><tbody>"
        +"".join("<tr>"+wrap("td",row)+"</tr>" for row in body)+"</tbody></table>"
    )

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chromium", required=True)
    parser.add_argument("--wire-dir", type=Path)
    args=parser.parse_args()
    raw=json.loads(fixture_json.read_text())
    js="args => ("+asset.read_text()+")(...args)"
    sources={}
    requests=[]
    unexpected=[]
    passed=[]
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=args.chromium,headless=True)
        ctx=browser.new_context(service_workers="block")
        def server(route):
            url=route.request.url
            if url not in sources:
                unexpected.append(url)
                route.abort()
            else:
                requests.append(url)
                route.fulfill(status=200,content_type="text/html; charset=utf-8",body=sources[url])
        ctx.route("**/*",server)
        tab=ctx.new_page()
        def run(name,section,html_source,action="capture",origin=canonical,scope=canonical):
            url=origin+"/fixtures/"+name
            sources[url]=html_source
            tab.goto(url,wait_until="load")
            result=json.loads(tab.evaluate(js,[action,section,scope]))
            assert "FAC001" not in json.dumps(result) and "DO_NOT_READ" not in json.dumps(result), name
            passed.append(name)
            return result
        for section,title in section_titles.items():
            if section=="profile":
                profile=[["Student UID","Name","Programme Name","Section","Mentor Name"],
                         ["TEST001","Sample Student","BSc","A","Dr Example"]]
                contents=table(profile)
            else:
                upstream={"date-sheet":"datesheet","hostel-mess":"hostel"}.get(section,section)
                contents=table(raw[upstream])
                if section=="result":
                    contents+="<p>CGPA: 8.25</p>"
            result=run("pinned_"+section,section,page(title,contents))
            assert result["ok"], (section,result)
            assert result["origin"]==canonical and result["studentUid"]=="TEST001" and result["section"]==section
            assert not result["truncated"], (section,result)
            if section=="profile":
                assert ["Student Name","Sample Student"] in result["profile"], result
                assert ["Mentor Name","Dr Example"] in result["profile"], result
                assert not result["tables"]
            else:
                assert len(result["tables"])==1 and result["tables"][0]["rows"], result
                if section=="hostel-mess":
                    assert "Details" in result["tables"][0]["headers"], result
            if section=="messages":
                assert "Sender" in result["tables"][0]["headers"],result
                assert "Message" not in result["tables"][0]["headers"],result
            if section=="result":
                assert result["officialCgpa"]=="8.25",result
            else:
                assert result["officialCgpa"] is None,result
            if args.wire_dir:
                args.wire_dir.mkdir(exist_ok=True,parents=True)
                (args.wire_dir/(section+".json")).write_text(json.dumps(result))
        captured_identity=json.loads(tab.evaluate(js,["identity",None,canonical]))
        assert captured_identity=={"ok":True,"origin":canonical,"studentUid":"TEST001"},captured_identity
        passed.append("fresh_main_frame_identity_for_twelve_section_replay")
        if args.wire_dir:
            (args.wire_dir/"identity.json").write_text(json.dumps(captured_identity))
        marks=table(raw["marks"])
        first=raw["marks"][1]
        second=raw["marks"][2]
        spanned=(
            "<table><thead><tr><th>Course Name</th><th>Course Code</th><th>Exam</th><th>Obtained</th><th>Max Marks</th></tr></thead>"
            "<tbody><tr><td rowspan=2>"+html.escape(first[0])+"</td><td rowspan=2>"+html.escape(first[1])+"</td>"
            +"".join("<td>"+html.escape(v)+"</td>" for v in first[2:])+"</tr>"
            "<tr>"+"".join("<td>"+html.escape(v)+"</td>" for v in second[2:])+"</tr></tbody></table>"
        )
        child=page("Internal Marks",spanned,identity="")
        inside='<iframe srcdoc="'+html.escape(child,quote=True)+'"></iframe>'
        result=run("exposed_inherited_same_origin_iframe","marks",page("Internal Marks",inside))
        assert result["ok"] and len(result["tables"][0]["rows"])==2,result
        assert result["tables"][0]["rows"][1][0]==first[0],result
        assert json.loads(tab.frames[1].evaluate(js,["capture","marks",canonical]))=={"ok":False,"error":"not_main_frame"}
        passed.append("reject_direct_frame_evaluation")
        foreign="https://fixture-foreign.invalid/marks"
        sources[foreign]=page("Internal Marks",marks,identity="")
        result=run("exclude_foreign_frame","marks",page("Internal Marks",f'<iframe src="{foreign}"></iframe>'))
        assert result=={"ok":False,"error":"section_unavailable"},result
        result=run("exclude_hidden_frame","marks",page("Internal Marks",inside.replace("<iframe ","<iframe hidden ",1)))
        assert result=={"ok":False,"error":"section_unavailable"},result
        result=run("challenge_no_import","marks",page("Internal Marks",marks+'<input name=captcha value=DO_NOT_READ>'))
        assert result=={"ok":False,"error":"sign_in"},result
        result=run("other_identity_no_import","marks",page("Internal Marks",marks,official_uid+"<p>Student UID: TEST002</p>"))
        assert result=={"ok":False,"error":"ambiguous_student_uid"},result
        visible_uid_only_in_child='<iframe srcdoc="'+html.escape(page("Internal Marks",marks),quote=True)+'"></iframe>'
        for action in ("capture","link","identity"):
            result=run("child_uid_is_not_sufficient_"+action,"marks",page("Dashboard",visible_uid_only_in_child,identity=""),action=action)
            assert result=={"ok":False,"error":"missing_student_uid"},result
        result=run("assessment_identity_is_not_fabricated","marks",page("Internal Marks",table([
            ["Subject","Marks Obtained","Max Marks"],["Fixture Physics","0","20"],
        ])))
        assert result=={"ok":False,"error":"section_unavailable"},result
        result=run("grade_without_credits_stays_visible","result",page("Semester Grade Card",table([
            ["Subject","Semester","Grade"],["Fixture Physics","2","A"],
        ])))
        assert result["ok"] and result["tables"][0]["headers"]==["Subject","Semester","Grade"],result
        result=run("sender_is_not_a_message_body","messages",page("Inbox",table([
            ["Subject","Sender","Message"],["Fixture update","Fixture Faculty","Fixture body."],
        ])))
        assert result["tables"][0]=={"headers":["Subject","Sender","Message"],
            "rows":[["Fixture update","Fixture Faculty","Fixture body."]]},result
        result=run("due_and_payment_dates_not_relabelled","fees",page("Fee Details",table([
            ["Fee Type","Paid","Due Date","Payment Date","Status"],
            ["Fixture fee","0","2026-12-28","2026-12-21","Pending"],
        ])))
        assert result["tables"][0]["headers"]==["Fee Type","Paid Amount","Due Date","Payment Date","Status"],result
        result=run("conflicting_combined_course_code_not_guessed","marks",page("Internal Marks",table([
            ["Subject Code and Name","Course Code","Exam","Obtained","Max Marks"],
            ["PH101: Fixture physics","PH102","Quiz","0","10"],
            ["CH101: Fixture chemistry","CH101","Quiz","1","10"],
        ])))
        assert result["ok"] and result["rejectedRows"]==1 and result["tables"][0]["rows"]==[
            ["Fixture chemistry","CH101","Quiz","1","10"]],result

        result=run("outside_current_section","marks",page("Internal Marks","<h2>Fees</h2>"+marks))
        assert result=={"ok":False,"error":"section_unavailable"},result
        result=run("safe_static_layout_form","marks",page("Internal Marks","<form>"+marks+"</form>"))
        assert result["ok"],result
        result=run("unknown_columns_excluded","marks",page("Internal Marks",table([
            ["Course Name","Exam","Obtained","Max Marks","unrelatedHeader"],
            ["Sample Physics","Midterm","0","20","DO_NOT_READ"],
        ])))
        assert result["tables"][0]["headers"]==["Subject","Exam Name","Marks Obtained","Max Marks"], result
        large = table([["Notice Title","Details"]]+[[f"Fixture notice {i}", "महत्वपूर्ण"*15] for i in range(200)])
        result=run("capture_byte_budget","notices",page("Notices",large))
        assert result["ok"] and result["truncated"] and len(result["tables"][0]["rows"])<200,(result.get("truncated"),len(result.get("tables",[])))
        assert len(json.dumps(result,ensure_ascii=False).encode()) < 130_000
        result=run("origin_outside_session","marks",page("Internal Marks",marks),origin="https://fixture-foreign.invalid")
        assert result=={"ok":False,"error":"wrong_origin"},result
        for name,markup in [
            ("layout_anchor", '<form method="post"><a href="/student/attendance.aspx">Attendance</a></form>'),
            ("button_href", '<button type="button" data-href="/student/attendance.aspx">Attendance</button>'),
            ("button_url", '<button type="button" aria-label="Attendance" data-url="/student/attendance.aspx"></button>'),
        ]:
            reply=run(name,"attendance",page("Dashboard",markup),action="menu-link")
            assert reply.get("route")=="/student/attendance.aspx" and tab.url.endswith("/"+name),reply
        for name,attrs in [
            ("submit_button",'type="submit" data-url="/student/attendance.aspx"'),
            ("default_submit",'data-url="/student/attendance.aspx"'),
            ("no_route",'type="button"'),
            ("foreign_button",'type="button" data-url="https://example.invalid/attendance"'),
            ("disabled_button",'type="button" disabled data-url="/student/attendance.aspx"'),
            ("handler_button",'type="button" onclick="throw Error()" data-url="/student/attendance.aspx"'),
            ("two_destinations",'type="button" data-url="/attendance" data-href="/student/attendance.aspx"'),
            ("wrong_section_button",'type="button" data-url="/student/marks"'),
        ]:
            reply=run(name,"attendance",page("Dashboard",f'<button {attrs}>Attendance</button>'),action="menu-link")
            assert reply=={"ok":False,"error":"section_unavailable"},reply
        dirty_nav=(
            '<form><button type=submit>Internal Marks</button></form>'
            '<a href="javascript:alert(1)">Internal Marks</a>'
            '<a href="https://fixture-foreign.invalid/marks">Internal Marks</a>'
            '<a href="/student/marks?continue=evil">Internal Marks</a>'
            '<a href="/student/delete-marks">Internal Marks</a>'
            '<a href="/student/marks" onclick="throw new Error()">Internal Marks</a>'
            '<details><summary>Hidden</summary><a href="/student/marks">Internal Marks</a></details>'
        )
        safe='<nav><a href="/student/academic/InternalMarks.aspx">Internal Marks</a></nav>'
        result=run("safe_visible_get_candidate","marks",page("Dashboard",dirty_nav+safe),action="link")
        assert result=={"ok":True,"origin":canonical,"studentUid":"TEST001","section":"marks","route":"/student/academic/InternalMarks.aspx"},result
        assert tab.url.endswith("/safe_visible_get_candidate")
        result=run("avoid_all_unsafe_navigation","marks",page("Dashboard",dirty_nav),action="link")
        assert result=={"ok":False,"error":"section_unavailable"},result
        result=run("two_safe_links_not_guessed","marks",page("Dashboard",safe+'<a href="/marks">Marks</a>'),action="link")
        assert result=={"ok":False,"error":"ambiguous_section"},result
        result=run("minimal_fresh_main_frame_identity",None,page("Dashboard","<p>DO_NOT_READ</p>"),action="identity")
        assert result=={"ok":True,"origin":canonical,"studentUid":"TEST001"},result
        child_identity='<iframe srcdoc="'+html.escape(page("Other", "", official_uid),quote=True)+'"></iframe>'
        result=run("fresh_identity_not_from_an_iframe",None,page("Dashboard",child_identity,identity=""),action="identity")
        assert result=={"ok":False,"error":"missing_student_uid"},result
        child_challenge='<iframe srcdoc="'+html.escape(page("Other", '<input aria-label="Captcha code" value="DO_NOT_READ">', ""),quote=True)+'"></iframe>'
        result=run("visible_same_origin_challenge_blocks_final_identity",None,page("Dashboard",child_challenge),action="identity")
        assert result=={"ok":False,"error":"sign_in"},result
        result=run("foreign_site_cannot_reply_with_identity",None,page("Dashboard",""),action="identity",origin=foreign.split("/marks")[0])
        assert result=={"ok":False,"error":"wrong_origin"},result
        assert not unexpected,unexpected
        native = '<nav><details><summary>Academics</summary><ul><li><a href="/academics/attendance.aspx">Attendance</a></li></ul></details></nav>'
        matches = lambda: tab.locator("details[open]").count()
        assert not run("menu_closed_readonly","attendance",page("Dashboard",native),action="link")["ok"] and matches()==0
        found=run("native_academic_menu","attendance",page("Dashboard",native),action="menu-link")
        assert found["ok"] and found["route"]=="/academics/attendance.aspx" and matches()==1
        for label,markup in [
            ("menu_action_attr",native.replace("<details>","<details ontoggle='void 0'>")),
            ("menu_foreign_label",native.replace(">Academics<",">Account settings<")),
            ("two_ambiguous_menus",native+native),
            ("hidden_menu",native.replace("<nav>","<nav hidden>")),
            ("form_owns_menu","<form>"+native+"</form>"),
            ("menu_submit_descendant",native.replace("<ul>","<button>Submit</button><ul>"))]:
            assert not run(label,"attendance",page("Dashboard",markup),action="menu-link")["ok"] and matches()==0,label
        assert not run("menu_reauth","attendance",page("Dashboard","<input type=password>"+native),action="menu-link")["ok"] and matches()==0
        print(json.dumps({"passed":len(passed),"fixtures":passed,"external_requests":0,
                          "intercepted_requests":len(requests),"chromium":browser.version}))
        assert not unexpected,unexpected
        browser.close()

if __name__=="__main__":
    main()
