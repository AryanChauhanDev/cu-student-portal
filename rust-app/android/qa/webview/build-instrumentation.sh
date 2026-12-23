#!/usr/bin/env bash
# Build only a separate lab runner. The application's APK is read, never modified.
set -euo pipefail
umask 077
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
: "${ANDROID_SDK_ROOT:?}" "${CU_TEST_APK:?}" "${CU_TEST_KEYSTORE:?}" "${CU_WEBVIEW_LAB_OUT:?}"
tools="$ANDROID_SDK_ROOT/build-tools/36.0.0"
platform="$ANDROID_SDK_ROOT/platforms/android-36/android.jar"
mkdir -p "$CU_WEBVIEW_LAB_OUT"
export CU_WEBVIEW_LAB_OUT="$(realpath "$CU_WEBVIEW_LAB_OUT")"
out="$CU_WEBVIEW_LAB_OUT/instrumentation"; mkdir -p "$out/classes" "$out/dex"
"$tools/apksigner" verify --verbose --print-certs "$CU_TEST_APK" > "$out/app-signature.txt"
"$tools/aapt2" dump badging "$CU_TEST_APK" > "$out/app-badging.txt"
package="$(sed -n "s/^package: name='\([^']*\)'.*/\1/p" "$out/app-badging.txt")"
[[ "$package" =~ ^com\.aryan\.custudentportal\.rustpreview(\.[a-z]+)?$ ]]
grep -q '^application-debuggable' "$out/app-badging.txt"
grep -q "native-code:.*'x86_64'" "$out/app-badging.txt"
printf '%s\n' "$package" > "$CU_WEBVIEW_LAB_OUT/package.txt"
cat > "$out/AndroidManifest.xml" <<MANIFEST
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="org.cuportal.fixtureqa">
<uses-sdk android:minSdkVersion="29" android:targetSdkVersion="35" />
<application android:debuggable="true" android:allowBackup="false" android:label="Synthetic WebView QA" />
<instrumentation android:name="org.cuportal.fixtureqa.FixtureInstrumentation" android:targetPackage="$package" android:functionalTest="true" />
</manifest>
MANIFEST
javac -encoding UTF-8 -source 8 -target 8 -bootclasspath "$tools/core-lambda-stubs.jar:$platform" \
  -d "$out/classes" "$here/FixtureInstrumentation.java"
(cd "$out/classes" && jar cf "$out/classes.jar" .)
"$tools/d8" --min-api 29 --lib "$platform" --output "$out/dex" "$out/classes.jar"
"$tools/aapt2" link --manifest "$out/AndroidManifest.xml" -I "$platform" -o "$out/unsigned.apk"
(cd "$out/dex" && zip -q "$out/unsigned.apk" classes.dex)
"$tools/zipalign" -f 4 "$out/unsigned.apk" "$out/aligned.apk"
"$tools/apksigner" sign --ks "$CU_TEST_KEYSTORE" --ks-key-alias cu-rust-preview \
  --ks-pass pass:android --key-pass pass:android --out "$out/fixture-runner.apk" "$out/aligned.apk"
"$tools/apksigner" verify --verbose --print-certs "$out/fixture-runner.apk" > "$out/runner-signature.txt"
cmp <(grep '^Signer #1 certificate SHA-256 digest:' "$out/app-signature.txt") \
     <(grep '^Signer #1 certificate SHA-256 digest:' "$out/runner-signature.txt")
sha256sum "$CU_TEST_APK" > "$CU_WEBVIEW_LAB_OUT/apk-before.sha256"
