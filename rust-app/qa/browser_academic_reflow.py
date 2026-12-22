#!/usr/bin/env python3
"""Check desktop synthetic Rust academic pages at narrow widths and enlarged text."""
import argparse
import json
import subprocess
from pathlib import Path

from playwright.sync_api import expect, sync_playwright


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("chromium", "driver"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    base = "https://cu-preview.invalid"
    driver = args.driver.resolve()
    font = (Path(__file__).resolve().parents[1] / "android/src/main/assets/inter.ttf").read_bytes()
    tabs = ("Marks", "Home", "Timetable", "Result")
    screens = {"marks": "Marks", "home": "Home", "timetable": "Timetable", "results": "Result"}
    blocked = []
    checks = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(args.chromium.resolve()), headless=True)
        for width, height, scale in ((320, 568, 1), (320, 568, 2), (411, 891, 2), (667, 375, 2)):
            context = browser.new_context(
                java_script_enabled=False, service_workers="block", reduced_motion="reduce",
                viewport={"width": width, "height": height},
            )

            def respond(route):
                url = route.request.url
                if url == base + "/assets/inter.ttf":
                    return route.fulfill(content_type="font/ttf", body=font)
                if url in {base + "/screen/" + key for key in screens}:
                    key = url.split("/")[-1]
                    document = subprocess.check_output([driver, "--visual-fixture", key], timeout=10)
                    if scale == 2:
                        # Emulate a larger root font on this fixture without changing the viewport.
                        document = document.replace(b"<style>", b"<style>:root{font-size:32px!important}", 1)
                    return route.fulfill(content_type="text/html", body=document)
                blocked.append(url)
                return route.abort()

            context.route("**/*", respond)
            page = context.new_page()
            for key, title in screens.items():
                page.goto(base + "/screen/" + key)
                page.evaluate("document.fonts.ready")
                expect(page.get_by_role("heading", level=1, name=title, exact=True)).to_be_visible()
                dock = page.get_by_role("navigation", name="Academic pages")
                for label in tabs:
                    link = dock.get_by_role("link", name=label, exact=True)
                    expect(link).to_be_visible()
                    box = link.bounding_box()
                    assert box["width"] >= 44 and box["height"] >= 44, (width, scale, key, label, box)
                    lines = link.evaluate("""e => {
                        const range = document.createRange();
                        range.selectNodeContents(e);
                        return [...range.getClientRects()].filter(x => x.width && x.height).length;
                    }""")
                    assert lines == 1, (width, scale, key, label, lines)
                expect(dock.get_by_role("link", name=title, exact=True)).to_have_attribute("aria-current", "page")
                geometry = page.evaluate("""() => {
                    const content = document.querySelector('.academic-scroll');
                    const dock = document.querySelector('nav[aria-label="Academic pages"]');
                    const c = content.getBoundingClientRect(), d = dock.getBoundingClientRect();
                    return {client:content.clientWidth, scroll:content.scrollWidth,
                           viewport:window.innerHeight, bottom:c.bottom, dockTop:d.top,
                           dockBottom:d.bottom, contentHeight:c.height,
                           body:document.body.scrollWidth, page:document.documentElement.clientWidth};
                }""")
                assert geometry["scroll"] <= geometry["client"] and geometry["body"] <= geometry["page"], (width, scale, key, geometry)
                assert geometry["contentHeight"] >= 120 and geometry["bottom"] <= geometry["dockTop"] + 1, (width, scale, key, geometry)
                assert geometry["dockBottom"] <= geometry["viewport"] + 1, (width, scale, key, geometry)
                if key == "home":
                    for control in page.get_by_role("navigation", name="Home options").get_by_role("link").all():
                        box = control.bounding_box()
                        assert box["height"] >= 44 and box["width"] >= 44, (width, scale, box)
                checks.append({"route": key, "width": width, "height": height, "text_scale": scale})
            context.close()
        assert not blocked, blocked
        print(json.dumps({"passed": len(checks), "profiles": checks, "chromium": browser.version,
                          "outside_fixture": 0, "scope": "Synthetic desktop Chromium CSS text-resize simulation"}))
        browser.close()


if __name__ == "__main__":
    main()
