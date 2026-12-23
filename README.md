<p align="center"><img src="assets/banner.png" alt="CU Student Portal banner" width="100%" /></p>

<div align="center">
  <img src="https://skillicons.dev/icons?i=rust,java,js,androidstudio,sqlite,git,github&theme=dark" alt="Rust, Java, JavaScript, Android, SQLite, Git and GitHub" />
  <br>
  <img src="https://img.shields.io/badge/Rust-primary%20implementation-B7410E?style=for-the-badge&logo=rust" alt="Rust primary implementation" />
  <img src="https://img.shields.io/badge/Android-10%2B-3DDC84?style=for-the-badge&logo=android" alt="Android 10 and newer" />
  <img src="https://img.shields.io/badge/Status-test%20preview-orange?style=for-the-badge" alt="Test preview" />
</div>

# CU Student Portal — Rust rewrite

An offline-first Android companion for Chandigarh University students. This
branch contains an independent, Rust-first implementation alongside the
preserved historical Kotlin application. It is not an official university app.

**Start here:** [Rust implementation](rust-app/README.md) ·
[Build instructions](rust-app/android/README.md) ·
[Verification guide](rust-app/qa/README.md) ·
[Device acceptance checklist](rust-app/qa/ANDROID_DEVICE_ACCEPTANCE.md)

## What is implemented

- In-app official CUIMS sign-in with manual CAPTCHA and submission, followed
  by automatic account verification and native sync progress. The Rust app does not store or replay university passwords.
- Account-bound imports for 12 academic sections. A user-initiated CUIMS login or
  sync action starts collection after official identity verification. A missing
  dashboard UID may trigger one observed, safe Profile GET; if supported
  academic pages omit UID, a strictly tracked Profile-anchored route chain
  holds provisional rows until a fresh same-account Profile return. Only
  verified records can save, then the app returns through device verification.
  Available, missing or rejected records have distinct receipts. The Profile
  compatibility candidate supports documented Bootstrap fields and route aliases,
  observed timetable matrices, course-owned Marks panels, and per-semester Results.
  Unsupported or collapsed records remain unavailable/partial, not guessed.
  The public structural fixtures are synthetic, not an authenticated CUIMS test.
- Offline profile, attendance, timetable, marks, semester results and grade
  information, with six modules and attendance forecasting.
- CUIMS-only academic records: manual add/edit/paste and academic restore are
  retired. Verified CUIMS data is distinct from prior local rows; unavailable
  fields stay unavailable. Guarded data clearing, encrypted preservation export
  and PIN/biometric controls remain. See the [CUIMS-only policy](rust-app/docs/CUIMS_ONLY.md).

## Application preview

One official CUIMS login entry, then read-only verified academic screens. These
five selected **synthetic desktop QA renders** illustrate the interface; they
are not physical Android screenshots, real student records, or live CUIMS proof.

<p align="center">
  <a href="rust-app/docs/cuims-only/login.png"><img src="rust-app/docs/cuims-only/login.png" alt="Login with CUIMS" width="160" /></a>
  <a href="rust-app/docs/cuims-only/home.png"><img src="rust-app/docs/cuims-only/home.png" alt="Home and attendance" width="160" /></a>
  <a href="rust-app/docs/cuims-only/timetable.png"><img src="rust-app/docs/cuims-only/timetable.png" alt="Timetable" width="160" /></a>
  <a href="rust-app/docs/cuims-only/marks.png"><img src="rust-app/docs/cuims-only/marks.png" alt="Marks" width="160" /></a>
  <a href="rust-app/docs/cuims-only/result.png"><img src="rust-app/docs/cuims-only/result.png" alt="Results" width="160" /></a>
</p>

## Languages and architecture

| Language | Role | Tracked lines |
| --- | --- | ---: |
| Rust | Domain logic, SQLite persistence, sync orchestration, UI rendering and tests | 26,939 |
| Java | Android lifecycle, secure native controls, system APIs and JNI tests | 10,002 |
| JavaScript | Bounded visible-page extraction | 1,294 |
| CSS | Responsive, accessible, hand-authored interface and motion | 2,190 |

These physical source line counts are for the CUIMS Profile-compatibility development preview's
tracked `rust-app/` subtree, including tests and comments. They are not GitHub
Linguist percentages. The original Kotlin app remains in its own subtree and
is not linked into this Rust preview.

## Verification snapshot

The earlier [verified rewrite snapshot](https://github.com/AryanChauhanDev/cu-student-portal/commit/0c1ed9b94c35a8118a80707262e209b1b7739604) passed two complete local/offline rounds. These historical counts are not a claim of premium-preview acceptance:

| Scope | Each round |
| --- | ---: |
| Rust workspace | 246/246 |
| Chromium synthetic UI checks | 121/121 |
| Synthetic CUIMS sections saved and reopened | 12/12 |
| Private-service JNI assertions | 339/339 |
| Simulated Android scenarios | 8/8 |
| QA parity tests | 10/10 |

Four-architecture debug packaging, JNI exports, APK signature and alignment
were also checked. These results are separate, partly overlapping scopes.
They do **not** establish physical-device behavior, live CUIMS, or 1,000
consecutive release rounds.

## Android installation

The 1.9.2 Profile-compatibility test preview targets Android 10+ and uses a separate package
(`com.aryan.custudentportal.rustpreview.profilerepair`), so it does not replace the original
Kotlin app, initial Rust preview, 1.9 sync-repair preview, or 1.9.1 identity-repair preview. The preview attempts automatic, identity-checked sync after the official sign-in. The user-reported v1.9.1 live Profile failure is not a passed live-device test; this candidate is not production-accepted. [Releases](https://github.com/AryanChauhanDev/cu-student-portal/releases)
include historical Kotlin builds; read each release's source, signing and
test status before installing. Do not uninstall an existing app to work around
a signing-certificate mismatch.

## Historical reference

The original Kotlin/Compose source and its screenshots remain available at
[`bd6bf45`](https://github.com/AryanChauhanDev/cu-student-portal/tree/bd6bf45332a21a916d0a719953285b437ac0ba9e).
The historical [README](https://github.com/AryanChauhanDev/cu-student-portal/blob/bd6bf45332a21a916d0a719953285b437ac0ba9e/README.md)
describes that app, not the Rust preview.
