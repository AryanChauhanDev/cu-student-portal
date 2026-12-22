#!/usr/bin/env bash
# Build a preview with the genuine, pinned AndroidX WebKit runtime. Never deploy.
set -euo pipefail
umask 077
android="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo="$(git -C "$android" rev-parse --show-toplevel)"
sdk="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-}}"
gradle="${CU_ANDROID_GRADLE:-gradle}"
out="${CU_WEBKIT_OUT:?Choose an output directory outside the source checkout}"
: "${sdk:?Set ANDROID_SDK_ROOT to SDK platform 36 and build-tools 36.0.0}"
tools="$sdk/build-tools/36.0.0"
for name in aapt2 apksigner zipalign dexdump; do [[ -x "$tools/$name" ]] || { echo "Missing $name" >&2; exit 2; }; done
for name in "$gradle" git unzip java python3; do command -v "$name" >/dev/null; done
mkdir -p "$out"
out="$(cd "$out" && pwd)"
case "$out/" in "$repo/"*) echo 'Choose an out-of-checkout build directory.' >&2; exit 2;; esac
[[ -z "$(git -C "$repo" status --porcelain)" ]] || { echo 'The source checkout must be clean.' >&2; exit 2; }
source_commit="$(git -C "$repo" rev-parse HEAD)"
source_tree="$(git -C "$repo" rev-parse HEAD^{tree})"
work="$(mktemp -d "$out/.webkit-stage.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
export CU_WEBKIT_JNI_ROOT="$work/native" CU_WEBKIT_GRADLE_OUT="$work/gradle-build"
mkdir -p "$CU_WEBKIT_JNI_ROOT"

# Resolve the real Google Maven dependency and complete graph before expensive SDK/NDK work.
# No alternative artifact repository, downloaded class shim or fixture is substituted.
"$gradle" --no-daemon --console=plain --project-cache-dir "$work/project-cache" \
  -p "$android/webkit-preview" recordWebKitRuntime
proof="$CU_WEBKIT_GRADLE_OUT/verified-webkit-runtime.tsv"
[[ -s "$proof" ]]

# The established SDK-only build is the independent byte source of the four native libraries.
export CU_ANDROID_OUT="${CU_ANDROID_OUT:-$out/sdk-only}"
export CU_ANDROID_ABIS='arm64-v8a armeabi-v7a x86_64 x86'
bash "$android/build-preview.sh"
base="$CU_ANDROID_OUT/cu-portal-rust-preview.apk"
for abi in $CU_ANDROID_ABIS; do
  path="lib/$abi/libcu_portal.so"
  mkdir -p "$CU_WEBKIT_JNI_ROOT/$abi"
  unzip -p "$base" "$path" > "$CU_WEBKIT_JNI_ROOT/$abi/libcu_portal.so"
  [[ -s "$CU_WEBKIT_JNI_ROOT/$abi/libcu_portal.so" ]]
done

"$gradle" --no-daemon --console=plain --project-cache-dir "$work/project-cache" \
  -p "$android/webkit-preview" assembleDebug recordWebKitRuntime
unsigned="$(find "$CU_WEBKIT_GRADLE_OUT/outputs/apk/debug" -maxdepth 1 -name '*-debug-unsigned.apk' -type f)"
[[ -n "$unsigned" && -f "$unsigned" ]]
"$tools/zipalign" -P 16 -f 4 "$unsigned" "$work/aligned.apk"
"$tools/apksigner" sign --ks "$CU_ANDROID_OUT/preview-debug.keystore" --ks-key-alias cu-rust-preview \
  --ks-pass pass:android --key-pass pass:android --out "$work/verified.apk" "$work/aligned.apk"
"$tools/apksigner" verify --verbose --print-certs "$work/verified.apk" > "$work/signature.txt"
"$tools/zipalign" -c -P 16 4 "$work/verified.apk"
"$tools/aapt2" dump badging "$work/verified.apk" > "$work/badging.txt"
"$tools/aapt2" dump badging "$base" > "$work/base-badging.txt"
for manifest in "$work/base-badging.txt" "$work/badging.txt"; do
  # Ignore diagnostic fields such as platformBuildVersion; require the actual
  # package ID/version/SDK and permission sets to remain identical.
  awk -F"'" '
    /^package:/ {print "package", $2, "versionCode", $4, "versionName", $6}
    /^sdkVersion:|^targetSdkVersion:|^uses-(permission|feature)(-sdk-[0-9]+)?:/ {print}
  ' "$manifest" | LC_ALL=C sort -u > "$manifest.scope"
done
if ! cmp -s "$work/base-badging.txt.scope" "$work/badging.txt.scope"; then
  diff -u "$work/base-badging.txt.scope" "$work/badging.txt.scope" >&2 || true
  echo 'The WebKit package changed platform scope; no APK was delivered.' >&2
  exit 3
fi

# Never call a preview WebKit-enabled if its signed dex merely refers to names
# as strings: require actual definition of both genuine published library classes.
python3 - "$work/verified.apk" "$base" "$android/src/main/assets" "$tools/dexdump" <<'PY'
import pathlib, re, subprocess, sys, tempfile, zipfile
final, base, assets, dump = sys.argv[1:]
# DEX string data uses modified UTF-8. dexdump can emit those original byte
# sequences, including surrogate encodings in unrelated Kotlin string literals.
# Verify class descriptor lines as ASCII bytes without decoding the full dump.
expected = {b"androidx/webkit/WebStorageCompat", b"androidx/webkit/WebViewFeature"}
with zipfile.ZipFile(final) as signed, zipfile.ZipFile(base) as bare, tempfile.TemporaryDirectory() as tmp:
    for asset in pathlib.Path(assets).iterdir():
        if asset.is_file() and signed.read("assets/"+asset.name) != asset.read_bytes():
            raise SystemExit("Wrong packaged asset: "+asset.name)
    for cue in ("assets/ui_click_nav.wav", "assets/ui_click_action.wav"):
        if signed.getinfo(cue).compress_type != zipfile.ZIP_STORED:
            raise SystemExit("Packaged audio descriptor cannot be opened: "+cue)
    libs={f"lib/{abi}/libcu_portal.so" for abi in ("arm64-v8a","armeabi-v7a","x86_64","x86")}
    if libs!={name for name in signed.namelist() if name.startswith("lib/") and name.endswith(".so")}:
        raise SystemExit("Unexpected ABI/library content")
    for path in sorted(libs):
        if signed.read(path)!=bare.read(path):
            raise SystemExit("Changed Rust ABI in packaging: "+path)
    found=set()
    for name in signed.namelist():
        if not re.fullmatch(r"classes[0-9]*\.dex",name):
            continue
        dex=pathlib.Path(tmp)/name
        dex.write_bytes(signed.read(name))
        proc=subprocess.Popen([dump,str(dex)],stdout=subprocess.PIPE)
        for line in proc.stdout:
            match=re.match(rb"^\s*Class descriptor\s*:\s*'L([^']+);'",line)
            if match and match[1] in expected:
                found.add(match[1])
        if proc.wait()!=0:
            raise SystemExit("DEX verification failed: "+name)
    if found!=expected:
        raise SystemExit("Missing genuine WebKit Android classes: "+str(expected-found))
    print("Exact assets/native bytes and both AndroidX WebKit class definitions verified.")
PY
[[ "$source_commit" == "$(git -C "$repo" rev-parse HEAD)" && -z "$(git -C "$repo" status --porcelain)" ]]
python3 - "$work/verified.apk" "$source_commit" "$source_tree" > "$work/provenance.txt" <<'PY'
import hashlib, pathlib, sys
apk, source, tree=sys.argv[1:]
digest=hashlib.sha256()
with pathlib.Path(apk).open('rb') as stream:
    for chunk in iter(lambda: stream.read(1024*1024), b''): digest.update(chunk)
print("source", source)
print("tree", tree)
print("apk-sha256", digest.hexdigest())
print("apk-bytes", pathlib.Path(apk).stat().st_size)
print("platform-capability remains unverified until checked on a physical WebView provider")
PY
for name in signature.txt badging.txt provenance.txt; do cp -- "$work/$name" "$out/$name"; done
cp -- "$proof" "$out/verified-webkit-runtime.tsv"
mv -- "$work/verified.apk" "$out/cu-portal-rust-webkit-preview.apk"
printf 'Local AndroidX WebKit debug preview: %s\n' "$out/cu-portal-rust-webkit-preview.apk"
