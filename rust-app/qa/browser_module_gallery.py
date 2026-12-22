#!/usr/bin/env python3
"""The real Rust secondary-page renderer, with synthetic records in desktop Chromium."""
import argparse
import json
import subprocess
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

BASE = "https://cu-preview.invalid"
MODULES = {
    "messages": ("Messages", "Lab group briefing", "No saved messages"),
    "datesheet": ("Date Sheet", "Information design", "No saved exams"),
    "leaves": ("Leaves", "Local travel request", "No saved leave applications"),
    "notices": ("Notices", "Library desk hours", "No saved notices"),
    "fees": ("Fees", "Sample tuition assessment", "No saved fee entries"),
    "hostel": ("Hostel & Mess", "Mess schedule", "No saved hostel or mess entries"),
}
LABELS = {slug: title for slug, (title, _, _) in MODULES.items()}
LABELS.update({"idcard": "ID Card", "more": "More", "settings": "Settings"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--driver", type=Path, required=True)
    parser.add_argument("--chromium", type=Path, required=True)
    parser.add_argument("--screenshots", type=Path)
    args = parser.parse_args()
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)
    driver = args.driver.resolve(strict=True)
    font = Path(__file__).resolve().parents[1] / "android/src/main/assets/inter.ttf"
    mode = "filled"
    theme = "dark"
    text_scale = 100
    checks = []
    outside = []

    with sync_playwright() as pw:
        browser = pw.chromium.launch(
            executable_path=str(args.chromium.resolve(strict=True)), headless=True
        )
        ctx = browser.new_context(
            java_script_enabled=False,
            reduced_motion="reduce",
            viewport={"width": 390, "height": 844},
            device_scale_factor=1,
        )

        def route_page(route):
            u = urlsplit(route.request.url)
            if route.request.url == BASE + "/assets/inter.ttf":
                route.fulfill(content_type="font/ttf", body=font.read_bytes())
                return
            if (
                (u.scheme, u.netloc) != ("https", "cu-preview.invalid")
                or not u.path.startswith("/screen/")
                or u.query
                or u.fragment
            ):
                outside.append(route.request.url)
                route.abort()
                return
            slug = u.path.removeprefix("/screen/")
            result = subprocess.run(
                [str(driver), mode, theme, slug],
                capture_output=True,
                text=True,
                timeout=10,
                check=False,
            )
            body = result.stdout
            if result.returncode == 0 and text_scale != 100:
                # Apply the same root-font scaling before load, without requiring
                # script or a CSS insertion callback in the script-disabled browser.
                body = body.replace(
                    "</head>",
                    f"<style>:root {{font-size:{text_scale}% !important}}</style></head>",
                    1,
                )
            route.fulfill(
                status=200 if result.returncode == 0 else 403,
                content_type="text/html",
                body=body,
            )

        ctx.route("**/*", route_page)
        page = ctx.new_page()
        page.set_default_timeout(12_000)
        page.set_default_navigation_timeout(15_000)

        def open_page(slug, status=200):
            response = page.goto(f"{BASE}/screen/{slug}")
            assert response.status == status, (slug, mode, theme, response.status)
            if status == 200:
                expect(
                    page.get_by_role("heading", level=1, name=LABELS[slug], exact=True)
                ).to_be_visible()

        def layout():
            assert page.locator("html").evaluate(
                "el => el.scrollWidth <= el.clientWidth + 1"
            )
            assert page.locator(".academic-scroll").evaluate(
                "el => el.scrollWidth <= el.clientWidth + 1"
            )
            assert page.locator(".cu-tool-page a, .cu-tool-row, .cu-tool-back").evaluate_all(
                "anchors => anchors.every(a => a.getBoundingClientRect().height >= 44)"
            )
            assert page.locator(
                ".cu-tool-intro, .cu-tool-row, .cu-tool-group"
            ).evaluate_all(
                "items => items.every(a => getComputedStyle(a).animationName === 'none')"
            )

        for viewport in [320, 390, 560]:
            page.set_viewport_size({"width": viewport, "height": 844})
            for theme in ["dark", "light"]:
                for slug, title in LABELS.items():
                    open_page(slug)
                    expect(page.locator("html")).to_have_attribute("data-theme", theme)
                    layout()
                    if slug in MODULES:
                        expect(
                            page.get_by_role("heading", name=MODULES[slug][1], exact=True)
                        ).to_be_visible()
                        expect(page.get_by_role("link", name="Refresh from CUIMS")).to_have_attribute(
                            "href", "/screen/autosync"
                        )
                        expect(page.get_by_role("link", name="Add local entry")).to_have_count(0)
                    if args.screenshots and viewport == 390 and theme == "dark":
                        page.screenshot(path=args.screenshots / f"{slug}.png")
                    checks.append(f"{slug}:{theme}:{viewport}:layout_touch_and_reduced_motion")

        page.set_viewport_size({"width": 320, "height": 844})
        text_scale = 200
        for theme in ["dark", "light"]:
            for slug in LABELS:
                open_page(slug)
                assert page.locator("html").evaluate(
                    "el => parseFloat(getComputedStyle(el).fontSize) >= 32"
                )
                layout()
                checks.append(f"{slug}:{theme}:320:200_percent_reflow")
                if args.screenshots and slug in ("datesheet", "fees", "settings") and theme == "dark":
                    page.screenshot(path=args.screenshots / f"{slug}-200.png")

        text_scale = 100
        page.set_viewport_size({"width": 390, "height": 844})
        theme = "dark"
        open_page("more")
        menu = page.get_by_role("navigation", name="More options", exact=True)
        expect(menu.get_by_role("link")).to_have_count(11)
        assert menu.get_by_role("heading").all_text_contents() == [
            "Academics", "Campus tools", "Your workspace"
        ]
        checks.append("more_groups_preserve_all_destinations")
        for slug in MODULES:
            action = menu.get_by_role("link", name=LABELS[slug], exact=True)
            action.focus()
            assert action.evaluate(
                "el => getComputedStyle(el).outlineStyle !== 'none' || getComputedStyle(el).boxShadow !== 'none'"
            )
            action.press("Enter")
            expect(page.get_by_role("heading", name=LABELS[slug], level=1, exact=True)).to_be_visible()
            page.get_by_role("link", name="All tools", exact=True).click()
            expect(page.get_by_role("heading", name="More", level=1, exact=True)).to_be_visible()
            checks.append(slug + ":keyboard_and_back")

        open_page("messages")
        expect(page.get_by_role("heading", name="Project sign-up", exact=True)).to_be_visible()
        expect(page.get_by_role("link", name="Edit Project sign-up")).to_have_count(0)
        expect(page.locator('a[href="/screen/edit-module-43"]')).to_have_count(0)
        open_page("notices")
        expect(page.get_by_role("heading", name="Project sign-up", exact=True)).to_have_count(0)
        expect(page.get_by_role("link", name="Edit Project sign-up")).to_have_count(0)
        checks.append("read_only_entry_stays_in_its_module_and_legacy_edit_is_absent")

        open_page("datesheet")
        expect(page.get_by_text("Tomorrow", exact=True)).to_be_visible()
        expect(page.get_by_text("In 3 days", exact=True)).to_be_visible()
        expect(page.locator('time[datetime="2026-01-25"]')).to_have_text("2026-01-25")
        expect(page.locator(".cu-exam-date").first).to_have_text("Jan25")
        checks.append("dated_exam_metadata_and_local_countdown")
        mode = "invalid-date"
        open_page("datesheet")
        unknown_exam = page.locator("article").filter(
            has=page.get_by_role("heading", name="Information design", exact=True)
        )
        expect(unknown_exam.get_by_text("Date: Date not published", exact=True)).to_be_visible()
        expect(unknown_exam.locator("time,.cu-exam-date,.cu-tool-countdown")).to_have_count(0)
        checks.append("unknown_exam_date_remains_unknown")
        mode = "filled"
        open_page("leaves")
        expect(page.get_by_text("Status: Pending", exact=True)).to_be_visible()
        expect(page.get_by_text("Status: Approved", exact=True)).to_be_visible()
        checks.append("observed_leave_status")
        open_page("fees")
        expect(
            page.get_by_role("img", name="Total: ₹13570.00 · Paid: ₹11720.00 · Due: ₹1850.00")
        ).to_be_visible()
        totals = page.locator(".cu-fee-grid")
        expect(totals.get_by_text("₹1,850.00", exact=True)).to_be_visible()
        expect(totals.get_by_text("₹13,570.00", exact=True)).to_be_visible()
        expect(totals.get_by_text("₹11,720.00", exact=True)).to_be_visible()
        checks.append("snapshot_displays_exact_regional_currency_without_rounding")
        mode = "partial-fees"
        open_page("fees")
        expect(page.get_by_text("Full fee totals unavailable.", exact=False)).to_be_visible()
        expect(page.get_by_text("Recorded balance due: ₹1850.00", exact=True)).to_be_visible()
        expect(page.get_by_text("Recorded amount:", exact=False)).to_have_count(0)
        expect(page.locator(".cu-fee-grid")).to_have_count(0)
        checks.append("fee_totals_only_for_one_verified_complete_snapshot")

        mode = "filled"
        open_page("settings")
        sound = page.get_by_role("link", name="Interface sounds", exact=True)
        expect(sound).to_have_attribute("href", "/screen/interface-sounds")
        expect(sound).to_have_accessible_description("Optional feedback for app controls.")
        for label in [
            "Change display preferences",
            "Open CUIMS",
            "Export encrypted backup",
            "Lock and privacy settings",
            "Review clearing local academic records",
            "Review sign-out",
            "Copy redacted sync status",
        ]:
            expect(page.get_by_role("link", name=label, exact=True)).to_have_count(1)
        for forbidden in [
            "Edit local profile", "Choose profile photo", "Change display or attendance target",
            "Review an encrypted backup for import", "Review legacy academic JSON as local data",
            "Paste an academic table for local review",
        ]:
            expect(page.get_by_role("link", name=forbidden, exact=True)).to_have_count(0)
        checks.append("display_privacy_and_export_preserved_without_local_import_or_edit")

        open_page("idcard")
        expect(page.get_by_text("University UID: hidden.", exact=True)).to_be_visible()
        expect(page.get_by_role("link", name="Show UID for this view")).to_have_attribute(
            "href", "/screen/reveal-uid"
        )
        mode = "reveal-uid"
        open_page("idcard")
        expect(page.get_by_text("University UID: SYNTHETIC-PRIVATE-UID")).to_be_visible()
        expect(page.get_by_role("link", name="Hide UID")).to_have_attribute("href", "/screen/hide-uid")
        mode = "read-only"
        open_page("idcard")
        assert "SYNTHETIC-PRIVATE-UID" not in page.content()
        expect(page.get_by_role("link", name="Show UID for this view")).to_have_count(0)
        expect(page.get_by_role("link", name="Choose profile photo")).to_have_count(0)
        open_page("settings")
        expect(page.get_by_role("link", name="Interface sounds", exact=True)).to_have_count(0)
        checks.append("UID_disclosure_and_native_hooks_fail_closed")

        for mode in ["empty", "unavailable", "locked"]:
            for slug, (_, title, empty) in MODULES.items():
                open_page(slug, 403 if mode == "locked" else 200)
                expect(page.get_by_text(title, exact=True)).to_have_count(0)
                if mode != "locked":
                    text = empty if mode == "empty" else "Section unavailable"
                    expect(page.get_by_role("heading", name=text, exact=True)).to_be_visible()
                    if args.screenshots and mode == "empty":
                        page.screenshot(path=args.screenshots / f"{slug}-empty.png")
                checks.append(f"{slug}:{mode}:no_record_disclosure")
        for slug in ("idcard", "more", "settings"):
            open_page(slug, 403)
            expect(page.get_by_text("Sample Student")).to_have_count(0)
            checks.append(f"{slug}:locked:no_private_html")

        assert not outside, outside
        print(
            json.dumps(
                {
                    "surface": "Desktop Chromium; synthetic records; no physical phone or live CUIMS",
                    "chromium": browser.version,
                    "passed": len(checks),
                    "outside_requests": len(outside),
                    "cases": checks,
                },
                ensure_ascii=False,
            )
        )
        browser.close()


if __name__ == "__main__":
    main()
