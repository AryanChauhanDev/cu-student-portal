#!/usr/bin/env python3
"""Synthetic browser checks of the full course key and direct semester selector."""
import argparse
import json
from pathlib import Path
import subprocess

from playwright.sync_api import expect, sync_playwright


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("chromium", "driver", "repo", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    base = "https://cu-preview.invalid"
    font = (args.repo / "rust-app/android/src/main/assets/inter.ttf").read_bytes()
    args.out.mkdir(parents=True, exist_ok=True)
    mode = "--visual-fixture"
    checks, traffic = [], []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(args.chromium.resolve()), headless=True)
        for width, height, text, theme, motion in (
            (320, 640, 1, "dark", "reduce"), (411, 891, 1, "dark", "no-preference"),
            (411, 891, 1, "light", "reduce"), (320, 568, 2, "dark", "reduce"),
            (411, 891, 2, "light", "no-preference"),
        ):
            context = browser.new_context(
                java_script_enabled=False, service_workers="block", reduced_motion=motion,
                viewport={"width": width, "height": height}, color_scheme=theme,
            )

            def respond(route):
                url = route.request.url
                if url == base + "/assets/inter.ttf":
                    return route.fulfill(content_type="font/ttf", body=font)
                if url in {f"{base}/screen/{name}" for name in ("marks", "results")}:
                    data = subprocess.check_output(
                        [args.driver.resolve(), mode, url.split("/")[-1]], timeout=10
                    )
                    if theme == "light":
                        data = data.replace(b'data-theme="dark"', b'data-theme="light"', 1)
                    if text == 2:
                        data = data.replace(b"<style>", b"<style>:root{font-size:32px!important}", 1)
                    return route.fulfill(content_type="text/html", body=data)
                traffic.append(url)
                return route.abort()

            context.route("**/*", respond)
            page = context.new_page()
            mark_url = base + "/screen/marks"
            result_url = base + "/screen/results"
            profile = {"width": width, "height": height, "scale": text, "theme": theme, "motion": motion}

            def ck(name):
                checks.append(dict(profile, assertion=name))

            def open_(url):
                page.goto(url)
                page.evaluate("document.fonts.ready")

            def no_overflow():
                measurements = page.evaluate("""() => {
                    const sc = document.querySelector('.academic-scroll');
                    return [document.documentElement.scrollWidth, window.innerWidth, sc.scrollWidth, sc.clientWidth];
                }""")
                assert measurements[0] <= measurements[1] and measurements[2] <= measurements[3], (
                    profile, measurements,
                )

            open_(mark_url)
            no_overflow()
            key = page.locator(".radar-key")
            expect(key.locator(".radar-key-name")).to_have_count(6)
            for name in ("Audio Programming", "Information Design", "Numerical Methods"):
                row = key.get_by_text(name, exact=True)
                expect(row).to_be_visible()
                dimensions = row.evaluate("e => [e.scrollWidth, e.clientWidth, getComputedStyle(e).textOverflow]")
                assert dimensions[0] <= dimensions[1] + 1 and dimensions[2] != "ellipsis", (profile, name, dimensions)
            assert not page.locator(".radar-index").evaluate("e => e.open")
            expect(page.locator("svg .radar-axis-index text")).to_have_text(["01", "02", "03", "04", "05", "06"])
            ck("full_key_visible_with_numbered_axes_before_disclosure")
            offsets = page.locator(".radar-control").evaluate("""chart => {
                const dots=chart.querySelectorAll("svg circle");
                return [...chart.querySelectorAll("input.radar-pick")].map((radio, i) => {
                    const r=radio.getBoundingClientRect(),d=dots[i].getBoundingClientRect();
                    return [r.x+r.width/2-d.x-d.width/2, r.y+r.height/2-d.y-d.height/2];
                });
            }""")
            assert len(offsets) == 6 and all(abs(x) < 2 and abs(y) < 2 for x, y in offsets), (profile, offsets)
            ck("chart_hit_targets_aligned")
            entry = key.locator("label").filter(has_text="Information Design")
            assert entry.bounding_box()["height"] >= 44
            entry.click()
            related = page.locator("#" + entry.get_attribute("for"))
            expect(related).to_be_checked()
            expect(page.locator(".radar-selection:visible")).to_contain_text("Information Design: 70.0%")
            ck("visible_full_name_selects_real_radar_point")
            related.focus()
            related.press("ArrowRight")
            expect(page.get_by_role("radio", name="Numerical Methods: 90.0% (2 exams)", exact=True)).to_be_checked()
            ck("keyboard_arrow_uses_native_chart_radios")
            if width == 411 and text == 1:
                open_(mark_url)
                page.screenshot(path=args.out / f"marks-{theme}.png", animations="disabled")
                key.scroll_into_view_if_needed()
                page.screenshot(path=args.out / f"marks-full-key-{theme}.png", animations="disabled")

            open_(result_url)
            no_overflow()
            expect(page.locator(".result-scale meter")).to_have_attribute("value", "8.25")
            scale_lines = page.locator(".result-scale > span").evaluate("""e => {
                const range = document.createRange();
                range.selectNodeContents(e);
                return [...range.getClientRects()].filter(x => x.width && x.height).length;
            }""")
            assert scale_lines == 1, (profile, scale_lines)
            ck("cgpa_scale_label_does_not_wrap")
            expect(page.get_by_text("Reported CGPA: 8.25", exact=True)).to_be_visible()
            first = page.get_by_role("radio", name="Semester 2", exact=True)
            expect(first).to_be_checked()
            expect(page.locator(".semester-panel:visible")).to_have_count(1)
            expect(page.get_by_text("SGPA from saved grade points and credits: 7.50", exact=True)).to_be_visible()
            for tab in page.locator(".semester-tab").all():
                assert tab.bounding_box()["height"] >= 44
            ck("real_cgpa_scale_and_latest_semester")
            first.focus()
            first.press("ArrowRight")
            second = page.get_by_role("radio", name="Semester 1", exact=True)
            expect(second).to_be_checked()
            expect(page.locator(".semester-panel:visible")).to_have_count(1)
            expect(page.get_by_text("SGPA from saved grade points and credits: Unavailable", exact=True)).to_be_visible()
            assert page.url == result_url
            ck("keyboard_semester_selection_no_fake_gpa_or_navigation")
            page.get_by_role("heading", name="Semester 2", exact=True).click()
            expect(first).to_be_checked()
            no_overflow()
            ck("visible_semester_tab_access_and_overflow")
            if width == 411 and text == 1:
                open_(result_url)
                page.screenshot(path=args.out / f"results-{theme}.png", animations="disabled")
            mode = "--reference-bd6"
            open_(result_url)
            expect(page.get_by_text("Reported CGPA: Unavailable", exact=True)).to_be_visible()
            expect(page.locator(".result-scale meter")).to_have_count(0)
            ck("unknown_cgpa_not_plotted_as_zero")
            mode = "--visual-fixture"
            context.close()
        assert not traffic, traffic
        print(json.dumps({"passed": len(checks), "checks": checks, "outside_fixture": 0,
                          "scope": "Desktop Chromium synthetic UI; text enlargement simulated with root font size."}))
        browser.close()


if __name__ == "__main__":
    main()
