#!/usr/bin/env python3
"""Keyboard test of real native HTML disclosure, progressive layout motion, and reduced-motion default."""
import argparse, json, subprocess
from pathlib import Path
from playwright.sync_api import sync_playwright, expect

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for k in ("chromium","driver"): parser.add_argument("--"+k,type=Path,required=True)
    args=parser.parse_args()
    doc=subprocess.check_output([args.driver.resolve(),"--reference-bd6","marks"])
    font=(Path(__file__).resolve().parents[2]/"app/src/main/res/font/inter_regular.ttf").read_bytes()
    page_url="https://cu-preview.invalid/screen/marks";blocked=[];checked=[]
    with sync_playwright() as pw:
        b=pw.chromium.launch(executable_path=str(args.chromium.resolve()),headless=True)
        for mode in ("no-preference","reduce"):
            ctx=b.new_context(java_script_enabled=False,service_workers="block",reduced_motion=mode,viewport={"width":411,"height":891})
            def respond(route):
                u=route.request.url
                if u==page_url:return route.fulfill(status=200,body=doc,content_type="text/html")
                if u=="https://cu-preview.invalid/assets/inter.ttf":return route.fulfill(status=200,body=font,content_type="font/ttf")
                blocked.append(u);route.abort()
            ctx.route("**/*",respond);page=ctx.new_page();page.goto(page_url);page.evaluate("document.fonts.ready")
            first=page.locator(".assessment-entry").first;summary=first.locator("summary");answer=first.locator("h3").first
            enter=page.locator("h1").evaluate("e=>getComputedStyle(e).animationName")
            radar=page.locator(".radar-control").evaluate("e=>getComputedStyle(e).animationName")
            assert (enter,radar)==(("cu-enter","cu-radar-enter") if mode=="no-preference" else ("none","none"))
            checked.append(mode+"_entrance_and_radar_respect_motion")
            closed=first.evaluate("e=>e.getBoundingClientRect().height")
            assert not first.evaluate("e=>e.open")
            summary.focus();expect(summary).to_be_focused()
            # Slow only the test clock so frame sampling is deterministic even on loaded CI.
            cdp=ctx.new_cdp_session(page);cdp.send("Animation.enable");cdp.send("Animation.setPlaybackRate",{"playbackRate":0.1})
            summary.press("Enter");assert first.evaluate("e=>e.open")
            transition=first.evaluate("""e=>({duration:getComputedStyle(e,'::details-content').transitionDuration,props:getComputedStyle(e,'::details-content').transitionProperty})""")
            if mode=="no-preference":
                assert "0.18s" in transition['duration'] and "block-size" in transition['props'],transition
                page.wait_for_timeout(450)
                mid=first.evaluate("e=>parseFloat(getComputedStyle(e,'::details-content').height)")
                cdp.send("Animation.setPlaybackRate",{"playbackRate":10});page.wait_for_timeout(120)
                full=first.evaluate("e=>parseFloat(getComputedStyle(e,'::details-content').height)")
                assert 0<mid<full,(mid,full)
                checked.append("keyboard_open_real_intermediate_and_full_height")
            else:
                assert transition["duration"]=="0s" and not page.evaluate("document.getAnimations().length"),transition
                checked.append("reduced_motion_zero_open_transitions")
            expect(answer).to_be_visible();expect(summary).to_be_focused()
            cdp.send("Animation.setPlaybackRate",{"playbackRate":0.1});summary.press("Space");assert not first.evaluate("e=>e.open")
            if mode=="no-preference":
                page.wait_for_timeout(450)
                mid=first.evaluate("e=>parseFloat(getComputedStyle(e,'::details-content').height)")
                assert 0<mid<full,(mid,full)
                cdp.send("Animation.setPlaybackRate",{"playbackRate":10});page.wait_for_timeout(120)
                checked.append("keyboard_close_real_intermediate_and_collapsed_height")
            else:
                assert not page.evaluate("document.getAnimations().length")
                checked.append("reduced_motion_zero_close_transitions")
            expect(answer).not_to_be_visible();expect(summary).to_be_focused();assert abs(first.evaluate("e=>e.getBoundingClientRect().height")-closed)<1
            checked.append(mode+"_accessible_summary_focus_retained")
            ctx.close()
        assert not blocked,blocked
        print(json.dumps({"passed":len(checked),"checks":checked,"chromium":b.version,"outside_fixture":0,"surface":"desktop keyboard fixtures, not Android TalkBack or a phone"}))
        b.close()
if __name__=="__main__":main()
