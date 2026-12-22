#!/usr/bin/env python3
"""Verify the exact script-free Rust entry UI. Never open the live CUIMS site."""
import argparse
import json
from pathlib import Path
import subprocess

from playwright.sync_api import expect, sync_playwright

BASE = "https://cu-preview.invalid"
PUBLIC = {
    "login": [("Login with CUIMS", "/portal/students")],
    "startup": [],
    "returning": [("Unlock saved academics", "/offline/unlock")],
    "startup-unavailable": [("Retry device check", "/screen/retry-startup")],
    "portal-blocked": [("Back to CUIMS login", "/screen/login")],
    "portal-unavailable": [("Back to CUIMS login", "/screen/login")],
}
DENIED = (
    "forecast", "forecast?attended=27&total=34&target=75",
    "scenario", "scenario?attended=8&total=10&miss=2&attend=1&target=75",
    "offline-sections", "preview-status", "home", "/portal/uims",
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--driver", type=Path, required=True)
    parser.add_argument("--chromium", type=Path, required=True)
    args = parser.parse_args()
    driver = args.driver.resolve(strict=True)
    font = (Path(__file__).resolve().parents[1] / "android/src/main/assets/inter.ttf").read_bytes()
    docs = {f"{BASE}/screen/{page}": subprocess.check_output([driver, page], timeout=10) for page in PUBLIC}
    results, outside = [], []
    for path in DENIED:
        result = subprocess.run([driver, path], capture_output=True, timeout=10, check=False)
        assert result.returncode != 0 and not result.stdout, path
        results.append("retired_or_private_route_denied:" + path)

    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(args.chromium.resolve(strict=True)), headless=True)
        for width, height, enlarged in ((390, 844, False), (320, 568, True)):
            ctx = browser.new_context(
                java_script_enabled=False, service_workers="block", reduced_motion="reduce",
                viewport={"width": width, "height": height},
            )

            def respond(route):
                url = route.request.url
                if url == BASE + "/assets/inter.ttf":
                    return route.fulfill(body=font, content_type="font/ttf")
                if url in docs:
                    body = docs[url]
                    if enlarged:
                        body = body.replace(b"<style>", b"<style>:root{font-size:32px!important}", 1)
                    return route.fulfill(body=body, content_type="text/html")
                outside.append(url)
                return route.abort()

            ctx.route("**/*", respond)
            page = ctx.new_page()
            for route, links in PUBLIC.items():
                response = page.goto(f"{BASE}/screen/{route}")
                assert response.status == 200
                page.evaluate("document.fonts.ready")
                expect(page.locator("form,input,textarea,select,script,iframe,button")).to_have_count(0)
                expect(page.get_by_role("link")).to_have_count(len(links))
                assert page.evaluate("document.body.scrollWidth <= document.documentElement.clientWidth"), route
                for label, href in links:
                    link = page.get_by_role("link", name=label, exact=True)
                    expect(link).to_have_attribute("href", href)
                    rect = link.bounding_box()
                    assert rect["width"] >= 44 and rect["height"] >= 44, (route, width, rect)
                results.append(f"{route}:{width}px:{'200%' if enlarged else '100%'}")
            ctx.close()
        assert not outside, outside
        print(json.dumps({"passed": len(results), "checks": results, "external_requests": 0,
                          "chromium": browser.version, "scope": "offline Rust renderer only"}))
        browser.close()


if __name__ == "__main__":
    main()
