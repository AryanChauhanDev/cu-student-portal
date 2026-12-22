#!/usr/bin/env bash
set -euo pipefail
dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
out="$(mktemp -d)"
trap 'rm -rf -- "$out"' EXIT
fixture="$dir/web-storage-fixture"
main="$dir/../src/main/java/com/aryan/custudentportal/rustpreview/PreviewBrowserData.java"
javac -encoding UTF-8 -d "$out" "$main" $(find "$fixture" -name '*.java')
java -cp "$out" com.aryan.custudentportal.rustpreview.BrowserCleanupFixtureTest present
rm -- "$out/androidx/webkit/WebViewFeature.class" "$out/androidx/webkit/WebStorageCompat.class"
java -cp "$out" com.aryan.custudentportal.rustpreview.BrowserCleanupFixtureTest
