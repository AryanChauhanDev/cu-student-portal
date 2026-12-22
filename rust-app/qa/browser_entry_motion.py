#!/usr/bin/env python3
"""Verify stable login tap geometry throughout real Rust-rendered entrance motion."""
import argparse
import json
from pathlib import Path
import subprocess

from playwright.sync_api import expect, sync_playwright


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("driver", "chromium"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    base = "https://cu-preview.invalid"
    font = (Path(__file__).resolve().parents[1] / "android/src/main/assets/inter.ttf").read_bytes()
    login_url = base + "/screen/login"
    handoff = base + "/portal/students"
    login = subprocess.check_output([args.driver.resolve(), "--signed-out", "login"], timeout=10)
    intercepted_handoffs = []
    blocked = []
    checks = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(args.chromium.resolve()), headless=True)
        for width in (320, 390, 411):
            for motion in ("no-preference", "reduce"):
                context = browser.new_context(
                    java_script_enabled=False, service_workers="block",
                    viewport={"width": width, "height": 844}, reduced_motion=motion,
                )

                def respond(route):
                    url = route.request.url
                    if url == base + "/assets/inter.ttf":
                        return route.fulfill(content_type="font/ttf", body=font)
                    if url == login_url:
                        return route.fulfill(content_type="text/html", body=login)
                    if url == handoff:
                        # Intercept the exact app-local action. Never load or simulate CUIMS login.
                        intercepted_handoffs.append(url)
                        return route.fulfill(status=204)
                    blocked.append(url)
                    return route.abort()

                context.route("**/*", respond)
                page = context.new_page()
                page.goto(login_url)
                page.evaluate("document.fonts.ready")
                expect(page.get_by_role("link")).to_have_count(1)
                link = page.get_by_role("link", name="Login with CUIMS", exact=True)
                expect(link).to_have_attribute("href", "/portal/students")
                measurements = link.evaluate("""link => {
                    const card = link.closest('.entry-card');
                    const animations = card.getAnimations();
                    const sample = () => {
                        const b = link.getBoundingClientRect();
                        return {x:b.x, y:b.y, width:b.width, height:b.height,
                                opacity:Number(getComputedStyle(card).opacity)};
                    };
                    if (!animations.length) return {count:0, samples:[sample(), sample()]};
                    const [animation] = animations;
                    animation.pause();
                    animation.currentTime = 25;
                    const early = sample();
                    animation.currentTime = 164;
                    const later = sample();
                    animation.currentTime = 89;
                    return {count:animations.length, samples:[early, later]};
                }""")
                early, later = measurements["samples"]
                assert max(abs(early[k] - later[k]) for k in ("x", "y", "width", "height")) < 0.2, (
                    width, motion, measurements,
                )
                if motion == "no-preference":
                    assert measurements["count"] == 1 and early["opacity"] < later["opacity"], (
                        width, motion, measurements,
                    )
                else:
                    assert measurements["count"] == 0, (width, motion, measurements)
                assert early["height"] >= 44, (width, motion, measurements)
                # Activate the real link while the normal-motion card is paused mid-fade.
                with page.expect_request(handoff) as request:
                    link.click()
                assert request.value.is_navigation_request(), (width, motion)
                checks.append({"viewport": width, "motion": motion, "stable_geometry": True})
                context.close()
        assert not blocked, blocked
        assert intercepted_handoffs == [handoff] * len(checks), intercepted_handoffs
        print(json.dumps({"passed": len(checks), "checks": checks,
                          "chromium": browser.version, "outside_fixture": 0,
                          "scope": "Desktop Chromium synthetic renderer; no Android-device claim"}))
        browser.close()


if __name__ == "__main__":
    main()
