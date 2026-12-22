#!/usr/bin/env python3
"""Independent integration checks of the real Rust renderer, synthetic data only."""
import argparse,json,subprocess
from pathlib import Path
from urllib.parse import urlsplit
from playwright.sync_api import sync_playwright
p=argparse.ArgumentParser();p.add_argument('--driver',type=Path,required=True);p.add_argument('--repo',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--chromium',type=Path,required=True);a=p.parse_args()
a.out.mkdir(parents=True,exist_ok=True)
BASE='https://cu-preview.invalid'; PRIVATE=('home','timetable','timetable-1','marks','results','subjects','subject-1','prediction','prediction-7','messages','datesheet','leaves','notices','fees','hostel','idcard','more','settings','sync','autosync'); PUBLIC=('login','startup','returning','startup-unavailable','portal-blocked','portal-unavailable','forecast','scenario','offline-sections','preview-status'); routes=PUBLIC+PRIVATE
blocked=[];checks=[];screenshots=[]; render_cache={}; font=(a.repo/'rust-app/android/src/main/assets/inter.ttf').read_bytes()
with sync_playwright() as pw:
 b=pw.chromium.launch(executable_path=str(a.chromium.resolve()),headless=True)
 for width,height in ((320,640),(360,800),(411,891),(768,1024)):
  ctx=b.new_context(viewport={'width':width,'height':height},device_scale_factor=1,java_script_enabled=False,reduced_motion='reduce')
  def handle(r):
   u=urlsplit(r.request.url)
   if r.request.url==BASE+'/assets/inter.ttf':r.fulfill(status=200,content_type='font/ttf',body=font);return
   if u.scheme=='https' and u.netloc=='cu-preview.invalid' and u.path.startswith('/screen/') and not u.fragment:
    path=u.path.removeprefix('/screen/'); key=(('--signed-out' if path in PUBLIC else '--visual-fixture'),path+('?' + u.query if u.query else ''))
    if key not in render_cache:
     q=subprocess.run([str(a.driver.resolve()),*key],capture_output=True,text=True,timeout=10); render_cache[key]=(200 if q.returncode==0 else 403,q.stdout)
    status,html=render_cache[key];r.fulfill(status=status,content_type='text/html',body=html);return
   blocked.append(r.request.url);r.abort()
  ctx.route('**/*',handle);page=ctx.new_page()
  for route in routes:
   response=page.goto(BASE+'/screen/'+route,wait_until='load'); assert response.status==200,(route,width,response.status)
   page.evaluate('document.fonts.ready');assert page.locator('h1:visible').count()==1,(route,width,'h1')
   result=page.evaluate('''() => ({viewport:document.documentElement.clientWidth, document:document.documentElement.scrollWidth, body:document.body.scrollWidth, main:!!document.querySelector('main'), links:Array.from(document.querySelectorAll('a[href]'), x=>x.getAttribute('href')), fixed:[...document.querySelectorAll('nav[aria-label="Academic pages"] a')].map(x=>({width:x.getBoundingClientRect().width,height:x.getBoundingClientRect().height}))})''')
   assert result['main'] and max(result['document'],result['body'])<=result['viewport']+1,(route,width,'overflow',result)
   assert all(h.startswith('/') and not h.startswith('//') or h.startswith('#') for h in result['links']), (route,width,'bad link')
   if route in PRIVATE:
    assert len(result['fixed'])==4 and all(x['width']>=44 and x['height']>=44 for x in result['fixed']),(route,width,result['fixed'])
   checks.append({'route':route,'width':width,'theme':'dark','no_horizontal_overflow':True,'safe_local_link_routes':True})
   if width==411:
    path=a.out/f'{route}-dark.png';page.screenshot(path=path,animations='disabled');screenshots.append(path.name)
    # Exercise CSS light-theme presentation independent of persisted account preferences.
    page.evaluate("document.documentElement.dataset.theme='light'")
    l=page.evaluate('({w:document.documentElement.clientWidth,s:document.documentElement.scrollWidth,b:document.body.scrollWidth})');assert max(l['s'],l['b'])<=l['w']+1,(route,'light',l)
    path=a.out/f'{route}-light.png';page.screenshot(path=path,animations='disabled');screenshots.append(path.name)
    checks.append({'route':route,'width':411,'theme':'light-css-only','no_horizontal_overflow':True})
  ctx.close()
 b.close()
assert not blocked,blocked
for route in PRIVATE:
 r=subprocess.run([str(a.driver.resolve()),'--locked',route],capture_output=True,text=True,timeout=10);assert r.returncode!=0 and not r.stdout,(route,'locked HTML leak')
summary={'scope':'Desktop Chromium synthetic renderer; theme CSS switched for light; no Android/device/audio/live CUIMS proof','checks':checks,'render_checks':len(checks),'locked_route_checks':len(PRIVATE),'no_external_requests':True,'screenshots':screenshots}
(a.out/'ui-integration.json').write_text(json.dumps(summary,indent=2)+'\n');print(json.dumps({'render_checks':len(checks),'locked_route_checks':len(PRIVATE),'screenshots':len(screenshots),'no_external_requests':True}))
