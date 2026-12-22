#!/usr/bin/env python3
"""Check the shared Rust shell with fixtures in Chromium, not a physical Android device."""
import argparse
import json
import math
from pathlib import Path
import subprocess
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

BASE = "https://cu-preview.invalid"
ASSET = BASE + "/assets/inter.ttf"


def luminance(hex_color):
    if len(hex_color) == 4:
        hex_color = "#" + "".join(ch * 2 for ch in hex_color[1:])
    values = [int(hex_color[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return sum(
        weight * (v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4)
        for weight, v in zip((.2126, .7152, .0722), values, strict=True)
    )


def contrast(a, b):
    lo, hi = sorted((luminance(a), luminance(b)))
    return (hi + .05) / (lo + .05)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("chromium", "driver", "out"):
        p.add_argument("--" + arg, type=Path, required=True)
    a = p.parse_args()
    executable, driver = a.chromium.resolve(strict=True), a.driver.resolve(strict=True)
    a.out.mkdir(parents=True, exist_ok=True)
    font = (Path(__file__).resolve().parents[2] / "app/src/main/res/font/inter_regular.ttf").read_bytes()
    checks, outside, values = [], [], {}
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(executable), headless=True)
        # Test narrow and landscape layouts. Light is driven by the existing
        # data-theme renderer output; only the synthetic fixture changes mode.
        for theme, width, height in (("dark", 320, 680), ("dark", 411, 891), ("light", 411, 891), ("light", 760, 310)):
            ctx = browser.new_context(
                java_script_enabled=False, service_workers="block", reduced_motion="reduce",
                viewport={"width": width, "height": height}, device_scale_factor=1,
            )

            def serve(route):
                u = urlsplit(route.request.url)
                if route.request.url == ASSET:
                    route.fulfill(status=200, body=font, content_type="font/ttf")
                    return
                if (u.scheme, u.netloc) != ("https", "cu-preview.invalid") or not u.path.startswith("/screen/"):
                    outside.append(route.request.url)
                    route.abort()
                    return
                segment = u.path.removeprefix("/screen/") + ("?" + u.query if u.query else "")
                mode = "--signed-out" if segment == "login" else "--visual-fixture"
                proc = subprocess.run([driver, mode, segment], capture_output=True, check=False)
                html = proc.stdout.replace(b'data-theme="dark"', b'data-theme="light"', 1) if theme == "light" else proc.stdout
                route.fulfill(status=200 if proc.returncode == 0 else 403, body=html, content_type="text/html")

            ctx.route("**/*", serve)
            page = ctx.new_page()
            label = f"{theme}_{width}x{height}"

            def jump(segment):
                resp = page.goto(BASE + "/screen/" + segment)
                assert resp.status == 200
                page.evaluate("document.fonts.ready")
                assert page.evaluate("document.documentElement.scrollWidth === innerWidth"), segment

            jump("login")
            expect(page.get_by_role("heading", name="Login with CUIMS", level=1)).to_be_visible()
            expect(page.get_by_role("link", name="Open CUIMS Students")).to_have_attribute("href", "/portal/students")
            expect(page.get_by_role("link", name="Open CUIMS UIMS")).to_have_attribute("href", "/portal/uims")
            expect(page.locator("input")).to_have_count(0)
            assert not page.evaluate("document.getAnimations().length")
            checks.append(label + "_clear_credentials_free_entry")
            if width == 411:
                page.screenshot(path=a.out / (label + "_login.png"), animations="disabled")

            jump("home")
            nav = page.get_by_role("navigation", name="Academic pages")
            assert nav.get_by_role("link").all_text_contents() == ["Marks", "Home", "Timetable", "Result"]
            assert nav.get_by_role("link", name="Home").get_attribute("aria-current") == "page"
            for tab in nav.get_by_role("link").all():
                assert tab.bounding_box()["height"] >= 44
                mask = tab.evaluate("node => getComputedStyle(node, '::before').maskImage")
                assert mask.startswith('url("data:image/svg+xml,'), mask
            t = nav.get_by_role("link", name="Timetable")
            page.keyboard.press("Tab")
            t.focus()
            assert t.evaluate("node => getComputedStyle(node).outlineWidth") == "2px"
            assert t.evaluate("node => node.matches(':focus-visible')")
            before = nav.bounding_box()
            page.locator(".academic-scroll").evaluate("n => n.scrollTop = n.scrollHeight")
            assert nav.bounding_box() == before and before["y"] + before["height"] <= height + .5
            assert not page.evaluate("document.getAnimations().length")
            checks.append(label + "_fixed_dock_icons_tap_focus_reduced_motion")
            colors = page.evaluate("""() => {
                const r = getComputedStyle(document.documentElement);
                return Object.fromEntries(['canvas','surface','text','muted','focus','accent','accent-ink','on-brand']
                    .map(k => [k, r.getPropertyValue('--'+k).trim()]));
            }""")
            if theme == "dark":
                assert colors["canvas"] == "#000"
            ratios = {
                "surface_text": contrast(colors["surface"], colors["text"]),
                "surface_muted": contrast(colors["surface"], colors["muted"]),
                "canvas_link": contrast(colors["canvas"], colors["accent"]),
                "brand_text": contrast(colors["accent-ink"], colors["on-brand"]),
                "surface_focus": contrast(colors["surface"], colors["focus"]),
            }
            assert all(math.isfinite(x) for x in ratios.values())
            assert min(v for k, v in ratios.items() if k != "surface_focus") >= 4.5
            assert ratios["surface_focus"] >= 3
            values[theme] = {k: round(v, 2) for k, v in ratios.items()}
            checks.append(label + "_contrast")
            page.locator(".academic-scroll").evaluate("n => n.scrollTop = 0")
            t.evaluate("node => node.blur()")
            if width == 411:
                page.screenshot(path=a.out / (label + "_home.png"), animations="disabled")
            t.click()
            expect(page.get_by_role("heading", name="Timetable", level=1)).to_be_visible()
            expect(page.get_by_role("link", name="Timetable", exact=True)).to_have_attribute("aria-current", "page")

            ctx.close()

        ctx = browser.new_context(java_script_enabled=False, reduced_motion="no-preference")
        ctx.route("**/*", serve)
        page = ctx.new_page()
        jump("forecast")
        assert page.locator("h1").evaluate("e => getComputedStyle(e.parentNode).animationName") == "cu-enter"
        for label, value in (("Classes attended", "27"), ("Classes held", "34")):
            page.get_by_label(label, exact=True).fill(value)
        page.get_by_role("button", name="Calculate").click()
        expect(page.get_by_role("status")).to_contain_text("You can miss up to 2 classes")
        expect(page.get_by_label("Classes attended")).to_have_value("27")
        expect(page.get_by_label("Classes held")).to_have_value("34")
        page.get_by_label("Attendance target (%)").fill("80")
        page.get_by_role("button", name="Calculate").click()
        expect(page.get_by_role("status")).to_contain_text("Must attend 1 consecutive class")
        checks.append("edit_calculation_without_reentering_totals")
        page.get_by_role("link", name="Try an attendance what-if").click()
        for label, value in (("Current classes attended", "8"), ("Current classes held", "10"),
                             ("Future classes to miss", "2"), ("Future classes to attend", "1")):
            page.get_by_label(label, exact=True).fill(value)
        page.get_by_role("button", name="Compare plan").click()
        expect(page.get_by_role("status")).to_contain_text("Projected: 69.2% (9/13)")
        expect(page.get_by_label("Future classes to miss")).to_have_value("2")
        expect(page.get_by_label("Current classes held")).to_have_value("10")
        checks.append("edit_what_if_without_reentering_counts")
        ctx.close()
        assert not outside, outside
        browser.close()
    print(json.dumps({"passed": len(checks), "checks": checks, "contrast_ratios": values,
                      "external_requests": 0, "scope": "offline Chromium renderer, synthetic records"}))


if __name__ == "__main__":
    main()
