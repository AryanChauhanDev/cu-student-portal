#!/usr/bin/env python3
"""CUIMS-only private Rust documents in synthetic Chromium; no Android or live login."""
import argparse
import json
from pathlib import Path
import subprocess

from playwright.sync_api import expect, sync_playwright

BASE = "https://cu-preview.invalid"
MODULES = {
    "messages": "Lab group briefing",
    "datesheet": "Information design",
    "leaves": "Local travel request",
    "notices": "Library desk hours",
    "fees": "Sample tuition assessment",
    "hostel": "Mess schedule",
}
ACADEMICS = {
    "home": "Synthetic Student",
    "subjects": "Fixture Algorithms",
    "subject-1": "Fixture Algorithms",
    "timetable": "Fixture Current",
    "timetable-1": "Fixture Monday",
    "marks": "Fixture Algorithms",
    "results": "Semester 2",
    "prediction": "Next 30 days",
    "prediction-7": "Next 7 days",
    "idcard": "Synthetic Student",
    "more": None,
    "settings": "Synthetic Student",
    "sync": "Open CUIMS Students",
    "autosync": "Open CUIMS Students",
}
FORBIDDEN = (
    "/screen/new-", "/screen/edit-profile", "/screen/edit-subject-", "/screen/edit-slot-",
    "/screen/edit-assessment-", "/screen/edit-result-", "/screen/edit-module-",
    "/screen/correct-attendance-note-", "/screen/choose-horizon-",
    "/screen/import-backup", "/screen/import-legacy-backup", "/screen/select-photo",
    "/screen/forecast", "/screen/scenario", "/action/manual-import",
)
LEGACY_SCREENS = (
    "new-subject", "edit-subject-1", "new-slot", "edit-slot-1",
    "new-assessment", "new-result", "new-module-fees", "new-attendance-note-1",
    "correct-attendance-note-1", "select-photo", "edit-profile",
    "import-backup", "import-legacy-backup", "choose-horizon-30",
)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("driver", "module-driver", "repo", "chromium"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    driver = args.driver.resolve(strict=True)
    modules = args.module_driver.resolve(strict=True)
    font = (args.repo / "rust-app/android/src/main/assets/inter.ttf").read_bytes()
    labels = ACADEMICS | MODULES
    mode = "--synthetic"
    blocked = []
    checks = []

    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(args.chromium.resolve(strict=True)), headless=True)
        ctx = browser.new_context(
            viewport={"width": 390, "height": 844}, java_script_enabled=False,
            reduced_motion="reduce", service_workers="block",
        )

        def respond(request):
            url = request.request.url
            if url == BASE + "/assets/inter.ttf":
                return request.fulfill(content_type="font/ttf", body=font)
            if url.startswith(BASE + "/screen/"):
                key = url.removeprefix(BASE + "/screen/")
                if key in labels or key in LEGACY_SCREENS:
                    command = (
                        [modules, "filled", "dark", key]
                        if mode == "--synthetic" and key in MODULES
                        else [driver, mode, key]
                    )
                    response = subprocess.run(command, capture_output=True, timeout=10)
                    return request.fulfill(
                        status=200 if response.returncode == 0 else 403,
                        content_type="text/html", body=response.stdout,
                    )
            blocked.append(url)
            return request.abort()

        ctx.route("**/*", respond)
        page = ctx.new_page()
        for mode in ("--synthetic", "--cuims-empty", "--cuims-missing", "--locked"):
            for key, expected_text in labels.items():
                response = page.goto(BASE + "/screen/" + key)
                assert response.status == (403 if mode == "--locked" else 200), (mode, key)
                if mode == "--locked":
                    assert not response.body(), (key, "locked document not empty")
                else:
                    expect(page.get_by_role("heading", level=1)).to_be_visible()
                    links = page.locator("a[href]").evaluate_all("nodes => nodes.map(a => a.getAttribute('href'))")
                    assert all(h.startswith("/") and not h.startswith("//") for h in links), (mode, key, links)
                    assert not any(h.startswith(b) for h in links for b in FORBIDDEN), (mode, key, links)
                    if key in ("sync", "autosync"):
                        assert [h for h in links if h.startswith("/portal/")] == ["/portal/students"], (mode, key, links)
                    expect(page.locator("form, textarea, input[type='text'], input[type='number']")).to_have_count(0)
                    expect(page.locator("img[src^='data:']")).to_have_count(0)
                    assert "LOCAL-ONLY-SENTINEL" not in page.locator("main").inner_html()
                    if mode == "--synthetic" and expected_text is not None:
                        assert expected_text in page.locator("main").inner_text(), (key, expected_text)
                    if key in MODULES:
                        expect(page.get_by_role("link", name="Refresh from CUIMS")).to_have_attribute("href", "/screen/autosync")
                        if mode == "--cuims-missing":
                            expect(page.get_by_role("heading", name="Section unavailable", exact=True)).to_be_visible()
                        if mode == "--cuims-empty":
                            expect(page.get_by_text("No entries in the saved CUIMS observation.", exact=True)).to_be_visible()
                    if key == "home" and mode in ("--cuims-empty", "--cuims-missing"):
                        expect(page.get_by_text("CGPA: Unavailable", exact=True)).to_be_visible()
                        expect(page.get_by_text("Student name unavailable", exact=True)).to_be_visible()
                        expect(page.locator(".ring, .evidence-dots")).to_have_count(0)
                    if key == "subjects" and mode in ("--cuims-empty", "--cuims-missing"):
                        text = "No saved subjects." if mode == "--cuims-empty" else "Subjects unavailable on this device."
                        expect(page.get_by_text(text, exact=True)).to_be_visible()
                    if key == "settings" and mode == "--cuims-missing":
                        expect(page.get_by_role("link", name="Change display preferences")).to_have_attribute("href", "/screen/edit-preferences")
                        expect(page.get_by_role("link", name="Export encrypted backup")).to_have_attribute("href", "/screen/export-backup")
                checks.append({"route": key, "mode": mode})
        mode = "--synthetic"
        for key in LEGACY_SCREENS:
            response = page.goto(BASE + "/screen/" + key)
            assert response.status == 403 and not response.body(), key
            checks.append({"route": key, "mode": "legacy_private_route_refused"})
        ctx.close()
        version = browser.version
        browser.close()

    assert not blocked, blocked
    print(json.dumps({"passed": len(checks), "checks": checks, "chromium": version,
                      "outside_fixture": 0, "scope": "Synthetic Rust HTML; Android native permissions, real device and live CUIMS are separate checks"}))

if __name__ == "__main__":
    main()
