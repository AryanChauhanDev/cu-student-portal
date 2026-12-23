#!/usr/bin/env python3
"""Synthetic Chromium tests for the publicly documented CUIMS Profile columns.

The markup shape is based on these public implementation references, NOT a live
student account or a claim that today's private CUIMS page has been inspected:
* abhiii1801/CUIMS-Plus ba7c36c, cuims_scrapper.py lines 354-371
* abhiii1801/CUIMS-Automation-Dashboard a7561e3, cuims_backend.py lines 354-370
* harshsharma-x/campusvault-server bdaba13, src/parsers.js lines 75-81

No credentials, cookies, user data, or requests to CUIMS are used. --baseline
proves the released source rejects the documented plain/nested DIV structures,
while the previous semantic-table controls still work. Normal mode checks the
actual production asset, exact identity/capture/link shapes and safe negatives.
"""
import argparse
import hashlib
import html
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

ASSET = Path(__file__).resolve().parents[1] / 'android/src/main/assets/cuims_visible_section.js'
UID, OTHER, NAME = 'QA001234', 'QA005678', 'Fixture Student'
PATH = '/Student/frmStudentProfile.aspx'
LINK = '<nav><a href="/student/academic/InternalMarks.aspx">Internal Marks</a></nav>'
HEAD = '<h2>My Profile</h2>'

def field(label, value, kind='plain'):
    if kind == 'bold':
        label, value = '<b>'+label+'</b>', '<span>'+value+'</span>'
    elif kind == 'nested':
        label, value = '<span><b>'+label+'</b></span>', '<b><span>'+value+'</span></b>'
    return '<div class="row"><div class="col-sm-4">'+label+'</div><div class="col-sm-8">'+value+'</div></div>'

def group(rows):
    return '<div class="col-md-5 col-xs-6">'+rows+'</div>'

def root(columns):
    return '<div class="stuProfileData"><div class="row">'+columns+'</div></div>'

def profile(kind='plain', uid=UID, name=NAME, extras=True):
    rows=field('UID:',uid,kind)+field('Name:',name,kind)
    if extras: rows+=field('Programme:', 'Bachelor of Fixture Studies',kind)+field('Class Section:','QA-1',kind)
    return root(group(rows))

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--chromium',required=True)
    p.add_argument('--asset',type=Path,default=ASSET)
    p.add_argument('--baseline',action='store_true')
    args=p.parse_args()
    source=args.asset.read_bytes(); script='args => ('+source.decode()+')(...args)'
    cases=[]
    def case(name, markup, error=None, path=PATH, extras=True):
        cases.append((name,path,markup,error,extras))
    for kind in ('plain','bold','nested'):
        case(kind,profile(kind))
        case(kind+'_heading',HEAD+profile(kind))
    for path in ('/frmStudentProfile.aspx','/examination/StudentDetails.aspx','/student/PersonalDetails.aspx','/student/MyProfile.aspx',
                 '/Student/StudentProfile.aspx','/UIMS/frmAccountStudentDetails.aspx','/profile'):
        case('route_'+path,profile(),path=path)
    for label in ('Student UID:', 'Student University ID:'):
        case(label,profile('bold').replace('UID:',label))
    case('case_insensitive_uid',profile(uid=UID.lower()))
    case('webforms', '<form>'+profile()+'<input type="hidden" name="__VIEWSTATE" value="NEVER_READ"></form>')
    case('hidden_credentials',profile()+'<input type="password" hidden value="NEVER_READ">')
    case('one_extra_only',root(group(field('UID:',UID)+field('Name:',NAME)+field('Programme:','Bachelor of Fixture Studies'))),extras=False)
    case('same_uid_twice',profile()+profile())
    table='<table><tr><th>UID:</th><td>'+UID+'</td></tr><tr><th>Name:</th><td>'+NAME+'</td></tr></table>'
    case('table_control',HEAD+table,extras=False)
    case('table_unowned',table,'missing_student_uid',extras=False)
    case('unknown_wrapper',profile().replace('stuProfileData','genericData'),'missing_student_uid')
    case('unowned_plain_divs','<div>'+field('UID:',UID)+field('Name:',NAME)+'</div>','missing_student_uid')
    case('missing_column_class',profile().replace('col-md-5 col-xs-6','col-md-5'),'missing_student_uid')
    case('invalid_value_column_no_legacy_fallback',HEAD+profile().replace('col-sm-8','col-sm-9'),'missing_student_uid')
    case('extra_child_no_legacy_fallback',HEAD+profile().replace('<div class="row"><div class="col-sm-4">','<div class="row"><em>unexpected</em><div class="col-sm-4">'),'missing_student_uid')
    case('cross_column_name',root(group(field('UID:',UID))+group(field('Name:',NAME))),'missing_student_uid')
    case('name_outside',root(group(field('UID:',UID)))+HEAD+'<p>Name: '+NAME+'</p>','missing_student_uid')
    case('generic_uid_cannot_borrow_column_name',HEAD+'<div class="stuProfileData"><p>UID: '+OTHER+'</p><div class="row">'+group(field('Name:',NAME))+'</div></div>','missing_student_uid')
    case('generic_uid_after_column_name',HEAD+'<div class="stuProfileData"><div class="row">'+group(field('Name:',NAME))+'</div><p>UID: '+UID+'</p></div>','missing_student_uid')
    case('unpaired_scoped_uid_still_conflicts',HEAD+'<div class="stuProfileData"><p>UID: '+OTHER+'</p>'+profile()+'</div>','ambiguous_student_uid')
    case('nested_other_column',HEAD+root(group(field('UID:',UID)+field('Name:',NAME)+group(field('UID:',OTHER)+field('Name:','Other Student')))),'ambiguous_student_uid')
    case('nested_name_not_borrowed',root(group(field('UID:',UID)+group(field('Name:',NAME)))),'missing_student_uid')
    case('hidden_other_profile',profile()+'<div hidden>'+profile(uid=OTHER)+'</div>')
    case('hidden_conflict_value_descendant',profile(uid=UID+'<span hidden>'+OTHER+'</span>'),'ambiguous_student_uid')
    case('no_name',root(group(field('UID:',UID))),'missing_student_uid')
    case('hidden_root','<div hidden>'+profile()+'</div>','missing_student_uid')
    case('editable_root','<div contenteditable="true">'+profile()+'</div>','missing_student_uid')
    case('mentor_root',profile().replace('stuProfileData','stuProfileData mentorDetails'),'missing_student_uid')
    case('mentor_heading','<h2>Mentor Profile</h2>'+profile(),'missing_student_uid')
    case('mentor_heading_inside',profile().replace('<div class="col-md-5 col-xs-6">','<div class="col-md-5 col-xs-6"><h3>Mentor Details</h3>'),'missing_student_uid')
    case('child_only','<iframe srcdoc="'+html.escape(profile(),quote=True)+'"></iframe>','missing_student_uid')
    case('opaque_child','<iframe sandbox srcdoc="'+html.escape(profile(),quote=True)+'"></iframe>','missing_student_uid')
    for name,value in [('hidden','<span hidden>'+UID+'</span>'),('aria_hidden','<span aria-hidden="true">'+UID+'</span>'),
                       ('editable','<span contenteditable="true">'+UID+'</span>'),('input','<input value="'+UID+'">'),
                       ('linked','<a href="/student/StudentHome.aspx">'+UID+'</a>'),('blank',''),('placeholder','New Admission')]:
        case('uid_'+name,profile(uid=value),'ambiguous_student_uid')
    case('name_hidden',profile(name='<span hidden>'+NAME+'</span>'),'ambiguous_student_uid')
    case('name_placeholder',profile(name='Not Available'),'ambiguous_student_uid')
    case('two_uid_conflict',profile()+profile(uid=OTHER),'ambiguous_student_uid')
    case('inline_column_conflict',profile().replace('UID:', 'UID: '+OTHER),'ambiguous_student_uid')
    case('optional_fields_separate',root(group(field('UID:',UID)+field('Name:',NAME))+group(field('Programme:','Different Program')+field('Section:','OTHER'))),extras=False)
    case('uidless_name_conflict',profile()+root(group(field('UID:',OTHER))),'ambiguous_student_uid')
    case('uidless_name_malformed',profile()+root(group(field('UID:','New Admission'))),'ambiguous_student_uid')
    case('duplicate_name',root(group(field('UID:',UID)+field('Name:',NAME)+field('Name:','Different Student'))),'ambiguous_student_uid')
    case('explicit_conflict',profile()+'<p>Student UID: '+OTHER+'</p>','ambiguous_student_uid')
    for path in ('/student/StudentHome.aspx','/uims/frmStudentProfile.aspx','/student/frmStudentProfileEdit.aspx',
                 '/student//frmStudentProfile.aspx','/student/frmStudentProfile.aspx?uid='+UID,PATH+'#profile'):
        case('denied_route_'+path,profile(), 'missing_student_uid',path=path)
    case('visible_password',profile()+'<input type="password">','sign_in')
    case('visible_captcha',profile()+'<input name="captcha">','sign_in')
    # Keep baseline a precise before/after proof, rather than expecting old
    # code to satisfy new safety cases or all alias support.
    if args.baseline:
        cases=[x for x in cases if x[0] in ('plain','plain_heading','bold','bold_heading','nested','nested_heading','table_control','table_unowned')]
    requests=[];checks=[];reproduced=[]
    with sync_playwright() as pw:
        with pw.chromium.launch(executable_path=args.chromium,headless=True) as browser:
            ctx=browser.new_context(service_workers='block');active={}
            def intercept(route):
                body=active.get(route.request.url)
                if body is None:requests.append(route.request.url);route.abort()
                else:route.fulfill(content_type='text/html',body=body)
            ctx.route('**/*',intercept);page=ctx.new_page()
            for origin in ('https://students.cuchd.in','https://uims.cuchd.in'):
                for name,path,markup,error,extras in cases:
                    url=origin+path
                    active.clear();active[url.split('#')[0]]='<!doctype html>'+markup+LINK
                    page.goto(url)
                    page.evaluate("""() => {window.privateReads=0;
                    Object.defineProperty(document,'cookie',{get(){window.privateReads++; throw Error('cookie read')}});
                    Object.defineProperty(HTMLInputElement.prototype,'value',{get(){window.privateReads++; throw Error('input value read')}});
                    }""")
                    for action,section in ([('identity',None),('capture','profile'),('link','marks')] if args.baseline else [('identity',None),('capture','profile'),('link','marks'),('staged-menu-link','marks')]):
                        before=page.content();current=page.url
                        got=json.loads(page.evaluate(script,[action,section,origin]))
                        expected_error=error
                        if args.baseline and name not in ('table_control','table_unowned'):
                            assert not got['ok'] and got['error'] in ('missing_student_uid','ambiguous_student_uid','section_unavailable'),(name,action,got)
                            reproduced.append((origin,name,action,got['error']))
                        elif expected_error:
                            # The staged link has an explicit no-identity mode;
                            # do not confuse that with positive identity proof.
                            if action=='staged-menu-link' and expected_error=='missing_student_uid':
                                assert not got.get('studentUid'),(name,action,got)
                            else: assert got=={'ok':False,'error':expected_error},(name,action,got)
                        else:
                            assert got.get('ok') and got.get('studentUid')==UID,(name,action,got)
                            if action=='capture':
                                assert ['Student Name',NAME] in got['profile'],(name,got)
                                if name=='optional_fields_separate':
                                    assert got['profile']==[['Student Name',NAME]],(name,got)
                                if extras:
                                    assert ['Programme Name','Bachelor of Fixture Studies'] in got['profile'],(name,got)
                                    assert ['Class Section','QA-1'] in got['profile'],(name,got)
                            if action in ('link','staged-menu-link'):
                                assert got['route']=='/student/academic/InternalMarks.aspx',(name,got)
                        assert page.content()==before and page.url==current,(name,'mutation')
                        assert page.evaluate('window.privateReads')==0,name
                        checks.append((origin,name,action))
            ctx.close()
    assert not requests,requests
    print(json.dumps({'checks':len(checks),'cases':len(cases),'origins':2,'baseline':args.baseline,
                      'released_failures_reproduced':len(reproduced),'asset_sha256':hashlib.sha256(source).hexdigest(),
                      'private_reads':0,'outside_fixture_requests':0,'DOM_or_navigation_mutations':0}))

if __name__=='__main__':main()
