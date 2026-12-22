#!/usr/bin/env python3
"""Run synthetic scoped Rust documents in desktop Chromium. No live CUIMS/device claim."""
import argparse
import json
import shutil
import subprocess
from pathlib import Path
from urllib.parse import urlsplit
from playwright.sync_api import expect, sync_playwright

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--driver", type=Path, required=True)
    p.add_argument("--chromium", default="chromium")
    p.add_argument("--screenshots", type=Path)
    arg = p.parse_args()
    driver = arg.driver.resolve(strict=True)
    chromium = shutil.which(arg.chromium)
    if not chromium:
        raise SystemExit("Chromium unavailable; no visual check.")
    mode = "--synthetic"
    checks = []
    blocked = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=chromium, headless=True)
        ctx = browser.new_context(java_script_enabled=False, viewport={"width":390, "height":844})
        def intercept(route):
            target = urlsplit(route.request.url)
            if route.request.url == "https://cu-preview.invalid/assets/inter.ttf":
                font = Path(__file__).resolve().parents[2]/"app/src/main/res/font/inter_regular.ttf"
                route.fulfill(status=200,content_type="font/ttf",body=font.read_bytes()); return
            if ((target.scheme, target.netloc) != ("https","cu-preview.invalid") or
                not target.path.startswith("/screen/") or target.query):
                blocked.append(route.request.url); route.abort(); return
            selector = target.path.removeprefix("/screen/")
            r = subprocess.run([driver, mode, selector], capture_output=True, text=True)
            route.fulfill(status=200 if r.returncode == 0 else 403, content_type="text/html", body=r.stdout)
        ctx.route("**/*", intercept)
        page = ctx.new_page()
        def title(text):
            expect(page.get_by_role("heading", name=text, exact=True, level=1)).to_be_visible()
        def checkpoint(name):
            checks.append(name)
            if arg.screenshots is not None:
                arg.screenshots.mkdir(exist_ok=True, parents=True)
                page.screenshot(path=arg.screenshots/(name + ".png"), full_page=True)
        # This is an already-unlocked synthetic fixture, not a bypass through signed-out login.
        page.goto("https://cu-preview.invalid/screen/home")
        title("Home")
        expect(page.get_by_text("CGPA: 0.00",exact=True)).to_be_visible()
        expect(page.get_by_role("navigation",name="Quick access").get_by_role("link")).to_have_count(8)
        checkpoint("home_quick_actions")
        page.get_by_role("link",name="Timetable",exact=True).click()
        title("Timetable")
        expect(page.get_by_role("heading",name="Sun · Today")).to_be_visible()
        expect(page.get_by_text("Now · 10:00 AM – 10:40 AM")).to_be_visible()
        expect(page.get_by_text("Up next · 10:55 AM – 12:00 PM")).to_be_visible()
        page.get_by_role("link",name="Mon (1)").click()
        expect(page.get_by_text("Fixture Monday")).to_be_visible()
        expect(page.get_by_text("Fixture Current")).to_have_count(0)
        checkpoint("weekday_navigation")
        page.get_by_role("link",name="Marks",exact=True).click()
        title("Marks")
        expect(page.get_by_text("Synthetic Midterm")).not_to_be_visible()
        page.get_by_text("Fixture Algorithms · 1 assessment").click()
        expect(page.get_by_text("0 / 20",exact=True)).to_be_visible()
        checkpoint("expand_assessment")
        page.get_by_role("link",name="Result",exact=True).click()
        expect(page.get_by_role("heading",name="Semester 2")).to_be_visible()
        expect(page.get_by_text("Grade points: Unavailable")).to_be_visible()
        checkpoint("result_metadata")
        page.get_by_role("link",name="Home",exact=True).click()
        page.get_by_role("link",name="Fees",exact=True).click()
        expect(page.get_by_text("Full fee totals unavailable.",exact=False)).to_be_visible()
        expect(page.get_by_text("Synthetic Receipt")).to_be_visible()
        checkpoint("partial_fee_receipt")
        page.get_by_role("link",name="Home",exact=True).click()
        page.get_by_role("link",name="All subjects",exact=True).click(); title("Subjects")
        page.get_by_text("Fixture Algorithms",exact=True).click()
        page.get_by_role("link",name="Open subject detail").click()
        title("Subject details"); expect(page.get_by_text("Mon: 10:00 AM",exact=False)).to_be_visible()
        page.get_by_text("EX101 · Fixture course plan").click(); expect(page.get_by_text("Fixture unit 2")).to_be_visible()
        expect(page.get_by_text("2026-01-03 · Present")).to_have_count(0)
        expect(page.get_by_role("heading",name="Local attendance notes")).to_have_count(0)
        checkpoint("subject_detail_and_plan_excludes_local_notes")
        page.get_by_role("link",name="Home",exact=True).click()
        page.get_by_role("link",name="Prediction",exact=True).click(); title("Prediction")
        page.get_by_role("link",name="7 days",exact=True).click()
        expect(page.get_by_text("1 scheduled class in 7 days.",exact=False)).to_be_visible()
        expect(page.get_by_text("Safe to miss up to 0 classes at 75%.",exact=True)).to_be_visible()
        checkpoint("scoped_horizon")
        page.get_by_role("link",name="Home",exact=True).click()
        page.get_by_role("link",name="More",exact=True).click();title("More")
        expect(page.get_by_role("navigation",name="More options").get_by_role("link")).to_have_count(11)
        page.get_by_role("link",name="Settings",exact=True).click(); title("Settings")
        expect(page.get_by_text("Section: Fixture Section")).to_be_visible();checkpoint("more_and_preferences")
        page.get_by_role("link",name="Home",exact=True).click();page.get_by_role("link",name="ID Card",exact=True).click()
        expect(page.get_by_text("University UID: hidden.")).to_be_visible()
        expect(page.get_by_text("Show UID for this view")).to_have_count(0);checkpoint("safe_id_card")
        mode = "--locked"
        response = page.goto("https://cu-preview.invalid/screen/fees")
        assert response.status == 403
        expect(page.get_by_text("Synthetic Receipt")).to_have_count(0)
        checks.append("lock_rechecks_navigation")
        assert not blocked, blocked
        print(json.dumps({"surface":"desktop Chromium, synthetic scoped snapshot", "version":browser.version,
                          "passed":len(checks),"cases":checks,"requests_outside_fixture":len(blocked)}))
        browser.close()
if __name__=="__main__":
    main()
