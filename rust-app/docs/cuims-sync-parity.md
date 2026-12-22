# CUIMS compatibility map: baseline `bd6bf45332a21a916d0a719953285b437ac0ba9e`

This map covers the CUIMS integration subset. The Rust source is new; the
pinned Kotlin/WebKit fixtures are a behavioral reference only. “Core” means
tested using synthetic Rust inputs and a receipt-recording fake store. It does
not mean a live CUIMS integration, a real Android APK, or feature parity.

| Baseline behavior and reference | Rust status and acceptance work |
| --- | --- |
| Official HTTPS CUIMS login embedded in `WebSync.kt`; `LoginDetect.kt` uses positive authenticated-page evidence and account mismatch checks. | Core accepts only trusted-origin/verified-role context from the Android adapter. Real embedded login, host-side TLS enforcement, safe session reuse/expiry/backgrounding and identity mapping not yet implemented or exercised here. Require verified identity before importing anything; unknown does not mean signed in. |
| Manual CAPTCHA and final form submit. Baseline also has optional UID/password autofill (`UidAutofill.kt`, `PasswordFill.kt`, `PortalSecret.kt`). | Manual login only; no new credential persistence or capture. Optional baseline autofill has no parity claim. The Rust interface has no password, UID input, cookies, or CAPTCHA operations. |
| Auto Sync order/navigation (`Logic.kt` AutoSync and `PortalMenu.kt`) visits Profile, Attendance, Timetable, Marks, Syllabus, Result, Date Sheet, Notices, Messages, Fees, Leaves and Hostel & Mess. | Core covers all 12 in order and typed rows. Adapter-facing pending: locate only disclosed official navigation, expand menus, wait for full-load/SPA/server-delayed reads, read same-origin frames, settle changing tables, and confirm requested page/semester rather than reading stale DOM. |
| Decode visible tables and module fields (`PortalTables.kt`, `PortalModuleTables.kt`, `Logic.kt`); handle no-code courses, recognized columns, delayed markup, duplicates and partial/capture-limited reads. | Core validates section type and parsed values, rejects attendance guesses from official storage, deduplicates identical records, rejects conflicting key collisions, keeps missing credits/points missing and never manufactures student data. Rust explicit-column parser handles Marks, Results, Timetable, and all seven modules; tested synthetic examples include genuine zero marks, withheld grade points, incomplete fees, and exam room/seat. A visible-cell span expander carries merged timetable weekdays into each covered period without guessing invalid layouts. Browser attachment, actual selected-semester binding, alternate table shapes and full parity replay are pending. |
| Student name/course/section must not be taken from mentor rows. `PortalSync.kt` merges partial profile fields. | Explicit-label parser keeps student and mentor separate, refuses contradictory labels and identifies a mentor-only profile as partial. Wide profile grids promote a generic Name only beside a visible matching Student UID in the same group. A conflicting explicit student identity stops the entire import; no UID is returned or copied. Cross-page profile assembly and update-field semantics in the real store still need acceptance tests. |
| Review current recognized page, paste-text import, and offline/manual edits in `WebSync.kt` / `AppViewModel.kt`. | Core provides data review with no write before explicit confirmation, rejects a changed document/account, and isolates review to one section. Browser/UI wiring is not verified. Pasted/manual records must remain separately labeled; this official store path is not their entry point. |
| Real Room/DataStore writes and confirmed outcomes (`SyncReceipt.kt`, `Repo.kt`, `RoomSyncTest.kt`). | Core reports saved counts only for matching persisted semantic keys. Count (attempted SQL rows) must not be treated as a receipt. Fake-store tests cover all sections, incomplete and unexpected receipts, and rollback in the failure contract. The isolated durable store is separately implemented; end-to-end receipt/count verification through every portal section and the visible Android screen is not covered by these module tests. |
| Copyable summary, per-section progress and retry/review after no data, expiry, or unavailable links in `WebSync.kt`. | Core produces a summary without IDs, page URLs, row keys or contents; attach installed app version in UI. Rust distinguishes missing links, no rows, unsupported page, timeout, partial save, and unconfirmed save. On account change/cancel/session expiry, pending rows are discarded without saving; this is intentionally stricter than committing earlier captured pages after expiry. |
| `LoginDetectTest.kt`, `PortalImportTest.kt`, `PortalSyncTest.kt`, `RoomSyncTest.kt`, `SyncParserTest.kt`, `SyncRegressionTest.kt`; `scripts/check-login.mjs`, `check-extractor.mjs`, `check-webkit.sh`. | Do not carry counts over. Replay synthetic structured fixtures end-to-end through the Rust app with actual writes and reopened offline data. Re-run WebView lifecycle (Cold start, login, session expiry, relogin to another account, background, lock, logout, rotate/back), then use a separately authorized real phone check. No live credentials/records in tests or logs. |

## Adapter invariants

- Only native, currently committed WebView origins from the two official
  HTTPS hosts may be supplied to `Context::new`; blank/unknown and cross-site
  frames are rejected, even between the two official hosts. Never infer trust
  from DOM text or a URL substring. The adapter owns navigation and prevents
  untrusted top-level or frame hosts from capturing data.
- A scope must represent positive account verification on the official page,
  via a stable opaque app-local record. The optional profile-table identity
  comparison is local and limited to already-visible student labels; it does
  not read sign-in form fields or grant authentication. Typed context is not itself
  authentication. Bind the real repository to that same scope inside its
  write transaction; changing scope never silently merges records.
- The native adapter regenerates the document ID when the visible navigation
  or semester changes. Old callbacks cannot complete a new request. Cancel
  on lock/logout or view destruction. For manual import the document must
  still match the explicit review. Do not run DOM reads on login forms.
- The adapter must bound snapshot size and field lengths before sending
  typed records, provide plain display text rather than serialized HTML, and
  classify delayed/limited data as loading or partial. The Rust core bounds
  row count and key length as a second line of defense, and caps transient
  retries per section. The UI adapter supplies timing.
- Old records are not implicitly deleted because their link or visible rows
  are missing. Keep official, pasted, and locally edited records distinct.
- Test fixtures use synthetic records only. This slice does not alter the
  baseline app, sign/publish an APK or verify Android WebView or live CUIMS.

Run from `rust-app` with `cargo test --offline sync::` after integrating
the module. The initial standalone run compiled the actual module and ran
28 synthetic tests; this count is independent of all baseline test reports.
