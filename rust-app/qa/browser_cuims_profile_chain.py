#!/usr/bin/env python3
"""Actual integrated JS Profile -> each provisional section transition."""
import argparse
import hashlib
import html
import json
from pathlib import Path
from playwright.sync_api import sync_playwright
from browser_cuims_staged_sections import ORIGIN, UID, PROFILE, ROUTES, LABELS
from browser_cuims_sections import fixture_json, table, section_titles
ASSET=Path(__file__).resolve().parents[1]/'android/src/main/assets/cuims_visible_section.js'

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--chromium',required=True)
    p.add_argument('--asset',type=Path,default=ASSET)
    p.add_argument('--wire-dir',type=Path)
    args=p.parse_args()
    source=args.asset.read_bytes();js='args => ('+source.decode()+')(...args)'
    fixture={};outside=[];checks=[]
    profile='<h1>My Profile</h1>'+table([['UID','Name'],[UID,'Fixture Student']])
    attendance_link='<a href="'+ROUTES['attendance']+'">Attendance</a>'
    def save(name,value):
        if args.wire_dir:
            args.wire_dir.mkdir(parents=True,exist_ok=True)
            (args.wire_dir/(name+'.json')).write_text(json.dumps(value,separators=(',',':')))
    with sync_playwright() as pw:
        with pw.chromium.launch(executable_path=args.chromium,headless=True) as browser:
            ctx=browser.new_context(service_workers='block')
            def intercept(route):
                if route.request.url==fixture.get('url'):route.fulfill(content_type='text/html',body=fixture['body'])
                else:outside.append(route.request.url);route.abort()
            ctx.route('**/*',intercept);tab=ctx.new_page()
            def load(body,path):
                fixture.update(url=ORIGIN+path,body='<!doctype html>'+body)
                tab.goto(fixture['url'],wait_until='domcontentloaded')
            def run(name,action,section):
                before=tab.content();url=tab.url
                value=json.loads(tab.evaluate(js,[action,section,ORIGIN]))
                assert tab.content()==before and tab.url==url,(name,'side effect')
                checks.append(name)
                return value
            cases={
                'thead_table':table([['UID','Name'],[UID,'Fixture Student']]),
                'theadless_table':'<table><tr><th>UID</th><th>Name</th></tr><tr><td>TEST001</td><td>Fixture Student</td></tr></table>',
                'paired_definition':'<dl><dt>UID</dt><dd>TEST001</dd><dt>Name</dt><dd>Fixture Student</dd></dl>',
                'inline_fields':'<section><p>UID: TEST001</p><p>Name: Fixture Student</p></section>',
                'mixed_direct_text':'<section><p><b>UID:</b> TEST001</p><p><b>Name:</b> Fixture Student</p></section>',
                'paired_spans':'<section><span>UID:</span><span>TEST001</span><span>Name:</span><span>Fixture Student</span></section>',
            }
            for case,body in cases.items():
                load('<h1>My Profile</h1>'+body+attendance_link,PROFILE)
                got=run(case+'_qualified','identity',None)
                assert got=={'ok':True,'origin':ORIGIN,'studentUid':UID},(case,got)
                got=run(case+'_next_capture','staged-capture','attendance')
                assert got=={'ok':False,'error':'wrong_section'},(case,got)
                got=run(case+'_next_link','staged-menu-link','attendance')
                assert got=={'ok':True,'origin':ORIGIN,'studentUid':UID,'section':'attendance','route':ROUTES['attendance']},(case,got)
            for case,extra in {
                'unscoped_generic_conflict':'<h2>Other details</h2><p>UID: OTHER002</p>',
                'unscoped_matching_not_exempt':'<h2>Other details</h2><p>UID: TEST001</p>',
                'unscoped_generic_malformed':'<h2>Other details</h2><p>UID: not an id</p>',
                'separate_profile_conflict':'<section><p>UID: OTHER002</p><p>Name: Other Student</p></section>',
                'explicit_uid_conflict':'<p>Student UID: OTHER002</p>',
                'child_generic_conflict':'<iframe srcdoc="'+html.escape('<header><p>UID: OTHER002</p></header>',quote=True)+'"></iframe>',
                'mentor_generic_not_exempt':'<section class="mentor"><h2>Mentor</h2><p>UID: FAC001</p><p>Name: Faculty Person</p></section>',
            }.items():
                load(profile+extra+attendance_link,PROFILE)
                for action in ['staged-capture','staged-menu-link']:
                    got=run(case+'_'+action,action,'attendance')
                    assert got=={'ok':False,'error':'ambiguous_student_uid'},(case,action,got)
            for prefix in ['<input type="password">','<p>Enter your CAPTCHA</p>']:
                load(prefix+profile+attendance_link,PROFILE)
                got=run('sign_in_preserved','staged-capture','attendance')
                assert got=={'ok':False,'error':'sign_in'},got
            raw=json.loads(fixture_json.read_text());previous_body=profile;previous_path=PROFILE
            for section in [s for s in section_titles if s!='profile']:
                path=ROUTES[section]
                # Query the next section on the REAL previous section DOM and
                # route, not a handcrafted wrong_section response or dashboard.
                observed='<a href="'+path+'">'+LABELS[section]+'</a>'
                load(previous_body+observed,previous_path)
                got=run('transition_capture_'+section,'staged-capture',section)
                assert got=={'ok':False,'error':'wrong_section'},(section,got)
                save('transition-capture-'+section,got)
                got=run('transition_link_'+section,'staged-menu-link',section)
                expected={'ok':True,'origin':ORIGIN,'section':section,'route':path}
                expected.update({'studentUid':UID} if section=='attendance' else {'identityStatus':'not-visible'})
                assert got==expected,(section,got,expected)
                save('transition-link-'+section,got)
                upstream={'date-sheet':'datesheet','hostel-mess':'hostel'}.get(section,section)
                previous_body='<h1>'+LABELS[section]+'</h1>'+table(raw[upstream])
                if section=='result':previous_body+='<p>CGPA: 8.25</p>'
                previous_path=path;load(previous_body,path)
                got=run('target_capture_'+section,'staged-capture',section)
                assert got['ok'] and got['identityStatus']=='not-visible' and 'studentUid' not in got,(section,got)
                save('staged-'+section,got)
            load(profile,PROFILE)
            got=run('fresh_final_profile_identity','identity',None)
            assert got=={'ok':True,'origin':ORIGIN,'studentUid':UID},got
            save('bootstrap-profile-identity',got)
    assert not outside,outside
    receipt={'checks':len(checks),'actual_sequential_transitions':11,'asset_sha256':hashlib.sha256(source).hexdigest(),'outside_requests':0,'fixtures':'synthetic only'}
    save('transition-wires-receipt',receipt);print(json.dumps(receipt))
if __name__=='__main__':main()
