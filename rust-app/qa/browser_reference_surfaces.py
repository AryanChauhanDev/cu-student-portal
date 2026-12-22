#!/usr/bin/env python3
"""Capture five Rust documents; sixth (gate) is OS/native and must NOT be forged in HTML.
The six PNGs in docs/screenshots are exact historical baselines, not the expected result
of this desktop fixture. No live portal request, phone interaction or pixel-parity claim.
"""
import argparse,json,subprocess,tempfile
from pathlib import Path
from urllib.parse import urlsplit
from playwright.sync_api import sync_playwright,expect
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--chromium',required=True,type=Path);p.add_argument('--driver',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args()
base="https://cu-preview.invalid"; checks=[];requests=[];fonts=[]; fixture_mode="--visual-fixture"
with sync_playwright() as pw:
    b=pw.chromium.launch(executable_path=str(a.chromium.resolve()),headless=True)
    ctx=b.new_context(viewport={"width":411,"height":891},java_script_enabled=False,device_scale_factor=1)
    def route_page(route):
        u=urlsplit(route.request.url)
        if route.request.url == "https://cu-preview.invalid/assets/inter.ttf":
            font = Path(__file__).resolve().parents[2]/"app/src/main/res/font/inter_regular.ttf"
            from hashlib import sha256
            raw=font.read_bytes()
            assert sha256(raw).hexdigest()=="29160a80ff49ddcab2c97711247e08b1fab27a484a329ce8b813d820dc559031"
            fonts.append(True)
            route.fulfill(status=200,content_type="font/ttf",body=raw); return
        if u.scheme!="https" or u.netloc!="cu-preview.invalid" or not u.path.startswith("/screen/") or u.query or u.fragment:
            requests.append(route.request.url);route.abort();return
        page=u.path.split("/")[-1]
        mode="--signed-out" if page=="login" else fixture_mode
        r=subprocess.run([a.driver.resolve(),mode,page],capture_output=True,text=True)
        route.fulfill(status=200 if r.returncode==0 else 403,content_type="text/html",body=r.stdout)
    ctx.route("**/*",route_page);pg=ctx.new_page();a.out.mkdir(parents=True,exist_ok=True)
    def open_page(route):
        r=pg.goto(base+"/screen/"+route);assert r.status==200
    def shot(name):pg.screenshot(path=a.out/(name+".png"));checks.append(name)
    open_page("login");expect(pg.get_by_text("CU Student Portal",exact=True)).to_be_visible();expect(pg.locator('input[type="password"]')).to_have_count(0);shot("login")
    open_page("home");expect(pg.locator(".ring")).to_have_count(6);expect(pg.locator(".evidence-dots")).to_have_count(0);expect(pg.get_by_text("Good morning",exact=True)).to_be_visible();expect(pg.locator(".subject-counts small").first).to_have_text("15/20");shot("home")
    open_page("timetable");expect(pg.get_by_role("heading",name="Sun · Today")).to_be_visible();expect(pg.get_by_role("link",name="Sun (6)")).to_be_visible();shot("timetable")
    open_page("marks");expect(pg.locator("input.radar-pick")).to_have_count(6);expect(pg.get_by_text("75.0% average",exact=False)).to_be_visible();shot("marks")
    offsets = pg.locator(".radar-control").evaluate("""chart => {
        const dots = chart.querySelectorAll("svg circle");
        return [...chart.querySelectorAll("input.radar-pick")].map((radio, index) => {
            const r=radio.getBoundingClientRect(), d=dots[index].getBoundingClientRect();
            return [r.x+r.width/2-d.x-d.width/2, r.y+r.height/2-d.y-d.height/2];
        });
    }""")
    assert len(offsets)==6 and all(abs(x)<2 and abs(y)<2 for x,y in offsets), offsets
    checks.append("chart_controls_align_with_visible_points")
    pg.locator("input.radar-pick").first.check();expect(pg.get_by_role("heading",level=1,name="Marks")).to_be_visible();expect(pg.locator(".radar-selection:visible")).to_contain_text("(2 exams)");expect(pg.get_by_text("6 saved subjects · 12 saved exams")).to_be_visible();expect(pg.get_by_text("Fixture syllabus topic")).to_be_visible();checks.append("chart_point_selects_in_place")
    pg.locator(".radar-index summary").click();pg.locator(".radar-index label").nth(1).click();expect(pg.locator("input.radar-pick").nth(1)).to_be_checked();checks.append("text_selection_for_overlapping_points");pg.locator(".radar-index a").first.click();expect(pg.get_by_role("heading",level=1,name="Subject details")).to_be_visible();checks.append("separate_subject_detail_link")
    open_page("results");expect(pg.get_by_text("Reported CGPA: 8.25")).to_be_visible();expect(pg.get_by_text("SGPA from saved grade points and credits: 7.50")).to_be_visible();shot("result")
    pg.get_by_role("heading",name="Semester 1",exact=True).click();expect(pg.get_by_text("SGPA from saved grade points and credits: Unavailable",exact=True)).to_be_visible();checks.append("switch_term_no_fake_sgpa")
    for page in ["home","marks","results","idcard"]:
        r=subprocess.run([a.driver.resolve(),"--locked",page],capture_output=True,text=True)
        assert r.returncode!=0 and r.stdout==""
    checks.append("locked_private_html_not_emitted")
    fixture_mode="--reference-bd6"
    for target,file in [("login","login"),("home","home"),("timetable","timetable"),("marks","marks"),("results","result")]:
        open_page(target)
        if target=="home":expect(pg.get_by_text("CGPA: Unavailable",exact=True)).to_be_visible();expect(pg.locator(".evidence-dots i")).to_have_count(0)
        if target=="timetable":expect(pg.get_by_role("link",name="Mon (4)")).to_be_visible()
        if target=="results":expect(pg.get_by_text("SGPA from saved grade points and credits: 8.50",exact=True)).to_be_visible()
        pg.screenshot(path=a.out/("bd6_"+file+".png"))
    checks.append("five_pinned_screenshot_fixtures_exported")
    assert not requests,requests
    assert fonts,"the pinned bundled font was not requested"
    checks.append("pinned_local_typeface_delivered")
    print(json.dumps({"host":"Chromium synthetic 411x891; no phone/device","version":b.version,"checks":checks,"external":0,"reference_lock":"Requires native PIN/OS capture; not simulated"}))
    b.close()
