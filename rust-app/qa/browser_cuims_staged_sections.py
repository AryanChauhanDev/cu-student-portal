#!/usr/bin/env python3
"""Explicit no-UID provisional wire tests. Synthetic pages, no actual accounts."""
import argparse
import html
import hashlib
import json
from pathlib import Path
from playwright.sync_api import sync_playwright
from browser_cuims_sections import table, section_titles, fixture_json

ASSET = Path(__file__).resolve().parents[1] / 'android/src/main/assets/cuims_visible_section.js'
ORIGIN = 'https://students.cuchd.in'
UID = 'TEST001'
IDENTITY = '<dl><dt>Student UID</dt><dd>TEST001</dd></dl>'
PROFILE = '/student/frmStudentProfile.aspx'
ROUTES = {
    'attendance':'/student/frmStudentCourseWiseAttendanceSummary.aspx',
    'timetable':'/student/frmMyTimeTable.aspx',
    'marks':'/student/frmStudentMarksView.aspx',
    'result':'/student/Result.aspx',
    'syllabus':'/student/frmMyCourse.aspx',
    'date-sheet':'/student/frmStudentDatesheet.aspx',
    'notices':'/student/Notices.aspx',
    'messages':'/student/Messages.aspx',
    'fees':'/student/FeeDetails.aspx',
    'leaves':'/student/LeaveHistory.aspx',
    'hostel-mess':'/student/HostelDetails.aspx',
}
LABELS = dict(section_titles, timetable='My Time Table', marks='Marks View')

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--chromium', required=True)
    parser.add_argument('--wire-dir', type=Path)
    parser.add_argument('--asset', type=Path, default=ASSET)
    parser.add_argument('--profile-generic', action='store_true', help='Use bounded generic UID + Name on canonical My Profile; requires integrated profile parser.')
    args = parser.parse_args()
    asset_bytes = args.asset.read_bytes()
    script = 'args => (' + asset_bytes.decode() + ')(...args)'
    raw = json.loads(fixture_json.read_text())
    request_fixture = {}
    outside = []
    checks = []
    def save(name, value):
        if args.wire_dir:
            args.wire_dir.mkdir(parents=True, exist_ok=True)
            (args.wire_dir / (name + '.json')).write_text(json.dumps(value, separators=(',',':')))
    with sync_playwright() as pw:
        with pw.chromium.launch(executable_path=args.chromium, headless=True) as browser:
            ctx = browser.new_context(service_workers='block')
            def intercept(route):
                if route.request.url == request_fixture.get('url'):
                    route.fulfill(content_type='text/html',body=request_fixture['body'])
                else:
                    outside.append(route.request.url)
                    route.abort()
            ctx.route('**/*', intercept)
            tab = ctx.new_page()
            def run(name, body, action, section, path='/student/dashboard.aspx'):
                request_fixture.update(url=ORIGIN+path, body='<!doctype html>'+body)
                tab.goto(request_fixture['url'])
                before = tab.content()
                value = json.loads(tab.evaluate(script,[action,section,ORIGIN]))
                assert tab.content() == before and tab.url == request_fixture['url'], name
                assert 'SENTINEL-DO-NOT-READ' not in json.dumps(value), name
                checks.append(name)
                return value
            for section, path in ROUTES.items():
                upstream = {'date-sheet':'datesheet','hostel-mess':'hostel'}.get(section,section)
                body = '<h1>'+LABELS[section]+'</h1>'+table(raw[upstream])
                if section == 'result': body += '<p>CGPA: 8.25</p>'
                got = run('unbound_'+section,body,'staged-capture',section,path)
                assert got['ok'] and got['origin']==ORIGIN and got['section']==section, got
                assert got['identityStatus']=='not-visible' and 'studentUid' not in got, got
                assert got['profile']==[] and got['tables'] and not got['truncated'] and got['rejectedRows']==0,got
                save('staged-'+section,got)
                strict = run('ordinary_capture_stays_strict_'+section,body,'capture',section,path)
                assert strict=={'ok':False,'error':'missing_student_uid'},strict
                bound = run('bound_staged_'+section,IDENTITY+body,'staged-capture',section,path)
                assert bound['ok'] and bound['studentUid']==UID and 'identityStatus' not in bound,bound
                save('bound-'+section,bound)
                link = '<a href="'+path+'">'+LABELS[section]+'</a>'
                route = run('unbound_link_'+section,link,'staged-menu-link',section)
                assert route=={'ok':True,'origin':ORIGIN,'identityStatus':'not-visible','section':section,'route':path},route
                save('staged-link-'+section,route)
                strict = run('ordinary_link_stays_strict_'+section,link,'menu-link',section)
                assert strict=={'ok':False,'error':'missing_student_uid'},strict
            capture = '<h1>Attendance</h1>'+table(raw['attendance'])
            link = '<a href="'+ROUTES['attendance']+'">Attendance</a>'
            for name, prefix, error in [
                ('password','<input type="password" value="SENTINEL-DO-NOT-READ">','sign_in'),
                ('captcha','<input name="captcha" value="SENTINEL-DO-NOT-READ">','sign_in'),
                ('ambiguous',IDENTITY+'<p>Student UID: OTHER002</p>','ambiguous_student_uid'),
                ('malformed','<p>Student UID: not a valid identifier</p>','ambiguous_student_uid'),
                ('generic_uid_not_absent','<p>UID: OTHER002</p>','ambiguous_student_uid'),
                ('generic_uid_pair_not_absent','<dl><dt>UID</dt><dd>OTHER002</dd></dl>','ambiguous_student_uid'),
                ('child_generic_uid_not_absent','<iframe srcdoc="'+html.escape('<p>UID: OTHER002</p>',quote=True)+'"></iframe>','ambiguous_student_uid'),
                ('child_identity','<iframe srcdoc="'+html.escape(IDENTITY,quote=True)+'"></iframe>','missing_student_uid'),
                ('child_login','<iframe srcdoc="'+html.escape('<input type="password">',quote=True)+'"></iframe>','sign_in'),
            ]:
                for action, body in [('staged-capture',capture),('staged-menu-link',link)]:
                    got = run(name+'_'+action,prefix+body,action,'attendance')
                    assert got=={'ok':False,'error':error},(name,action,got)
            for name, prefix, observed in [
                ('header_inline','<header><p>UID: test001</p></header>',UID),
                ('banner_pair','<div role="banner"><span>UID:</span><span>TEST001</span></div>',UID),
                ('semantic_account_group','<section role="group" aria-label="Student account"><dl><dt>UID</dt><dd>TEST001</dd></dl></section>',UID),
                ('wrong_header_uid_is_reported_not_authenticated','<header><p>UID: OTHER002</p></header>','OTHER002'),
            ]:
                for action, body in [('staged-capture',capture),('staged-menu-link',link)]:
                    got=run(name+'_'+action,prefix+body,action,'attendance')
                    assert got['ok'] and got['identityStatus']=='observed-unqualified' and got['observedUid']==observed and 'studentUid' not in got,got
                    if name == 'header_inline':
                        save('staged-observed-unqualified-'+('link-' if action=='staged-menu-link' else '')+'attendance',got)
                    if observed != UID:
                        save('staged-wrong-observed-'+('link-' if action=='staged-menu-link' else '')+'attendance',got)
                got=run(name+'_ordinary_remains_strict',prefix+capture,'capture','attendance')
                assert got=={'ok':False,'error':'missing_student_uid'},got
            for name,prefix in [
                ('mentor_header','<header><h2>Mentor</h2><p>UID: TEST001</p></header>'),
                ('mentor_class','<header><div class="mentor"><p>UID: TEST001</p></div></header>'),
                ('generic_group_not_account','<section role="group" aria-label="Class roster"><p>UID: TEST001</p></section>'),
                ('header_table_not_account','<header><table><tr><th>UID</th><td>TEST001</td></tr></table></header>'),
                ('two_header_uids','<header><p>UID: TEST001</p><p>UID: OTHER002</p></header>'),
                ('malformed_header_uid','<header><p>UID: not an id</p></header>'),
                ('header_uid_control','<header><span>UID:</span><input value="TEST001"></header>'),
                ('qualified_header_conflict',IDENTITY+'<header><p>UID: OTHER002</p></header>'),
            ]:
                for action,body in [('staged-capture',capture),('staged-menu-link',link)]:
                    got=run(name+'_'+action,prefix+body,action,'attendance')
                    assert got=={'ok':False,'error':'ambiguous_student_uid'},got
            got=run('qualified_header_match',IDENTITY+'<header><p>UID: TEST001</p></header>'+capture,'staged-capture','attendance')
            assert got['ok'] and got['studentUid']==UID and 'identityStatus' not in got and 'observedUid' not in got,got
            got=run('hidden_header_not_read','<header hidden><p>UID: OTHER002</p></header>'+capture,'staged-capture','attendance')
            assert got['ok'] and got['identityStatus']=='not-visible' and 'observedUid' not in got,got
            for action in ['staged-capture','staged-menu-link']:
                got = run('profile_not_provisional_'+action,'<h1>My Profile</h1>',action,'profile',PROFILE)
                assert got=={'ok':False,'error':'wrong_section'},got
            for section in ['attendance','timetable','marks','date-sheet','syllabus']:
                path = ROUTES[section]
                for label, altered in [('missing_extension',path[:-5]),('punctuation',path.replace('/frm','/frm-'))]:
                    got=run('alias_'+section+'_'+label,'<a href="'+altered+'">'+LABELS[section]+'</a>','staged-menu-link',section)
                    assert got=={'ok':False,'error':'section_unavailable'},got
            for section, path in [('fees','/student/FeePayment.aspx'),('leaves','/student/ApplyLeave.aspx'),('syllabus','/student/frmMyCourse.aspx?download=1')]:
                got=run('unsafe_'+section,'<a href="'+path+'">'+LABELS[section]+'</a>','staged-menu-link',section)
                assert got=={'ok':False,'error':'section_unavailable'},got
            got=run('course_overview_not_syllabus','<h1>My Courses</h1>'+table(raw['syllabus']),'staged-capture','syllabus',ROUTES['syllabus'])
            assert got=={'ok':False,'error':'wrong_section'},got
            got=run('bootstrap_wire','<a href="'+PROFILE+'">My Profile</a>','profile-bootstrap-link','profile')
            assert got=={'ok':True,'origin':ORIGIN,'section':'profile','path':PROFILE},got
            save('bootstrap-profile-route',got)
            body='<h1>My Profile</h1>'+IDENTITY+'<p>Student Name: Fixture Student</p>'
            if args.profile_generic:
                body='<h1>My Profile</h1>'+table([['UID','Name'],[UID,'Fixture Student']])
            got=run('profile_identity',body,'identity',None,PROFILE)
            assert got=={'ok':True,'origin':ORIGIN,'studentUid':UID},got
            save('bootstrap-profile-identity',got)
            got=run('profile_capture',body,'capture','profile',PROFILE)
            assert got['ok'] and got['studentUid']==UID and 'identityStatus' not in got,got
            save('bootstrap-profile-capture',got)
    assert not outside,outside
    receipt={'checks':len(checks),'unbound_sections':len(ROUTES),'outside_fixture_requests':0,'fixtures':'synthetic only','asset_sha256':hashlib.sha256(asset_bytes).hexdigest()}
    save('staged-wires-receipt',receipt)
    print(json.dumps(receipt))
if __name__=='__main__': main()
