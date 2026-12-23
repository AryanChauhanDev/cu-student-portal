#!/usr/bin/env python3
"""Standalone Chromium fixture/asset check. This is NOT Android WebView proof."""
import argparse, hashlib, json, subprocess
from pathlib import Path
from playwright.sync_api import sync_playwright
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--repo',type=Path,required=True);p.add_argument('--asset',type=Path,required=True)
p.add_argument('--chromium',required=True);p.add_argument('--baseline',action='store_true')
a=p.parse_args();here=Path(__file__).resolve().parent
fixtures=json.loads(subprocess.check_output(['node',str(here/'fixture-dump.mjs'),str(a.repo.resolve())]))
origin=fixtures['ORIGIN'];profile=fixtures['PROFILE'];asset=a.asset.read_text()
script='args => ('+asset+')(...args)';checks=[];unexpected=[];active={}
with sync_playwright() as pw:
    with pw.chromium.launch(executable_path=a.chromium,headless=True) as browser:
        ctx=browser.new_context(service_workers='block')
        def serve(route):
            body=active.get(route.request.url)
            if body is None:unexpected.append(route.request.url);route.abort()
            else:route.fulfill(content_type='text/html',body=body)
        ctx.route('**/*',serve);page=ctx.new_page()
        for name,case in fixtures['cases'].items():
            active.clear();active.update({origin+k:v for k,v in case['pages'].items()})
            page.goto(origin+'/')
            got=json.loads(page.evaluate(script,['identity',None,origin]));assert got['error']=='sign_in',(name,got);checks.append(name+'/sign-in')
            if name=='same-document':
                page.locator('#fixture-login').click()
                assert page.url==origin+'/'
                assert page.locator('input[type=password]').count()==0
                got=json.loads(page.evaluate(script,['profile-bootstrap-link','profile',origin]));assert got['ok'],got
                checks.append(name+'/same-url-profile-link')
            page.goto(origin+profile)
            if name=='delayed-profile':
                got=json.loads(page.evaluate(script,['identity',None,origin]));assert not got['ok'],got
                page.wait_for_timeout(1800);checks.append(name+'/delayed')
            got=json.loads(page.evaluate(script,['identity',None,origin]))
            if a.baseline or name=='missing-profile-uid':
                assert not got['ok'],(name,got);checks.append(name+'/reject')
                continue
            assert got=={'ok':True,'origin':origin,'studentUid':'TEST001'},(name,got);checks.append(name+'/identity')
            got=json.loads(page.evaluate(script,['capture','profile',origin]));assert got['ok'],(name,got)
            assert ['Student Name','Fixture Student'] in got['profile'],got
            checks.append(name+'/profile-capture')
            for key,route in fixtures['routes'].items():
                # Real production asset extracts local synthetic HTML, not fixed callback wires.
                page.goto(origin+route)
                got=json.loads(page.evaluate(script,['staged-capture',key,origin]))
                assert got['ok'] and got.get('identityStatus')=='not-visible',(name,key,got)
                checks.append(name+'/'+key)
            active[origin+profile]=case['final'];page.goto(origin+profile)
            got=json.loads(page.evaluate(script,['identity',None,origin]))
            expect='OTHER002' if name=='wrong-final-uid' else 'TEST001'
            assert got['studentUid']==expect,got;checks.append(name+'/final')
assert not unexpected,unexpected
print(json.dumps({'classification':'standalone Chromium only, NOT Android WebView','checks':len(checks),'baseline':a.baseline,'assetSha256':hashlib.sha256(asset.encode()).hexdigest(),'externalRequests':0,'liveCuims':False,'androidExecuted':False}))
