# Private real-WebView lab draft

**Status: not published, not dispatched, and not yet run on Android.** This is a
local-only QA proposal, not a CI pass or a live-CUIMS claim. It adds no production
code and does not alter the tested APK. Do not copy either `workflow*.example.yml` into
`.github/workflows`, push it, or dispatch it without root approval.

## Why this lane is different

The released v1.9.1 source (`0bccdfadc607815e35a9fcd4f6eec1b0e77a7947`, tree
`a239b9ba39ef8e50cd52de57c8179143c27ae393`) had Robolectric tests which supplied
WebView callbacks. That proves Java/JNI orchestration against those inputs, not
that the real WebView loads and classifies the Profile DOM. This lab instead:

1. Builds the exact clean candidate through its existing
   `android/build-webkit-preview.sh`, with the genuine pinned AndroidX WebKit.
2. Reads its application ID dynamically. Uses the exact signed APK unchanged.
3. Builds a **separate**, same-signer Instrumentation APK. It only enables the
   supported WebView DevTools flag and launches the real launcher Activity.
   It does not replace WebViewClient, call native sync methods, inject callbacks,
   override Build/root properties, weaken DeviceAdmission, or change app fields.
4. Boots a fresh, stock Google Play Android 34 x86_64 image with KVM. Requires
   observed `user` and `release-keys`, and the real app's normal admission gate.
5. Runs emulator, ADB, and CDP in a host network namespace with only loopback.
   No routes/veth/proxy/certificate exception are installed. Thus no request can
   reach CUIMS, Google, or another external system during the fixture test.
6. Serves project-owned synthetic documents via DevTools `Fetch.fulfillRequest`.
   Browser-level `Target.setAutoAttach` pauses each new WebView target while
   the harness installs Fetch interception, before the initial official GET.
   It then resumes normal execution. There is no forced page navigation or
   retry to conceal an initial network error. Missing auto-attach support is a
   blocker, not a fallback to callback injection. After sign-in, it makes
   **no Profile or Sync-now taps** and fabricates no application callbacks.
7. Verifies all 12 fixture sections were visited, no SQLite existed before the
   fresh final Profile proof, the portal WebView was destroyed, the real app
   showed **Unlock saved academics**, and one synthetic SQLite store reopens
   with the expected rows and official-source provenance. It does not bypass the
   normal private-data unlock gate or claim the Home screen was unlocked.

## Scenarios (two rounds, if the runner actually executes)

- Bootstrap: dashboard lacks UID; Profile uses nested Bootstrap DIV columns.
- Delayed Profile: identity columns appear 1.5 seconds after document load.
- Same-document login: visible sign-in control disappears without URL change.
- Wrong final UID: final Profile changes account; no save or further navigation.
- Missing Profile UID: visible synthetic profile lacks a valid UID; no save.

All names/UIDs/grades are test fixtures (`TEST001`, `OTHER002`, Fixture Student),
not user data. The Profile DOM is based on publicly authored implementation
references, not an authenticated CUIMS capture:

- [CUIMS-Plus Profile selectors](https://github.com/abhiii1801/CUIMS-Plus/blob/ba7c36c7b97e481e25f7f84890b69190358da237/cuims_scrapper.py)
- [campusvault Profile parser](https://github.com/harshsharma-x/campusvault-server/blob/bdaba13118b81c3df6957295d04424377b1eccef/src/parsers.js)

The academic fixtures are the repository's conventional synthetic table shapes.
They do **not** establish compatibility with today's private CUIMS timetable,
marks, result, or any actual student's current records. Live authentication,
CAPTCHA, university session behavior, network, and physical-phone behavior remain
outside this test. The fixture does not submit credentials or perform a real login.

## Approval and infrastructure

The cloud workspace currently has **no `/dev/kvm`**. Its previous TCG/AOSP attempt
is not usable proof: boot stalled and an AOSP userdebug/test-key image correctly
fails the application's admission policy. Do not circumvent that policy.

Official sources support a better *prospective* runner:

- [GitHub-hosted runner reference](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
  documents Android hardware acceleration on Linux hosted runners.
- [Android AVD documentation](https://developer.android.com/studio/run/managing-avds)
  states Google Play images use release keys and do not provide root. This does
  not substitute for checking the actual booted image properties.
- [Chrome WebView debugging](https://developer.chrome.com/docs/devtools/remote-debugging/webviews)
  documents the debug API used by the separate test runner.
- [Android command-line instrumentation](https://developer.android.com/studio/test/command-line)
  documents running the separate test APK against the target package.
- [GitHub manual workflow documentation](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow)
  requires the dispatch workflow on the default branch. Publishing it is a
  separate action needing approval; this draft does not do that.

`workflow.isolated-push.example.yml` is an alternative that runs only on a
push to `qa/cuims-profile-webview` in `AryanChauhanDev/cu-student-portal`. It builds
exactly `github.sha` in a clean checkout and does not require a default-branch
workflow. A push to that branch is itself a CI invocation and remains subject to
root review/approval. No workflow has been copied into `.github/workflows` here.

Both examples use `ubuntu-24.04`, read-only repository permission, no secrets,
no release uploads, no APK publication, no artifact upload action, and an exact
40-hex reviewed candidate SHA. `actions/checkout` is pinned to a full commit.
Dependencies are official Google SDK/Google Maven/Gradle endpoints. Existing SDK
licenses must already have been accepted by the authorized owner. The draft
**does not auto-accept terms**. Runner capability, SDK license, image download,
boot, WebView browser-level DevTools auto-attach support, or real UI failure must fail the job, not skip to
Robolectric or stand-alone Chromium and call that a WebView pass.

## Local checks that do not run Android

```bash
node rust-app/android/qa/webview/fixture-selftest.mjs "$PWD"
node --check rust-app/android/qa/webview/run-real-webview.mjs
bash -n rust-app/android/qa/webview/{build-instrumentation,run-isolated}.sh
python3 rust-app/android/qa/webview/check-fixtures-chromium.py \
  --repo "$PWD" --asset rust-app/android/src/main/assets/cuims_visible_section.js \
  --chromium /absolute/path/to/chrome-headless-shell
```

The browser checker intercepts every request. Its receipt says **standalone
Chromium, NOT Android WebView**. `--baseline` reproduces rejection with the
released asset; it is not a fixed-build acceptance run.

SDK-only compilation of the runner (no Android execution):

```bash
javac -source 8 -target 8 \
  -bootclasspath "$ANDROID_SDK_ROOT/build-tools/36.0.0/core-lambda-stubs.jar:$ANDROID_SDK_ROOT/platforms/android-36/android.jar" \
  -d /absolute/private/lab-classes \
  rust-app/android/qa/webview/FixtureInstrumentation.java
```

## Packaging/run interface after approval

Use absolute paths and a fresh lab output directory. The signer must be the
actual preview key belonging to `CU_TEST_APK`; in CI the existing build script
creates a fresh lab-only debug key in the temporary output directory; the build fails if certificates
differ. Do not resign the app to make the check pass.

```bash
export CU_TEST_APK=/absolute/private/build/cu-portal-rust-webkit-preview.apk
export CU_TEST_KEYSTORE=/absolute/private/build/sdk-only/preview-debug.keystore
export CU_TEST_REPO=/absolute/clean/candidate
export CU_WEBVIEW_LAB_OUT=/absolute/private/new-lab-output
bash rust-app/android/qa/webview/build-instrumentation.sh
# Only inside the explicitly approved disposable GitHub Actions VM:
bash rust-app/android/qa/webview/run-isolated.sh
```

`run-isolated.sh` intentionally refuses a personal phone, existing AVD, non-KVM
host, or ordinary local computer. It creates a fresh AVD in the lab output,
clears only the synthetic app on that emulator between scenarios, and restores
its temporary host KVM ACL on exit. There is no `adb root`, `remount`, hidden API
exemption, SELinux change, writable system image, or property substitution.

A successful execution would create `webview-receipt.json`, per-scenario
receipts, and synthetic SQLite outputs. Keep these private unless explicitly
approved for publication. The debug key is never attached or printed. Even a
future fully passing receipt remains **genuine emulator WebView + synthetic
fixtures**, not a real-phone or live-CUIMS certification.

## Current verified preparation results

On 2026-12-23, using released tree `a239…` and the profile lane's working asset:
- Java runner compiled with official SDK36/JDK17.
- Node and Bash syntax checks passed.
- 101 fixture contract assertions passed without network.
- Released asset `a3687af9626372a332771fc73c49cb5316081a4ddc5bdba8ebf5f6a0ba3a8ee1`:
  12 stand-alone Chromium baseline checks reproduced rejection.
- Profile-lane asset `5a3a3c94af5fe9bfd01917cdd7c435b066e0811351db2d1d3de7eb10aa7f9845`:
  64 stand-alone Chromium fixture/parser checks passed, no external requests.
- Genuine Android execution: **not run**. CI: **not published/dispatched**.

These are preparation results for specific asset bytes, not the final integrated
candidate's acceptance results. Rerun against the final frozen candidate.

A subsequent preparation check successfully packaged the separate 8.5 KiB
runner against the SDK-only **baseline** preview APK (SHA-256
`8590b6e6db652070a586b31a5c3cad0d884cb9ad39e9a85dfa20fc2274726ea0`).
Manifest target package and preview/runner certificate digests matched. This
checks packaging only; that APK was not installed and is not the final candidate.
The pre-navigation lab race was removed by requiring browser-level auto-attach.
