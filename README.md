<img src="assets/banner.png" alt="CU Student Portal banner" width="100%" />

<div align="center">
<img src="https://skillicons.dev/icons?i=kotlin,androidstudio,git,github&theme=dark" alt="Kotlin, Android Studio, Git and GitHub" />
<img src="https://img.shields.io/badge/Jetpack%20Compose-4285F4?style=for-the-badge&logo=jetpackcompose&logoColor=white" alt="Jetpack Compose" />
</div>

# CU Student Portal

An offline-first Android companion for Chandigarh University students — attendance
with safe-to-miss prediction, timetable, marks performance radar, results/CGPA,
and local modules for messages, date sheet, leaves, notices, fees, hostel & mess,
and a digital ID reference card. Everything in one app, always available offline.


## Screenshots

Select a screenshot to open it at full size. These are the Android app’s
Compose screens rendered with Robolectric using sample data.

<p align="center">
  <a href="docs/screenshots/login.png"><img src="docs/screenshots/login.png" alt="CUIMS login and optional auto-fill" width="240" /></a>
  <a href="docs/screenshots/home.png"><img src="docs/screenshots/home.png" alt="Home with attendance, course and CGPA" width="240" /></a>
  <a href="docs/screenshots/timetable.png"><img src="docs/screenshots/timetable.png" alt="Weekly timetable with rooms and teachers" width="240" /></a>
</p>

<p align="center">
  <a href="docs/screenshots/marks.png"><img src="docs/screenshots/marks.png" alt="Marks and performance radar" width="240" /></a>
  <a href="docs/screenshots/result.png"><img src="docs/screenshots/result.png" alt="Semester results and grade points" width="240" /></a>
  <a href="docs/screenshots/lock.png"><img src="docs/screenshots/lock.png" alt="App lock PIN keypad" width="240" /></a>
</p>

Run `scripts/refresh-screenshots.sh` from a configured Android checkout to
regenerate all six PNGs with Robolectric. Review the images and `git diff`
before committing. Ordinary tests write to `app/build/screenshots`.

## Features

- **Login-first, official portal** — "Login with CUIMS" opens the official
  CUIMS page (`uims.cuchd.in` / `students.cuchd.in`) inside the app. Use the key icon for optional local password saving and filling.
  Complete CAPTCHA and submit on the official page.
- **Auto Sync and review** — after login, Auto Sync opens available academic
  sections, reads visible records and reports which sections were saved. To
  review a specific page, open it in CUIMS and tap **Review this page before
  importing**. Paste-text import and local editing are also available.
- **Home** — greeting and profile, course/mentor card, CGPA hide toggle, and
  8 quick-action modules: Messages, Prediction, Date Sheet, Leaves, Notices,
  Fees, Hostel & Mess, ID Card — all working local modules, no dead buttons.
- **Subject cards** — animated attendance ring with target tick, "Safe to miss
  N classes" / must-attend pill, attended/total, last-5 class dots, filter & sort.
- **Prediction** — can-miss / must-attend calculation per subject and overall,
  with a forecast slider. Targets default to 75% for basic subjects and 90%
  for DCPD subjects, and are configurable in Settings.
- **TimeTable** — Mon–Sat day pills with per-day class counts, class cards with
  teacher name + E-code, group (GP-A/GP-All), Lecture/Tutorial/Practical/Lab
  type pill, time range and block/room. Full add/edit/delete.
- **Marks** — performance radar with average pill (tap a point for detail),
  subjects/exams summary chips, expandable per-subject exam lists.
- **Result** — semester selector, grades, SGPA/CGPA progression across semesters.
- **Offline-first database** — Room (SQLite) is the single source of truth.
  Screens render instantly from local data with no loading spinners; sync
  updates the UI reactively in the background. See [DATABASE.md](DATABASE.md).
- **Design** — muted academic palette (deep petrol teal + warm amber on ink),
  Inter typography, spring-based motion, haptics, edge-to-edge layout,
  dark ink theme and warm paper light theme.
- **Backup** — export/import encrypted academic JSON through the
  system file picker.

## Download & install

1. Download `CU-Student-Portal-v1.apk` from the
   [GitHub Release](https://github.com/AryanChauhanDev/cu-student-portal/releases).
2. Open the APK on your phone and allow **Install unknown apps** for your
   browser/file manager when Android asks.
3. Install and open the app. **Android 10 (API 29) or newer is required.**
4. The APK is debug-signed (a sideload build, not a Play Store build), so
   Play Protect may ask for confirmation — that is expected.

## How login & sync work

1. Open the app → Login screen → tap **Login with CUIMS**.
2. The app attempts to fill your saved UID on a recognized official login
   form. Tap Next if needed. To opt in on the password page, tap the key,
   enter your password and choose **Save & enable auto-fill**. On later visits
   the app tries the same UID and login form. If the form changes or is
   unsupported, enter the password manually. Complete CAPTCHA and submit yourself.
3. Auto Sync looks for the profile and academic sections after login.
   The final report distinguishes saved sections from missing links, empty
   responses, expired sessions and failed saves. You can stay in CUIMS and
   open a missing page for manual extraction, or return Home. **Copy sync
   status** copies section outcomes and the app version without profile or
   academic record contents.
4. From then on the app works fully offline from its local database.
   Re-sync whenever you want fresh numbers; if the portal session expires,
   just log in again in the app.

## Offline sync verification

- `./gradlew :app:testDebugUnitTest` tests parsing, Room persistence and Compose
  screens.
- `node scripts/check-login.mjs` tests the embedded login, navigation and
  extraction scripts using local fixtures.
- On macOS, `scripts/check-webkit.sh` runs the production sync coordinator
  through a real, offline WebKit document. Set `KOTLIN_COMPILER_CLASSPATH` and
  `KOTLIN_TEST_CLASSPATH` to existing local compiler and test library JARs.
  The optional argument writes generic response fixtures to the specified file.
  The test starts on a mentor-only dashboard and exercises collapsed menus,
  delayed content, same-origin frames, and all 12 section types. The Room test
  replays its captured responses. No live CUIMS data or credentials are used.

## Privacy & security

- Password saving is optional. The key icon saves a password for your UID
  using AES-GCM with an Android Keystore key. Previously saved passwords
  require a new opt-in for automatic filling. Use **Fill saved** on the
  official password page, or **Forget saved password** to remove it.
  Logout keeps local data. CAPTCHA and final submission stay manual.
- Room and DataStore live in app-private storage. Android backup and device
  transfer are disabled in the manifest and extraction rules. Manual exports
  use a separate backup passphrase and AES-GCM. Keep the passphrase safe.
  Old plain JSON files can still be imported. Backups exclude login credentials.
- Auto Sync imports detected sections automatically. Manual extraction offers
  review. Missing sections may retain older local data.

- **App PIN lock (v1.3):** optional 4-6 digit PIN protects local data if the
  phone is stolen. The PIN is stored only as a salted PBKDF2 hash, never plain.
  Optional biometric unlock, re-lock after a background timeout, and
  **5 wrong PIN attempts wipe all local data** (database, profile/UID, CUIMS
  session, files). The failed-attempt counter survives app restarts.
- **Root check (v1.3):** on a rooted device the app refuses to show data
  (best-effort detection; data is not deleted, unroot and reopen).
- Screenshots are blocked on the lock and login screens; a Settings toggle
  can block them across the whole app.

## Tech stack

- **Kotlin** + **Jetpack Compose** (Material 3), single-activity architecture
- **Room** (SQLite) offline-first database with Flow-based reactive UI
- **DataStore** for profile/settings, ViewModel + StateFlow
- `minSdk 29` (Android 10), `targetSdk 35`, `compileSdk 36`
- Unit tests for prediction math and portal parsing; Compose screenshot renders

## Database

Room is the single source of truth: normalized schema with foreign keys,
indices on hot queries, unique keys for de-duplication, WAL mode, and SQL
aggregates for attendance percentages, safe-to-miss inputs, radar averages
and CGPA. Sync merges incrementally — portal totals win, manual records are
never wiped, and every import records its provenance. Full schema and design
notes: [DATABASE.md](DATABASE.md).

## Build from source

Requirements: JDK 17 or 21 and the Android SDK (platform 36).

```bash
./gradlew assembleDebug        # build the debug APK
./gradlew testDebugUnitTest    # run unit tests
```

For the optional Rust attendance engine, use stable Rust with
`rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android`
and NDK r27c under `ANDROID_HOME` on macOS or Linux. Run
`./gradlew -PrustForecast=true assembleDebug`. Android-only builds use Kotlin.

The APK is produced at `app/build/outputs/apk/debug/app-debug.apk`.
GitHub Actions workflows for CI build/test and tag-based releases are in
`.github/workflows/`.

## Roadmap & honest limits

- Sync extraction depends on the CUIMS page layout. If the portal changes its
  pages, extraction may need an update; paste-text import
  keep working regardless.
- There is no background auto-sync — syncing is a deliberate tap, so the app
  never touches the portal without you.
- The release APK is debug-signed and larger than a Play Store build would be.
  A signed release build and store publishing are future work.
- Planned: security pack (domain lock, biometric app lock, encrypted
  database), richer result analytics, and reminder notifications.

