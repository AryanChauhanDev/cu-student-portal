# CU Student Portal — Rust Android implementation

![Primary language: Rust](https://img.shields.io/badge/Primary-Rust-B7410E?logo=rust) ![Android 10+](https://img.shields.io/badge/Android-10%2B-3DDC84?logo=android) ![Status: test preview](https://img.shields.io/badge/Status-test%20preview-orange)

The standalone source at [0c1ed9b](https://github.com/AryanChauhanDev/cu-student-portal/commit/0c1ed9b94c35a8118a80707262e209b1b7739604) contains 25,837 Rust lines (80 files), 7,742 Java lines and 695 JavaScript lines, including tests and comments. [See the project overview](../README.md) for the two-round verification snapshot.

[Reference source: `bd6bf45`](https://github.com/AryanChauhanDev/cu-student-portal/tree/bd6bf45332a21a916d0a719953285b437ac0ba9e). This is a separate application, not a Rust wrapper around the Kotlin product. The original source remains alongside it as the behavioral reference. The preview package, `com.aryan.custudentportal.rustpreview.identityrepair`, does not replace the original or the earlier Rust preview, and never reads their sandboxes.

## Following a record from portal to phone storage

1. On first startup the app checks for a local registration without showing a student's details. A returning user sees an unlock screen. The app never infers a valid CUIMS session from an existing local account.
2. CUIMS runs in a separate, visible WebView on the two permitted university HTTPS hosts. The user signs in and handles any CAPTCHA on the university page. The app does not read the password, export cookies or submit login forms.
3. The user can review a visible named section or start one bounded verified sync automatically through Login with CUIMS or Sync now. The academic record parser uses bounded, visible, explicitly labeled fields. Navigation, extracted rows and successful writes are counted separately. A manual save rechecks the current observation; a collected save requires a fresh matching identity. Missing sections remain unavailable. No live school account was used to substantiate these paths.
4. Rust records a transaction against one registered account in an Android-private SQLite workspace. Closing the app or signing in to CUIMS as someone else does not authorize mixing accounts. Attendance, timetable, marks, results, profile and six module screens read locally held evidence only after the Android credential/app-PIN gate. Read-only attendance forecasts never change official attendance.
5. Manual academic editing, paste, local photos and academic restore are retired. Read-only encrypted preservation export uses Android file selection with fresh confirmation for the same account, not broad external-storage access. Browser cleanup is separately capability-gated; read [reset scope](android/RESET_SCOPE.md) before testing it.

## Directory and verification

- `src/`: Rust review, sync and account orchestration, assessment rules, native Android callbacks and private session policy. `crates/cu-store` implements SQLite and backup; `crates/cu-ui-model` and `android/*.rs` implement academic navigation and screen markup.
- `android/src/main/java`: Android lifecycle, WebViews, credential prompts, secure native widgets and system document export integration. `android/src/main/assets` contains tightly scoped visible-page scripts and the bundled licensed typeface. No Kotlin legacy application is linked.
- `qa/` and `tests/`: synthetic source, desktop browser, JNI, SQLite and acceptance checks. See [verification guide](qa/README.md), [the Android build procedure](android/README.md), [screens audit](docs/BD6_SCREEN_AUDIT.md), and [functional evidence and limitations](docs/parity-status.md), and the [redacted physical-device acceptance checklist](qa/ANDROID_DEVICE_ACCEPTANCE.md).

For a host run, use `cargo test --workspace --locked --features host-jni-qa`. From repository root run `python3 rust-app/qa/parity.py verify-baseline` to verify the 80 pinned paths, 81 named source tests, six reference images and 32 feature obligations. The Kotlin test expansion is **not** the Rust test count. Desktop Chromium/JNI and a locally signed APK are not a physical Android test, real CUIMS session or production release.
