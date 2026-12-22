'''Synthetic scope: compiled Rust timetable, desktop Chromium, no device/CUIMS account.'''
import argparse
import json
import subprocess
from pathlib import Path
from urllib.parse import urlsplit
from playwright.sync_api import expect,sync_playwright
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("--repo",type=Path,default=Path(__file__).resolve().parents[2])
parser.add_argument("--driver",type=Path,required=True,help="compiled scoped_document example")
parser.add_argument("--chromium",required=True,help="Chromium or headless-shell executable")
parser.add_argument("--out",type=Path,help="optional directory for synthetic screenshots")
args=parser.parse_args()
out=args.out
root=args.repo.resolve(strict=True)
chrome=args.chromium
driver=args.driver.resolve(strict=True)
if out:
    out.mkdir(parents=True,exist_ok=True)
base="https://cu-preview.invalid"
font=(root/"rust-app/android/src/main/assets/inter.ttf").read_bytes()
checks=[]
unexpected=[]
def check(name): checks.append(name)

with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=chrome,headless=True)
    for width, zoom, theme, motion, mode in (
        (320,100,"dark","reduce","--synthetic"),
        (390,100,"dark","no-preference","--reference-bd6"),
        (411,100,"light","reduce","--reference-bd6"),
        (320,200,"dark","reduce","--synthetic"),
        (411,200,"light","no-preference","--reference-bd6"),
        (720,100,"dark","no-preference","--synthetic"),
    ):
        tag=f"{width}-{zoom}-{theme}"
        ctx=browser.new_context(viewport={"width":width,"height":891},device_scale_factor=1,
                                reduced_motion=motion,java_script_enabled=False)
        def route(r):
            url=r.request.url
            u=urlsplit(url)
            if url==base+"/assets/inter.ttf":
                r.fulfill(status=200,content_type="font/ttf",body=font); return
            if (u.scheme,u.netloc)!=("https","cu-preview.invalid") or not u.path.startswith("/screen/"):
                unexpected.append(url);r.abort();return
            rendered=subprocess.run([driver,mode,u.path.removeprefix("/screen/")],capture_output=True,text=True)
            html=rendered.stdout
            if theme=="light": html=html.replace('data-theme="dark"','data-theme="light"',1)
            if zoom!=100: html=html.replace('<html lang="en"', f'<html lang="en" style="font-size:{zoom}%"',1)
            r.fulfill(status=200 if rendered.returncode==0 else 403,content_type="text/html",body=html)
        ctx.route("**/*",route)
        page=ctx.new_page()
        page.goto(base+"/screen/timetable")
        timeline=page.get_by_role("list",name="Classes in start-time order")
        expect(timeline).to_have_count(1)
        expect(timeline.get_by_role("listitem")).to_have_count(2 if mode=="--synthetic" else 4)
        week=page.get_by_role("navigation",name="Choose weekday")
        expect(week.get_by_role("link")).to_have_count(7)
        expect(week.locator('[aria-current="page"]')).to_have_count(1)
        bounds=week.get_by_role("link").evaluate_all("""links=>links.map(e=>{
            const r=e.getBoundingClientRect();
            return [r.left,r.right,r.width,r.height,getComputedStyle(e).transform]
        })""")
        assert all(l>=0 and r<=width and w>=43.98 and h>=43.98 and t=="none" for l,r,w,h,t in bounds),(tag,bounds)
        check(tag+"/all seven controls stay visible-width and at least 44px")
        assert page.locator(".academic-scroll").evaluate("el=>el.scrollWidth<=el.clientWidth")
        check(tag+"/no horizontal overflow")
        r=timeline.get_by_role("listitem").first
        assert r.locator(".schedule-card").evaluate("e=>getComputedStyle(e).animationName")==("none" if motion=="reduce" else "timetable-enter")
        assert r.locator(".schedule-card").evaluate("e=>getComputedStyle(e).transform")=="none"
        check(tag+"/stationary entry and reduced-motion preference")
        top=r.locator("article > p").bounding_box()
        title=r.locator("article > h3").bounding_box()
        assert top is not None and title is not None and top["y"]<title["y"],(tag,top,title)
        check(tag+"/time first, subject second")
        if mode=="--synthetic":
            expect(page.get_by_role("heading",name="Sun · Today")).to_be_visible()
            expect(page.get_by_text("Now · 10:00 AM – 10:40 AM",exact=True)).to_be_visible()
            expect(page.get_by_text("Up next · 10:55 AM – 12:00 PM",exact=True)).to_be_visible()
            expect(page.get_by_text("9 min left",exact=True)).to_be_visible()
            expect(page.get_by_text("24 min until class",exact=True)).to_be_visible()
            expect(page.get_by_role("link",name="Add local class")).to_have_count(0)
            check(tag+"/only verified fixture clock provides now, next and countdown")
        else:
            expect(page.get_by_text("Sample Faculty",exact=False).first).to_be_visible()
            expect(page.get_by_text("GP-A",exact=True).first).to_be_visible()
            expect(page.get_by_text("Block-A-100",exact=True).first).to_be_visible()
            expect(page.get_by_text("CSE-201",exact=True).first).to_be_visible()
            expect(page.locator(".timetable-countdown")).to_have_count(0)
            check(tag+"/saved metadata without unevidenced status")
        if out:
            page.screenshot(path=out/f"timetable-{tag}.png",animations="disabled")
        week.get_by_role("link").first.focus()
        page.keyboard.press("Tab")
        focused=page.locator(":focus-visible")
        expect(focused).to_have_attribute("href","/screen/timetable-2")
        assert focused.evaluate("el=>parseFloat(getComputedStyle(el).outlineWidth)")>=2
        page.keyboard.press("Enter")
        page.wait_for_url(base+"/screen/timetable-2")
        expect(week.locator('[aria-current="page"]')).to_have_attribute("href","/screen/timetable-2")
        expect(page.locator(".timetable-countdown")).to_have_count(0)
        check(tag+"/keyboard focus and day route")
        week.get_by_role("link",name="Sat (0)").click()
        expect(page.get_by_role("heading",name="No classes scheduled for this day.")).to_be_visible()
        expect(page.get_by_role("link",name="CUIMS Sync")).to_have_attribute("href","/screen/sync")
        check(tag+"/empty Saturday and preserved sync action")
        page.get_by_role("link",name="Back to current day").click()
        page.wait_for_url(base+"/screen/timetable")
        check(tag+"/current-day shortcut")
        ctx.close()
    assert not unexpected,unexpected
    print(json.dumps({"automation":"Rust HTML and desktop Chromium; no device or real records",
                      "chromium":browser.version,"passed":len(checks),"externalRequests":len(unexpected),
                      "cases":checks},indent=2))
    browser.close()
