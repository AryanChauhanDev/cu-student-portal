#!/usr/bin/env python3
"""Captured identity boundaries on synthetic local fixtures; no live account data."""
import argparse
import hashlib
import html
import json
from pathlib import Path
from playwright.sync_api import sync_playwright
ASSET=Path(__file__).resolve().parents[1]/'android/src/main/assets/cuims_visible_section.js'
ORIGIN='https://students.cuchd.in'
PROFILE='/student/frmStudentProfile.aspx'
UID='TEST001'
STRONG='<p>Student UID: TEST001</p>'
ATT='<h1>Attendance</h1><table><thead><tr><th>Course Name</th><th>Present</th><th>Total</th></tr></thead><tbody><tr><td>Fixture Course</td><td>3</td><td>4</td></tr></tbody></table>'
LINK='<a href="/student/Attendance.aspx">Attendance</a>'
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--chromium',required=True)
    parser.add_argument('--asset',type=Path,default=ASSET)
    args=parser.parse_args()
    source=args.asset.read_bytes();script='args => ('+source.decode()+')(...args)'
    fixtures={};outside=[];checks=[]
    with sync_playwright() as pw:
        with pw.chromium.launch(executable_path=args.chromium,headless=True) as browser:
            ctx=browser.new_context(service_workers='block')
            def intercept(route):
                if route.request.url in fixtures:route.fulfill(content_type='text/html',body=fixtures[route.request.url])
                else:outside.append(route.request.url);route.abort()
            ctx.route('**/*',intercept);tab=ctx.new_page()
            def load(body,path='/student/Attendance.aspx'):
                fixtures[(ORIGIN+path).split('#',1)[0]]='<!doctype html>'+body
                tab.goto(ORIGIN+path,wait_until='load')
                tab.evaluate('''() => {
                  window.__credentialReads=[];
                  Object.defineProperty(HTMLInputElement.prototype,'value',{configurable:true,get(){window.__credentialReads.push('input.value');throw Error('forbidden');}});
                  Object.defineProperty(Document.prototype,'cookie',{configurable:true,get(){window.__credentialReads.push('cookie');throw Error('forbidden');}});
                }''')
            def run(name,action='identity',section=None):
                before=tab.content();url=tab.url
                reply=json.loads(tab.evaluate(script,[action,section,ORIGIN]))
                assert not tab.evaluate('window.__credentialReads'),name
                assert before==tab.content() and url==tab.url,name
                checks.append(name);return reply
            for name,prefix,error,observed in [
                ('generic_label_in_header','<header><label>UID:</label><span>TEST001</span></header>',None,UID),
                ('wrong_generic_label_reported','<header><label>UID:</label><span>OTHER002</span></header>',None,'OTHER002'),
                ('unscoped_generic_label','<label>UID:</label><span>OTHER002</span>','ambiguous_student_uid',None),
                ('malformed_generic_label','<header><label>UID:</label><span>not an identifier</span></header>','ambiguous_student_uid',None),
                ('linked_form_label','<header><label for="field">UID:</label><span>TEST001</span><input id="field" value="DO_NOT_READ"></header>','ambiguous_student_uid',None),
                ('child_generic_label','<iframe srcdoc="'+html.escape('<header><label>UID:</label><span>OTHER002</span></header>',quote=True)+'"></iframe>','ambiguous_student_uid',None),
                ('duplicate_generic_labels','<header><label>UID:</label><span>TEST001</span><label>UID:</label><span>OTHER002</span></header>','ambiguous_student_uid',None),
            ]:
                load(prefix+ATT+LINK)
                for action in ['staged-capture','staged-menu-link']:
                    got=run(name+'_'+action,action,'attendance')
                    if error:assert got=={'ok':False,'error':error},(name,action,got)
                    else:assert got['ok'] and got['identityStatus']=='observed-unqualified' and got['observedUid']==observed and 'studentUid' not in got,(name,action,got)
            load('<header hidden><label>UID:</label><span>OTHER002</span></header>'+ATT)
            got=run('hidden_generic_label_not_read','staged-capture','attendance');assert got['ok'] and got['identityStatus']=='not-visible',got
            load('<label>Student UID:</label><span>TEST001</span>')
            got=run('explicit_student_uid_label');assert got=={'ok':True,'origin':ORIGIN,'studentUid':UID},got
            load('<label for="field">Student UID:</label><span>TEST001</span><input id="field" value="DO_NOT_READ">')
            got=run('linked_label_not_identity');assert got=={'ok':False,'error':'missing_student_uid'},got
            profile='<h1>My Profile</h1><section><label>UID:</label><span>TEST001</span><label>Name:</label><span>Fixture Student</span></section>'
            load(profile+LINK,PROFILE)
            assert run('qualified_profile_label')=={'ok':True,'origin':ORIGIN,'studentUid':UID}
            assert run('profile_to_section_label','staged-capture','attendance')=={'ok':False,'error':'wrong_section'}
            got=run('profile_to_section_link','staged-menu-link','attendance');assert got['ok'] and got['studentUid']==UID,got
            # Child-frame identity remains unable to authenticate the top frame.
            for name,frame in [
                ('same_origin_srcdoc','<iframe srcdoc="'+html.escape(STRONG,quote=True)+'"></iframe>'),
                ('same_origin_profile_src','<iframe src="/student/FrameProfile.aspx"></iframe>'),
                ('opaque_sandbox','<iframe sandbox srcdoc="'+html.escape(STRONG,quote=True)+'"></iframe>'),
            ]:
                fixtures[ORIGIN+'/student/FrameProfile.aspx']='<!doctype html>'+STRONG
                load(frame,'/student/Dashboard.aspx')
                got=run(name);assert got=={'ok':False,'error':'missing_student_uid'},(name,got)
            load(STRONG+'<iframe srcdoc="'+html.escape('<input type="password" value="DO_NOT_READ">',quote=True)+'"></iframe>')
            assert run('visible_child_challenge')=={'ok':False,'error':'sign_in'}
            load(STRONG+'<iframe hidden srcdoc="'+html.escape('<input type="password" value="DO_NOT_READ">',quote=True)+'"></iframe>')
            assert run('hidden_child_challenge_not_read')=={'ok':True,'origin':ORIGIN,'studentUid':UID}
            # Hydration changes are reevaluated; readyState=complete alone is not proof.
            load('<h1>My Profile</h1><section id="hydration"></section>',PROFILE)
            assert run('before_profile_hydration')=={'ok':False,'error':'missing_student_uid'}
            tab.evaluate("document.querySelector('#hydration').innerHTML='<p>UID: TEST001</p><p>Name: Fixture Student</p>'")
            assert run('after_profile_hydration')=={'ok':True,'origin':ORIGIN,'studentUid':UID}
            load('<h1>My Profile</h1><section><p>UID: Loading...</p><p>Name: Fixture Student</p></section>',PROFILE)
            assert run('placeholder_not_authenticated')=={'ok':False,'error':'ambiguous_student_uid'}
            load(profile,PROFILE+'?mode=edit')
            assert run('query_not_canonical_identity')=={'ok':False,'error':'missing_student_uid'}
            load(profile,PROFILE+'#other')
            assert run('fragment_not_canonical_identity')=={'ok':False,'error':'missing_student_uid'}
    assert not outside,outside
    print(json.dumps({'checks':len(checks),'outside_requests':0,'credential_reads':0,'asset_sha256':hashlib.sha256(source).hexdigest(),'fixtures':'synthetic only'}))
if __name__=='__main__':main()
