#!/usr/bin/env python3
"""Check real synthetic Rust documents for stationary tap targets during entrance."""
import argparse
import json
from pathlib import Path
import subprocess

from playwright.sync_api import expect, sync_playwright

BASE = "https://cu-preview.invalid"
MODULES = ("messages", "datesheet", "leaves", "notices", "fees", "hostel")
# JavaScript remains disabled for the app. DevTools advances the test animation
# deterministically without injecting styles, handlers, or a WebView bridge.
SAMPLE = """(link, container) => {
    const parent = link.closest(container);
    const animations = parent.getAnimations();
    const sample = () => {
        const {x, y, width, height} = link.getBoundingClientRect();
        return {x, y, width, height, opacity: Number(getComputedStyle(parent).opacity)};
    };
    if (animations.length !== 1) return {count: animations.length, samples: [sample(), sample()]};
    const animation = animations[0];
    const {delay, duration} = animation.effect.getTiming();
    animation.pause();
    animation.currentTime = delay + duration * .12;
    const early = sample();
    animation.currentTime = delay + duration * .84;
    const late = sample();
    animation.currentTime = delay + duration * .5;
    return {count: 1, samples: [early, late]};
}"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("repo", "driver", "module-driver", "chromium"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    font = (args.repo / "rust-app/android/src/main/assets/inter.ttf").read_bytes()
    driver = args.driver.resolve(strict=True)
    module_driver = args.module_driver.resolve(strict=True)
    documents = {
        f"{BASE}/screen/{page}": subprocess.check_output(
            [driver, "--synthetic", page], timeout=10
        )
        for page in ("home", "subjects")
    }
    checks, blocked = [], []
    for page in MODULES:
        url = f"{BASE}/screen/{page}"
        documents[url] = subprocess.check_output([module_driver, "filled", "dark", page], timeout=10)
        read_only = subprocess.check_output([module_driver, "read-only", "dark", page], timeout=10)
        forbidden = f'href="/screen/new-module-{page}"'.encode()
        assert forbidden not in read_only and forbidden not in documents[url], page
        checks.append({"route": page, "no_add_action_even_when_legacy_flag_is_set": True})

    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(args.chromium.resolve(strict=True)), headless=True)
        for width in (320, 390, 411):
            for motion in ("no-preference", "reduce"):
                context = browser.new_context(
                    java_script_enabled=False, service_workers="block",
                    viewport={"width": width, "height": 844}, reduced_motion=motion,
                )

                def respond(request):
                    url = request.request.url
                    if url == BASE + "/assets/inter.ttf":
                        return request.fulfill(content_type="font/ttf", body=font)
                    if url in documents:
                        return request.fulfill(content_type="text/html", body=documents[url])
                    blocked.append(url)
                    return request.abort()

                context.route("**/*", respond)
                page = context.new_page()
                clock = context.new_cdp_session(page)
                clock.send("Animation.enable")
                # Prevent a fast entrance from finishing while the browser loads the bundled font.
                clock.send("Animation.setPlaybackRate", {"playbackRate": 0.01})

                def open_screen(route):
                    response = page.goto(f"{BASE}/screen/{route}")
                    assert response.status == 200, (route, width, motion)
                    page.evaluate("document.fonts.ready")

                def check(link, scope, route, href):
                    expect(link).to_be_visible()
                    expect(link).to_have_attribute("href", href)
                    result = link.evaluate(SAMPLE, scope)
                    early, late = result["samples"]
                    assert max(abs(early[k] - late[k]) for k in ("x", "y", "width", "height")) < .2, (
                        route, href, width, motion, result,
                    )
                    assert min(early["width"], early["height"]) >= 44, (route, href, width, motion, result)
                    if motion == "no-preference":
                        assert result["count"] == 1 and early["opacity"] < late["opacity"], (
                            route, href, width, motion, result,
                        )
                    else:
                        assert result["count"] == 0, (route, href, width, motion, result)
                    checks.append({"route": route, "href": href, "width": width, "motion": motion})

                open_screen("home")
                home = page.locator(".identity-header")
                subjects = home.get_by_role("link", name="All subjects", exact=True)
                check(home.get_by_role("link", name="Open profile and ID card", exact=True),
                      ".identity-header", "home", "/screen/idcard")
                check(subjects, ".identity-header", "home", "/screen/subjects")
                check(home.get_by_role("link", name="Settings", exact=True),
                      ".identity-header", "home", "/screen/settings")
                subjects.click()  # Ascertain the actual route works with the Home fade paused.
                expect(page.get_by_role("heading", level=1, name="Subjects", exact=True)).to_be_visible()
                assert page.url == BASE + "/screen/subjects"
                checks.append({"route": "home", "subjects_click": True, "width": width, "motion": motion})

                for module in MODULES:
                    open_screen(module)
                    refresh = page.locator(".cu-tool-intro").get_by_role("link", name="Refresh from CUIMS", exact=True)
                    check(refresh, ".cu-tool-intro", module, "/screen/autosync")
                    expect(page.get_by_role("link", name="Add local entry", exact=True)).to_have_count(0)

                context.close()
        assert not blocked, blocked
        print(json.dumps({"passed": len(checks), "checks": checks, "chromium": browser.version,
                          "outside_fixture": 0, "scope": "Offline Chromium synthetic renderer; no Android device or live sync claim"}))
        browser.close()


if __name__ == "__main__":
    main()
