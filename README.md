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

- In-app official CUIMS sign-in and visible-section review, with manual CAPTCHA
  and submission. The Rust app does not store or replay university passwords.
- Account-bound imports for 12 academic sections, explicit confirmation before
  saving, and accurate receipts for available, missing or rejected records.
- Offline profile, attendance, timetable, marks, semester results and grade
  information, with six modules and attendance forecasting.
- CUIMS-only academic records: manual add/edit/paste and academic restore are
  retired. Verified CUIMS data is distinct from prior local rows; unavailable
  fields stay unavailable. Guarded data clearing, encrypted preservation export
  and PIN/biometric controls remain. See the [CUIMS-only policy](rust-app/docs/CUIMS_ONLY.md).

## Previously verified premium UI preview

The earlier premium preview retains the familiar CU layout with compact
academic overview, real attendance rings and target markers, a time-first
timetable, a complete course-name chart key, direct semester selection, and
purpose-specific campus tools. Navigation and original interface icons stay
consistent, with stationary tap targets and reduced-motion support. Optional, original code-designed click
sounds can be enabled in Settings; the system mute and accessibility settings
remain in control. The published v1.8 APK is unchanged.

The following historical gallery was generated from the previous premium development renderer using
**synthetic sample data** in desktop Chromium at handset widths (390 or 411 px).
These are not physical Android screenshots or a live CUIMS session.

<p align="center">
  <a href="rust-app/docs/ui-premium/login.png"><img src="rust-app/docs/ui-premium/login.png" alt="Login — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/home.png"><img src="rust-app/docs/ui-premium/home.png" alt="Home — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/timetable.png"><img src="rust-app/docs/ui-premium/timetable.png" alt="Timetable — synthetic redesigned preview" width="195" /></a>
</p>
<p align="center">
  <a href="rust-app/docs/ui-premium/marks.png"><img src="rust-app/docs/ui-premium/marks.png" alt="Marks — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/results.png"><img src="rust-app/docs/ui-premium/results.png" alt="Results — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/prediction.png"><img src="rust-app/docs/ui-premium/prediction.png" alt="Prediction — synthetic redesigned preview" width="195" /></a>
</p>
<p align="center">
  <a href="rust-app/docs/ui-premium/subject-1.png"><img src="rust-app/docs/ui-premium/subject-1.png" alt="Subject details — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/forecast.png"><img src="rust-app/docs/ui-premium/forecast.png" alt="Forecast — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/scenario.png"><img src="rust-app/docs/ui-premium/scenario.png" alt="Attendance what-if — synthetic redesigned preview" width="195" /></a>
</p>
<p align="center">
  <a href="rust-app/docs/ui-premium/messages.png"><img src="rust-app/docs/ui-premium/messages.png" alt="Messages — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/datesheet.png"><img src="rust-app/docs/ui-premium/datesheet.png" alt="Date Sheet — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/leaves.png"><img src="rust-app/docs/ui-premium/leaves.png" alt="Leaves — synthetic redesigned preview" width="195" /></a>
</p>
<p align="center">
  <a href="rust-app/docs/ui-premium/notices.png"><img src="rust-app/docs/ui-premium/notices.png" alt="Notices — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/fees.png"><img src="rust-app/docs/ui-premium/fees.png" alt="Fees — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/hostel.png"><img src="rust-app/docs/ui-premium/hostel.png" alt="Hostel &amp; Mess — synthetic redesigned preview" width="195" /></a>
</p>
<p align="center">
  <a href="rust-app/docs/ui-premium/idcard.png"><img src="rust-app/docs/ui-premium/idcard.png" alt="ID Card — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/more.png"><img src="rust-app/docs/ui-premium/more.png" alt="More — synthetic redesigned preview" width="195" /></a>
  <a href="rust-app/docs/ui-premium/settings.png"><img src="rust-app/docs/ui-premium/settings.png" alt="Settings — synthetic redesigned preview" width="195" /></a>
</p>

The new CUIMS-only rendering will be separately verified. The [first redesigned preview screenshots](rust-app/docs/ui-preview) remain archived for comparison.

## Published v1.8 app screenshots

These are actual renders of the new Rust preview using synthetic sample records
in a desktop browser at a mobile-sized viewport. They illustrate the UI used
by v1.8; they are not physical Android screenshots or live CUIMS records.
Select any screenshot to open it at full size.

<p align="center">
  <a href="rust-app/docs/screenshots/login.png"><img src="rust-app/docs/screenshots/login.png" alt="Rust preview CUIMS login" width="195" /></a>
  <a href="rust-app/docs/screenshots/home.png"><img src="rust-app/docs/screenshots/home.png" alt="Rust preview Home and attendance" width="195" /></a>
  <a href="rust-app/docs/screenshots/timetable.png"><img src="rust-app/docs/screenshots/timetable.png" alt="Rust preview Timetable" width="195" /></a>
</p>
<p align="center">
  <a href="rust-app/docs/screenshots/marks.png"><img src="rust-app/docs/screenshots/marks.png" alt="Rust preview Marks radar" width="195" /></a>
  <a href="rust-app/docs/screenshots/result.png"><img src="rust-app/docs/screenshots/result.png" alt="Rust preview semester results" width="195" /></a>
</p>

## Languages and architecture

| Language | Role | Tracked lines |
| --- | --- | ---: |
| Rust | Domain logic, SQLite persistence, sync orchestration, UI rendering and tests | 26,735 |
| Java | Android lifecycle, secure native controls, system APIs and JNI tests | 8,386 |
| JavaScript | Bounded visible-page extraction | 695 |
| CSS | Responsive, accessible, hand-authored interface and motion | 2,318 |

These physical source line counts are for the premium development preview's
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

The Rust preview targets Android 10+ and uses a separate package
(`com.aryan.custudentportal.rustpreview`), so it does not replace the original
app. [Releases](https://github.com/AryanChauhanDev/cu-student-portal/releases)
include historical Kotlin builds; read each release's source, signing and
test status before installing. Do not uninstall an existing app to work around
a signing-certificate mismatch.

## Historical reference

The original Kotlin/Compose source and its screenshots remain available at
[`bd6bf45`](https://github.com/AryanChauhanDev/cu-student-portal/tree/bd6bf45332a21a916d0a719953285b437ac0ba9e).
The historical [README](https://github.com/AryanChauhanDev/cu-student-portal/blob/bd6bf45332a21a916d0a719953285b437ac0ba9e/README.md)
describes that app, not the Rust preview.
