#!/usr/bin/env bash
# Host runner only. Creates a NEW lab AVD; never targets an existing phone/AVD.
set -euo pipefail
umask 077
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
: "${ANDROID_SDK_ROOT:?}" "${CU_WEBVIEW_LAB_OUT:?}" "${CU_TEST_APK:?}" "${CU_TEST_REPO:?}"
out="$(realpath "$CU_WEBVIEW_LAB_OUT")"
export ANDROID_AVD_HOME="$out/avd"
export PATH="$ANDROID_SDK_ROOT/platform-tools:$ANDROID_SDK_ROOT/emulator:$ANDROID_SDK_ROOT/cmdline-tools/latest/bin:$PATH"
if [[ "${1:-}" != --inside ]]; then
  [[ "$(uname -s)" == Linux && -c /dev/kvm ]] || { echo 'BLOCKED: Linux /dev/kvm is required; no TCG fallback.' >&2; exit 2; }
  [[ "${GITHUB_ACTIONS:-}" == true ]] || { echo 'Only the approved disposable GitHub Actions VM may run this wrapper.' >&2; exit 2; }
  sudo -n true
  [[ -r "$CU_TEST_APK" && -f "$out/instrumentation/fixture-runner.apk" ]]
  # AVD location must be new and lab-owned; no existing app/account data is used.
  [[ ! -e "$ANDROID_AVD_HOME" ]] || { echo 'Choose a fresh output directory.' >&2; exit 2; }
  mkdir -p "$ANDROID_AVD_HOME"
  printf 'no\n' | avdmanager create avd --name cuims_fixture_only --package 'system-images;android-34;google_apis_playstore;x86_64' --device pixel_5
  namespace="cuims-fixture-$$"
  acl="$(mktemp "$out/kvm-acl.XXXXXXXX")"
  getfacl -p /dev/kvm > "$acl"
  cleanup() { sudo -n ip netns delete "$namespace" 2>/dev/null || true; sudo -n setfacl --restore="$acl"; }
  trap cleanup EXIT
  sudo -n setfacl -m "u:$(id -u):rw" /dev/kvm
  sudo -n ip netns add "$namespace"
  sudo -n ip netns exec "$namespace" ip link set lo up
  # No veth, route, DNS forwarder, proxy or certificate exception is installed.
  sudo -n ip netns exec "$namespace" sudo -n -u "$(id -un)" env \
    HOME="$HOME" PATH="$PATH" JAVA_HOME="${JAVA_HOME:-}" ANDROID_SDK_ROOT="$ANDROID_SDK_ROOT" \
    ANDROID_AVD_HOME="$ANDROID_AVD_HOME" CU_WEBVIEW_LAB_OUT="$out" CU_TEST_APK="$CU_TEST_APK" \
    CU_TEST_REPO="$CU_TEST_REPO" CU_WEBVIEW_ISOLATED=1 bash "$here/run-isolated.sh" --inside
  sha256sum -c "$out/apk-before.sha256"
  exit
fi
[[ "${CU_WEBVIEW_ISOLATED:-}" == 1 ]]
python3 - <<'PY'
import json, subprocess
links=json.loads(subprocess.check_output(['ip','-json','link']))
assert len(links)==1 and links[0]['ifname']=='lo', 'Refuse any external network interface'
assert not json.loads(subprocess.check_output(['ip','-json','route'])), 'Refuse a routed namespace'
PY
# Stock read-only Play image, KVM mandatory; no adb root, remount, test-key,
# hidden API exemption, Build-property replacement, or writable system flag.
emulator -avd cuims_fixture_only -port 5580 -no-window -no-audio -no-snapshot \
  -no-boot-anim -gpu swiftshader_indirect -accel on -wipe-data > "$out/emulator.log" 2>&1 &
emulator_pid=$!
cleanup_inside(){ adb -s emulator-5580 emu kill 2>/dev/null || true; kill "$emulator_pid" 2>/dev/null || true; }
trap cleanup_inside EXIT
adb start-server
until_time=$((SECONDS+180))
until [[ "$(adb -s emulator-5580 shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; do
  (( SECONDS < until_time )) || { echo 'BLOCKED: stock Google Play AVD did not finish booting.' >&2; exit 2; }
  kill -0 "$emulator_pid"; sleep 2
done
adb -s emulator-5580 shell input keyevent KEYCODE_WAKEUP
adb -s emulator-5580 shell wm dismiss-keyguard
node "$here/run-real-webview.mjs" "$CU_TEST_REPO" "$out" "$CU_TEST_APK"
