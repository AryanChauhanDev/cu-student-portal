#!/usr/bin/env python3
"""Chromium tests of the production asset with intercepted synthetic CUIMS matrix pages.
Layout provenance (not live-account evidence): Arshgill01/cuims-clear at
77aa0364adf79e2dea4d7bb679d32cb93131a78a, tests/fake-cuims.mjs lines41-52;
outputs/cuims-clear-chrome/attendance-parse.js lines285-351.
"""
import argparse
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT=Path(__file__).resolve().parents[1]
ORIGIN="https://students.cuchd.in"
PATH="/Student/frmMyTimeTable.aspx"
UID="<p>Student UID: TEST001</p>"
SLOT="24CSP-305:P :: GP-A: By Synthetic Teacher(E1234) at 1-2-C"
GRID=("<table id=ContentPlaceHolder1_gvMyTimeTable><tr><th>Timing</th><th>Mon</th><th>Tue</th></tr>"
      "<tr><td>09:40 - 10:20 AM</td><td>"+SLOT+"</td><td></td></tr>"
      "<tr><td>1:00 - 1:40 PM</td><td>24CS-101:L</td><td>24CSP-305:T</td></tr></table>")
MAP=("<table id=ContentPlaceHolder1_gvMyTimeTableDetails><tr><th>Course Code</th><th>Title</th></tr>"
     "<tr><td>24CSP-305</td><td>Synthetic Practical</td></tr>"
     "<tr><td>24CS-101</td><td>Synthetic Computing</td></tr></table>")
def doc(grid=GRID,mapping=MAP,uid=UID,heading=""):
    return "<!doctype html><meta charset=utf-8>"+uid+heading+"<form action=frmMyTimeTable.aspx>"+grid+mapping+"</form>"

def main():
    arg=argparse.ArgumentParser()
    arg.add_argument("--chromium",required=True)
    arg.add_argument("--asset",type=Path,default=ROOT/"android/src/main/assets/cuims_visible_section.js")
    arg.add_argument("--baseline",action="store_true")
    arg.add_argument("--wire-dir",type=Path)
    opts=arg.parse_args()
    js="args => ("+opts.asset.read_text()+")(...args)"
    passed=[]
    sources={}
    unexpected=[]
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=opts.chromium,headless=True)
        ctx=browser.new_context(service_workers="block")
        def serve(route):
            if route.request.url not in sources:
                unexpected.append(route.request.url);route.abort()
            else: route.fulfill(status=200,content_type="text/html; charset=utf-8",body=sources[route.request.url])
        ctx.route("**/*",serve)
        tab=ctx.new_page()
        def run(name,source=None,path=PATH,action="capture",origin=ORIGIN):
            url=origin+path
            sources[url]=doc() if source is None else source
            tab.goto(url,wait_until="load")
            result=json.loads(tab.evaluate(js,[action,"timetable",origin]))
            assert "DO_NOT_READ" not in json.dumps(result),(name,result)
            passed.append(name)
            return result
        def reject(name,source=None,**kw):
            result=run(name,source,**kw)
            assert not result["ok"],(name,result)
            return result
        initial=run("observed_headingless_matrix")
        if opts.baseline:
            assert initial=={"ok":False,"error":"wrong_section"},initial
            second=run("matrix_even_with_heading_unrecognized",doc(heading="<h1>My Timetable</h1>"))
            assert second=={"ok":False,"error":"section_unavailable"},second
            print(json.dumps({"released_reproductions":len(passed),"passed":passed}));return
        assert initial["ok"] and initial["studentUid"]=="TEST001" and not initial["truncated"],initial
        table=initial["tables"][0]
        assert len(table["rows"])==3,initial
        assert table["rows"][0]==["Synthetic Practical","24CSP-305","Monday","09:40 AM","10:20 AM","Practical","GP-A","Synthetic Teacher","E1234","1-2-C"],initial
        assert table["rows"][1]==["Synthetic Computing","24CS-101","Monday","1:00 PM","1:40 PM","Lecture","","","",""],initial
        assert table["rows"][2][2]=="Tuesday" and table["rows"][2][5]=="Tutorial",initial
        if opts.wire_dir:
            opts.wire_dir.mkdir(parents=True,exist_ok=True)
            (opts.wire_dir/"timetable-matrix.json").write_text(json.dumps(initial))
        for title in ("My Timetable","Class Time Table","Weekly Timetable"):
            result=run("explicit_heading_"+title,doc(heading="<h1>"+title+"</h1>"))
            assert result["tables"]==initial["tables"] and not result["truncated"],result
        newer=run("new_grid_ids",doc(GRID.replace("ContentPlaceHolder1_gvMyTimeTable","grdMain"),MAP.replace("ContentPlaceHolder1_gvMyTimeTableDetails","ContentPlaceHolder1_grdCourseDetail")))
        assert newer["tables"]==initial["tables"],newer
        all_days=GRID.replace("<th>Mon</th><th>Tue</th>","<th>Saturday</th><th>Sunday</th>")
        weekend=run("explicit_weekend",doc(all_days))
        assert weekend["tables"][0]["rows"][0][2]=="Saturday" and weekend["tables"][0]["rows"][2][2]=="Sunday",weekend
        twentyfour=run("explicit_24hour_range",doc(GRID.replace("09:40 - 10:20 AM","13:40-14:20")))
        assert twentyfour["tables"][0]["rows"][0][3:5]==["13:40","14:20"],twentyfour
        crossing=run("explicit_noon_crossing",doc(GRID.replace("09:40 - 10:20 AM","11:40 AM - 12:20 PM")))
        assert crossing["tables"][0]["rows"][0][3:5]==["11:40 AM","12:20 PM"],crossing
        staged=run("uidless_staged_not_verified_identity",doc(uid=""),action="staged-capture")
        assert staged["ok"] and "studentUid" not in staged and staged["tables"]==initial["tables"],staged
        assert reject("no_uid_regular_capture",doc(uid=""))["error"]=="missing_student_uid"
        assert reject("conflicting_uid",doc(uid=UID+"<p>Student UID: TEST002</p>"))["error"]=="ambiguous_student_uid"
        assert reject("sign_in_control",doc()+"<input type=password value=DO_NOT_READ>")["error"]=="sign_in"
        reject("foreign_origin",origin="https://fixture-foreign.invalid")
        for path in ("/Student/Timetable.aspx","/Student/frmMyTimeTable.aspx?x=1","/Student/frmMyTimeTable.aspx#data","/other/frmMyTimeTable.aspx","/Student//frmMyTimeTable.aspx"):
            reject("wrong_route_"+path,path=path)
        reject("wrong_grid_id",doc(GRID.replace("ContentPlaceHolder1_gvMyTimeTable","other")))
        reject("hidden_matrix",doc(GRID.replace("<table ","<table hidden ",1)))
        reject("wrong_heading",doc(heading="<h1>Fees</h1>"))
        reject("busy",doc()+"<div aria-busy=true>Loading</div>")
        reject("duplicate_matrix",doc(GRID+GRID))
        reject("duplicate_mapping",doc(mapping=MAP+MAP))
        reject("conflicting_mapping",doc(mapping=MAP.replace("</table>","<tr><td>24CSP-305</td><td>Other Subject</td></tr></table>")))
        reject("no_mapping",doc(mapping=""))
        reject("hidden_mapping",doc(mapping=MAP.replace("<table ","<table hidden ",1)))
        reject("duplicate_day",doc(GRID.replace("<th>Tue</th>","<th>Mon</th>")))
        reject("nonweekday_column",doc(GRID.replace("<th>Tue</th>","<th>Room</th>")))
        for name,grid in [
            ("no_meridiem_guess",GRID.replace("09:40 - 10:20 AM","11:40 - 12:20 PM")),
            ("bad_minutes",GRID.replace("09:40 - 10:20 AM","09:75 - 10:20 AM")),
            ("reversed_range",GRID.replace("09:40 - 10:20 AM","10:40 - 10:20 AM")),
            ("incomplete_range",GRID.replace("09:40 - 10:20 AM","09:40")),
            ("arbitrary_text_not_course",GRID.replace(SLOT,"Synthetic arbitrary prose")),
            ("unmapped_course",GRID.replace(SLOT,"99XYZ-999:L")),
            ("missing_kind",GRID.replace(SLOT,"24CSP-305")),
            ("unknown_kind",GRID.replace(SLOT,"24CSP-305:X")),
            ("hidden_slot",GRID.replace(SLOT,"<span hidden>"+SLOT+"</span>")),
            ("hidden_descendant",GRID.replace(SLOT,SLOT+"<span aria-hidden=true>DO_NOT_READ</span>")),
            ("editable_slot",GRID.replace(SLOT,"<span contenteditable=true>"+SLOT+"</span>")),
            ("control_slot",GRID.replace(SLOT,"<input type=hidden value=DO_NOT_READ>"+SLOT)),
            ("clickable_slot",GRID.replace(SLOT,"<a href=#>"+SLOT+"</a>")),
            ("event_slot",GRID.replace(SLOT,"<span onclick=void(0)>"+SLOT+"</span>")),
            ("spanning_slot",GRID.replace("<td>"+SLOT,"<td colspan=2>"+SLOT)),
            ("rowspanning_slot",GRID.replace("<td>"+SLOT,"<td rowspan=2>"+SLOT)),
        ]:
            result=run(name,doc(grid))
            assert result["ok"] and result["truncated"] and result["rejectedRows"]>=1,(name,result)
            assert len(result["tables"][0]["rows"])==2,(name,result)
        for empty in ("-","Break","Lunch","Recess"):
            result=run("explicit_empty_"+empty,doc(GRID.replace(SLOT,empty)))
            assert result["ok"] and len(result["tables"][0]["rows"])==2 and not result["truncated"],result
        flat="<table><tr><th>Subject</th><th>Course Code</th><th>Day</th><th>Time Slot</th></tr><tr><td>Synthetic Mathematics</td><td>MTH01</td><td>Monday</td><td>09:00-10:00</td></tr></table>"
        result=run("legacy_flat_preserved",doc(flat,"",heading="<h1>My Timetable</h1>"),path="/fixtures/legacy")
        assert result["ok"] and result["tables"][0]["rows"]==[["Synthetic Mathematics","MTH01","Monday","09:00-10:00"]],result
        assert not unexpected,unexpected
        browser.close()
    print(json.dumps({"passed":len(passed),"cases":passed,"external_requests":0,"live_account_tested":False}))
if __name__=="__main__":main()
