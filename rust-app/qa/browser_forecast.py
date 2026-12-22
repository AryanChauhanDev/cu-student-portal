#!/usr/bin/env python3
"""Drive the actual Rust-rendered form in desktop Chromium without contacting CUIMS.

Requires Playwright, Chromium, and the built offline preview_document example.
This is not an Android WebView/device test. All page requests are fulfilled
locally; localhost itself is not required.
"""
import argparse
import json
import subprocess
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--driver",type=Path,required=True)
    ap.add_argument("--chromium",default="chromium")
    args=ap.parse_args()
    import shutil
    executable=shutil.which(args.chromium)
    if not executable: raise SystemExit("Chromium unavailable; no browser pass")
    driver=args.driver.resolve(strict=True)
    results=[]
    with sync_playwright() as p:
        browser=p.chromium.launch(executable_path=executable,headless=True,args=["--disable-dev-shm-usage"])
        ctx=browser.new_context(java_script_enabled=False,viewport={"width":390,"height":844})
        unexpected=[]
        def fulfill(route):
            uri=urlsplit(route.request.url)
            if route.request.url == "https://cu-preview.invalid/assets/inter.ttf":
                font = Path(__file__).resolve().parents[2]/"app/src/main/res/font/inter_regular.ttf"
                route.fulfill(status=200,content_type="font/ttf",body=font.read_bytes()); return
            if (uri.scheme,uri.netloc)!=("https","cu-preview.invalid") or not uri.path.startswith("/screen/"):
                unexpected.append(route.request.url); route.abort(); return
            selector=uri.path[len("/screen/"):] + ("?"+uri.query if uri.query else "")
            proc=subprocess.run([driver,selector],capture_output=True,text=True,check=False)
            route.fulfill(status=200 if not proc.returncode else 404,content_type="text/html; charset=utf-8",body=proc.stdout)
        ctx.route("**/*",fulfill)
        page=ctx.new_page()
        page.goto("https://cu-preview.invalid/screen/login")
        expect(page.get_by_role("heading",name="Login with CUIMS")).to_be_visible()
        expect(page.get_by_role("link",name="Open CUIMS Students")).to_have_attribute("href","/portal/students")
        page.get_by_role("link",name="Offline attendance forecast").click()
        expect(page.get_by_role("heading",name="Offline attendance forecast")).to_be_visible()
        results.append("from_login_open_offline_forecast")
        for a,n,target,expected,label in [
            (27,34,75,"You can miss up to 2 classes","safe_absences"),
            (25,35,75,"Must attend 5 consecutive classes","recover_deficit"),
            (7,8,100,"cannot be reached","impossible_target"),
            (10,3,75,"Enter whole-number totals","invalid_totals")
        ]:
            page.get_by_label("Classes attended").fill(str(a))
            page.get_by_label("Classes held").fill(str(n))
            page.get_by_label("Attendance target (%)").fill(str(target))
            page.get_by_role("button",name="Calculate").click()
            expect(page.get_by_role("status")).to_contain_text(expected)
            results.append(label)
        page.get_by_role("link",name="Try an attendance what-if").click()
        expect(page.get_by_role("heading",name="Attendance what-if")).to_be_visible()
        results.append("forecast_to_what_if")
        inputs = [
            "Current classes attended", "Current classes held",
            "Future classes to miss", "Future classes to attend",
            "Target attendance (%)",
        ]
        for values, expected, label in [
            ((8, 10, 2, 1, 75), ("Current: 80.0% (8/10)", "Projected: 69.2% (9/13)",
                                  "Attend 3 further consecutive classes"), "what_if_before_after"),
            ((0, 0, 0, 0, 75), ("Unavailable (no classes held)",
                                  "No projected classes; target not assessed"), "what_if_unavailable"),
            ((10, 3, 0, 0, 75), ("Invalid plan",), "what_if_invalid_totals"),
        ]:
            for field, value in zip(inputs, values, strict=True):
                page.get_by_label(field, exact=True).fill(str(value))
            page.get_by_role("button",name="Compare plan").click()
            for text in expected:
                expect(page.get_by_role("status")).to_contain_text(text)
            results.append(label)
        page.goto("https://cu-preview.invalid/screen/scenario?"
                  "attended=8&total=10&miss=2&attend=1&target=75&unknown=SYNTHETIC_NOT_ECHOED")
        expect(page.get_by_role("status")).to_contain_text("Invalid plan")
        expect(page.get_by_text("SYNTHETIC_NOT_ECHOED")).to_have_count(0)
        results.append("what_if_unknown_field")
        page.get_by_role("link",name="Back to attendance forecast").click()
        expect(page.get_by_role("heading",name="Offline attendance forecast")).to_be_visible()
        results.append("what_if_back_to_forecast")
        page.get_by_role("link",name="Back to CUIMS login").click()
        expect(page.get_by_role("heading",name="Login with CUIMS")).to_be_visible()
        results.append("return_to_login")
        if unexpected: raise AssertionError(f"unexpected non-preview requests: {unexpected}")
        print(json.dumps({"surface":"desktop Chromium, not an Android device","version":browser.version,
                          "passed":len(results),"checks":results,"external_requests":len(unexpected)}))
        ctx.close(); browser.close()
if __name__=="__main__": main()
