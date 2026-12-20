<p align="center">
  <img src="assets/banner.png" alt="CU Student Portal — offline-first Android companion for Chandigarh University students" width="100%" />
</p>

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

| | | |
| :---: | :---: | :---: |
| <a href="docs/screenshots/login.png"><img src="docs/screenshots/login.png" alt="Official CUIMS Login" width="240" /></a> | <a href="docs/screenshots/home.png"><img src="docs/screenshots/home.png" alt="Home Dashboard" width="240" /></a> | <a href="docs/screenshots/timetable.png"><img src="docs/screenshots/timetable.png" alt="Timetable" width="240" /></a> |
| <sub><b>Official CUIMS Login</b></sub> | <sub><b>Home Dashboard</b></sub> | <sub><b>Timetable</b></sub> |
| <a href="docs/screenshots/marks.png"><img src="docs/screenshots/marks.png" alt="Marks & Radar" width="240" /></a> | <a href="docs/screenshots/result.png"><img src="docs/screenshots/result.png" alt="Results & CGPA" width="240" /></a> | <a href="docs/screenshots/lock.png"><img src="docs/screenshots/lock.png" alt="App Lock" width="240" /></a> |
| <sub><b>Marks & Radar</b></sub> | <sub><b>Results & CGPA</b></sub> | <sub><b>App Lock</b></sub> |


*Screenshots use generic sample data.*

<p align="center">
  <img src="assets/architecture.png" alt="CU Student Portal data flow: official CUIMS login, read-only sync, Room offline database, Compose UI and app lock" width="100%" />
</p>

## Features

- **Login-first, official portal** — "Login with CUIMS" opens the official
  CUIMS page (`uims.cuchd.in` / `students.cuchd.in`) inside the app. You enter
  your UID, password and captcha **on the official page**; the app never reads,
  stores or transmits your password.
- **Sync with review** — after login, open your Attendance / Timetable / Marks
  page in the portal and tap "Sync my data from this page". The app reads the
  visible tables (read-only), shows a review screen, and imports only after you
  confirm. Paste-text import is a built-in fallback; subjects, timetable and attendance can also be edited in-app after login.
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
- **Backup** — export/import your full data as versioned JSON through the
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
2. The **official CUIMS portal** opens inside the app. If you saved your UID
   on the login screen, it is filled in and the NEXT step is taken for you, so
   you land directly on the password + captcha step. Enter those there,
   exactly as you would in a browser. (v1.4)
3. **Auto Sync (v1.5, login detection fixed v1.6):** as soon as login succeeds, the app automatically
   syncs Profile → Attendance → Timetable → Marks → Syllabus → Result →
   Date Sheet → Notices → Messages → Fees → Leaves → Hostel & Mess behind a
   progress screen, imports everything, and takes you straight Home — no
   page-by-page tapping, no review dialog. Sections whose portal link is not
   found are skipped with a note. Dashboard survey/document rows are strictly
   filtered and never imported as subjects. Re-run anytime with the
   **Auto Sync** button on Home.
4. From then on the app works fully offline from its local database.
   Re-sync whenever you want fresh numbers; if the portal session expires,
   just log in again in the app.

## Privacy & security

- **Your password is never handled by this app.** It is typed into the
  official CUIMS page and goes directly to the university. The app does not
  read, store, autofill or transmit password fields, does not solve captcha,
  and does not automate login.
- **No server, no account, no analytics, no ads.** All academic data lives in
  a local database on your phone. Nothing is uploaded anywhere.
- Sync is read-only and user-initiated: it reads the tables visible on the
  portal page you opened, and nothing is imported without your review.
- The only network destination the app opens is the official portal domain
  (`cuchd.in`). Backups leave the phone only when you export them yourself.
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

