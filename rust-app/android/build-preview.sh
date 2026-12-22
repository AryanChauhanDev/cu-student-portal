#!/usr/bin/env bash
# Compile Rust for Android, build a preview-only APK, then verify its alignment
# and local debug signature. This never installs, publishes, or signs a release.
set -euo pipefail
umask 077
android="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
project="$(cd -- "$android/.." && pwd)"
sdk="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-}}"
ndk="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
: "${sdk:?Set ANDROID_SDK_ROOT to an Android SDK with platform 36 and build-tools 36.0.0}"
: "${ndk:?Set ANDROID_NDK_HOME to Android NDK 27c or later}"
tools="$sdk/build-tools/36.0.0"
platform="$sdk/platforms/android-36/android.jar"
# javac needs Android's official Java-8 lambda compiler stubs. These are
# compiler-only: do not dex or package them as application bytecode.
lambda="$tools/core-lambda-stubs.jar"

if [[ "$(uname -s)" == Linux && "$(uname -m)" == x86_64 ]]; then
  host=linux-x86_64
elif [[ "$(uname -s)" == Darwin ]]; then
  host=darwin-x86_64
else
  printf 'Configure a supported Linux x86_64 or macOS NDK host.
' >&2; exit 2
fi
clang="$ndk/toolchains/llvm/prebuilt/$host/bin"
for f in aapt2 apksigner d8 zipalign; do
  [[ -x "$tools/$f" ]] || { printf 'Missing build tool: %s
' "$tools/$f" >&2; exit 2; }
done
[[ -r "$platform" ]] || { printf 'Missing Android platform file: %s
' "$platform" >&2; exit 2; }
[[ -r "$lambda" ]] || { printf 'Missing Android build-tools lambda stubs: %s
' "$lambda" >&2; exit 2; }
command -v cargo >/dev/null; command -v java >/dev/null; command -v keytool >/dev/null; command -v zip >/dev/null
command -v unzip >/dev/null; command -v cmp >/dev/null
if [[ -n "${ECJ_JAR:-}" ]]; then
  [[ -r "$ECJ_JAR" ]] || { printf 'ECJ_JAR is not readable.
' >&2; exit 2; }
  compiler=(java -jar "$ECJ_JAR")
else
  command -v javac >/dev/null || { printf 'JDK javac is required (or set ECJ_JAR).
' >&2; exit 2; }
  compiler=(javac)
fi

out="${CU_ANDROID_OUT:-$android/build}"
mkdir -p -- "$out"
out="$(cd -- "$out" && pwd)"
scratch="$(mktemp -d "$out/.stage.XXXXXXXX")"
trap 'rm -rf -- "$scratch"' EXIT
export CARGO_TARGET_DIR="$out/cargo"
mkdir -p "$scratch/classes" "$scratch/apk" "$scratch/assets"
app="$android/src/main"
assets=(cuims_attendance_capture.js cuims_visible_section.js inter.ttf inter-license.txt ui_click_nav.wav ui_click_action.wav)
for asset in "${assets[@]}"; do
  [[ -s "$app/assets/$asset" ]] || { printf 'Missing bounded app asset: %s\n' "$asset" >&2; exit 2; }
  cp -- "$app/assets/$asset" "$scratch/assets/"
done
while IFS= read -r -d '' src; do sources+=("$src"); done < <(find "$app/java" -name '*.java' -type f -print0)
"${compiler[@]}" -encoding UTF-8 -source 8 -target 8 -bootclasspath "$lambda:$platform" -d "$scratch/classes" "${sources[@]}"
(cd "$scratch/classes" && zip -q -r "$scratch/classes.jar" .)
"$tools/d8" --min-api 29 --lib "$platform" --output "$scratch/apk" "$scratch/classes.jar"
"$tools/aapt2" compile --dir "$app/res" -o "$scratch/res.zip"
"$tools/aapt2" link --debug-mode --rename-manifest-package com.aryan.custudentportal.rustpreview.identityrepair -I "$platform" --manifest "$app/AndroidManifest.xml" \
  -0 wav -A "$scratch/assets" -o "$scratch/unsigned.apk" "$scratch/res.zip"

for abi in ${CU_ANDROID_ABIS:-arm64-v8a armeabi-v7a x86_64 x86}; do
  case "$abi" in
    arm64-v8a) target=aarch64-linux-android; driver=aarch64-linux-android29-clang ;;
    armeabi-v7a) target=armv7-linux-androideabi; driver=armv7a-linux-androideabi29-clang ;;
    x86_64) target=x86_64-linux-android; driver=x86_64-linux-android29-clang ;;
    x86) target=i686-linux-android; driver=i686-linux-android29-clang ;;
    *) printf 'Unsupported preview ABI: %s
' "$abi" >&2; exit 2 ;;
  esac
  [[ -x "$clang/$driver" ]] || { printf 'Missing NDK compiler: %s
' "$clang/$driver" >&2; exit 2; }
  target_key="$(printf %s "$target" | tr '[:lower:]-' '[:upper:]_')"
  cc_key="${target//-/_}"
  # cc-rs needs the SDK-qualified compiler too (for the bundled SQLite C source).
  env "CC_${cc_key}=$clang/$driver" "AR_${cc_key}=$clang/llvm-ar" \
      "CARGO_TARGET_${target_key}_LINKER=$clang/$driver"       "CARGO_TARGET_${target_key}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384"       cargo build --locked --manifest-path "$project/Cargo.toml" --lib --target "$target"
  mkdir -p "$scratch/apk/lib/$abi"
  cp -- "$CARGO_TARGET_DIR/$target/debug/libcu_portal.so" "$scratch/apk/lib/$abi/"
done
(cd "$scratch/apk" && zip -0q -r "$scratch/unsigned.apk" .)
"$tools/zipalign" -P 16 -f 4 "$scratch/unsigned.apk" "$scratch/aligned.apk"

# Separate key and applicationId: this APK cannot replace any legacy CU install.
key="$out/preview-debug.keystore"
if [[ ! -f "$key" ]]; then
  keytool -genkeypair -keystore "$scratch/preview-debug.keystore" -storepass android -keypass android     -alias cu-rust-preview -keyalg RSA -keysize 2048 -validity 10000     -dname "CN=CU Portal Rust Preview Debug,O=Local Developer,C=US"
  mv -- "$scratch/preview-debug.keystore" "$key"
fi
"$tools/apksigner" sign --ks "$key" --ks-key-alias cu-rust-preview --ks-pass pass:android   --key-pass pass:android --out "$scratch/cu-portal-rust-preview.apk" "$scratch/aligned.apk"
"$tools/apksigner" verify --verbose --print-certs "$scratch/cu-portal-rust-preview.apk"
"$tools/zipalign" -c -P 16 4 "$scratch/cu-portal-rust-preview.apk"
for asset in "${assets[@]}"; do
  if ! unzip -p "$scratch/cu-portal-rust-preview.apk" "assets/$asset" | cmp -s - "$app/assets/$asset"; then
    printf 'Signed APK is missing exact app asset %s. No APK moved to the local output.\n' "$asset" >&2
    exit 3
  fi
done
# AssetFileDescriptor requires PCM in an uncompressed ZIP entry.
for cue in ui_click_nav.wav ui_click_action.wav; do
  if ! unzip -lv "$scratch/cu-portal-rust-preview.apk" "assets/$cue" | grep -E 'Stored[[:space:]].*assets/ui_click_[a-z]+\.wav$' >/dev/null; then
    printf 'Signed APK cannot open the packaged audio cue: %s\n' "$cue" >&2
    exit 3
  fi
done
mv -- "$scratch/cu-portal-rust-preview.apk" "$out/cu-portal-rust-preview.apk"
printf '
Local preview APK only: %s
' "$out/cu-portal-rust-preview.apk"
