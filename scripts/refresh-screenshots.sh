#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CU_SHOTS="$(mktemp -d)"
trap 'rm -rf "$CU_SHOTS"' EXIT
./gradlew :app:testDebugUnitTest --tests '*.ScreenshotTest' --rerun-tasks "$@"
for screen in login home timetable marks result lock; do
  test -s "$CU_SHOTS/$screen.png"
done
cp "$CU_SHOTS"/*.png docs/screenshots/
git diff --stat -- docs/screenshots
