#!/usr/bin/env python3
"""Render attendance preview/receipt fixtures offline. No WebView, CUIMS or real profile."""
import argparse
import json
from pathlib import Path
import subprocess

from playwright.sync_api import expect, sync_playwright

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--driver",type=Path,required=True)
    p.add_argument("--chromium",required=True)
    p.add_argument("--screenshots",type=Path)
    args=p.parse_args()
    driver=args.driver.resolve(strict=True)
    cases=[
        ("review","Review attendance","2 rows are available to review."),
        ("empty","Review attendance","3 rows were withheld"),
        ("saved","Attendance saved","Confirmed local save: 2 of 2"),
        ("partial","Attendance import incomplete","1 reviewed row was not confirmed saved."),
        ("stale","Attendance review expired","no longer current"),
        ("cancelled","Attendance review cancelled","cancelled before saving"),
        ("unavailable","Save not confirmed","No reliable save receipt"),
    ]
    with sync_playwright() as automation:
        browser=automation.chromium.launch(executable_path=args.chromium,headless=True)
        ctx=browser.new_context(java_script_enabled=False,viewport={"width":360,"height":780})
        unexpected=[]
        def stop(route):
            unexpected.append(route.request.resource_type)
            route.abort()
        ctx.route("**/*",stop)
        page=ctx.new_page()
        for fixture,title,phrase in cases:
            doc=subprocess.run([str(driver),fixture],capture_output=True,text=True,check=True).stdout
            page.set_content(doc)
            expect(page.get_by_role("main")).to_be_visible()
            expect(page.get_by_role("heading",name=title,exact=True,level=1)).to_be_visible()
            expect(page.get_by_text(phrase,exact=False)).to_be_visible()
            expect(page.get_by_role("status")).to_be_visible()
            expect(page.locator("a,button,form,input,iframe,script")).to_have_count(0)
            if fixture=="review":
                expect(page.get_by_role("heading",name="Synthetic Math <Lab> & Systems",exact=True)).to_be_visible()
                expect(page.get_by_role("listitem")).to_have_count(2)
                expect(page.get_by_text("No classes held; percentage unavailable.",exact=True)).to_be_visible()
                expect(page.get_by_text("Preview only. Nothing has been saved from this review.",exact=True)).to_be_visible()
                expect(page.locator(".receipt-count")).to_have_count(0)
                course_heading=page.get_by_role("heading",name="Course attendance",exact=True)
                assert course_heading.bounding_box()["y"] < 430, "Reviewable rows should be near the top"
                assert page.locator(".summary").evaluate("(node) => getComputedStyle(node).transform")=="none"
            elif fixture in ("saved","partial"):
                expect(page.locator(".receipt-count")).to_have_attribute("aria-hidden","true")
                expect(page.get_by_role("status")).to_contain_text("Confirmed local save:")
            else:
                expect(page.locator(".receipt-count")).to_have_count(0)
            if args.screenshots is not None:
                args.screenshots.mkdir(exist_ok=True,parents=True)
                page.screenshot(path=args.screenshots/(fixture+".png"),full_page=True)
        reduced_motion_checks=0
        sample=subprocess.run([str(driver),"review"],capture_output=True,text=True,check=True).stdout
        for scheme in ("dark","light"):
            page.set_viewport_size({"width":280,"height":620})
            page.emulate_media(color_scheme=scheme,reduced_motion="reduce")
            page.set_content(sample)
            assert page.locator(".summary").evaluate("(node) => getComputedStyle(node).animationName")=="none"
            assert page.locator("html").evaluate("(node) => node.scrollWidth <= node.clientWidth")
            background=page.locator("html").evaluate("(node) => getComputedStyle(node).backgroundColor")
            assert (background=="rgb(0, 0, 0)")==(scheme=="dark")
            if args.screenshots is not None:
                page.screenshot(path=args.screenshots/("review-compact-"+scheme+".png"),full_page=True)
            reduced_motion_checks+=1
        assert not unexpected,unexpected
        print(json.dumps({"surface":"desktop Chromium with synthetic input only","version":browser.version,
             "reduced_motion_compact_variants":reduced_motion_checks,
             "passed":len(cases),"fixtures":[s[0] for s in cases],"network_requests":len(unexpected)}))
        browser.close()
if __name__=="__main__":
    main()
