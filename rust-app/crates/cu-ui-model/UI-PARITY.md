# UI reference and evidence

Frozen Android reference: bd6bf45332a21a916d0a719953285b437ac0ba9e.
This crate implements a presentation model, **not** a replacement renderer, local database, or production authentication provider.

## What is runnable

- Route identifiers, validated subject IDs; all four tab destinations and eleven More destinations.
- Eight home shortcuts, in reference order, with selected tab semantics. Ordinary Back at a tab asks Android to exit; detail/portal Back returns to home or login according to local profile state.
- Cold-start loading, root block, lock, optional PIN setup and explicit trusted unlock/session callbacks. On stop/start compare monotonic elapsed time; hide data at loading/lock/root gates. Never infer a validated official session from a login tap. Local offline profile and official online identity must be verified by their respective adapters. A boolean setter is **not** proof of either.
- Rust semantic page projection: titles, navigation labels and roles, selected tab, filtered module rows, subject details, name/credit/attendance sorting, missing/empty distinction, CGPA hidden/unavailable/observed zero. Screens guarded from stale route-scope rows. Hidden UID or CGPA is not included in this semantic tree.
- Seven-day (including Sunday) selector; selected day remains until true local date changes. 'Now' marker requires today's selected day and half-open class interval. Marks expand/selection state and forecast slider 7–90 days.
- Colors use the pinned reference's Ink, warm paper, brand red and foreground values. These are **model tokens only**, not pixel parity.

## UI surface still requiring integration, interaction tests and real Android checks

| Baseline file | Behaviors requiring full UI/OS parity |
|---|---|
| MainActivity.kt | Root detection, storage hydration, relock and verified biometric/PIN callbacks, setup/regeneration, window privacy, navigation animation, tab haptic, snackbar, inset handling. |
| Screens.kt | Login UID field, opening official WebView; Home photo picker/crop and course/mentor/CGPA; subjects/cards/dots, filter popup; Timetable day counts/current marker and slot CRUD/time validation; interactive radar and syllabus, marks CRUD; result semester/grade progression and result CRUD. |
| Modules.kt | Exact six module entries, add/edit/delete, date countdown, fee totals withheld for incomplete portal entries; ID mask/photo/disclaimer; forecast and subject history/attendance manual actions; Settings editing/theme/backup/open/create file/clear/logout/About; More routes. Model does not write official attendance. |
| Components.kt | Card, pill, target ring, status labels/colors, animated entry, section action, icon-based empty state, relative times. |
| SecurityUi.kt | PIN pad lock/setup, biometry, user-confirmed options/wipe, lockouts, TalkBack semantics, capture suppression. |
| WebSync.kt | Official embedded WebView, lifecycle, login/prompt, review/import/report/expiry/partial states, fallback for missing data, safe clipboard summary. Manual CAPTCHA and actual phone testing remain separate. |
| Theme.kt, resources | Exact dark/light display, Inter type weights/sizing, launcher resources, geometry/logo/canvas and original app colors. Eight approved tile color accents are a separate requirement; the pinned baseline itself uses a single red icon tint. |
| ScreenshotTest.kt | Six sample-only reference PNGs (login/home/timetable/marks/result/lock); no live data or proof of Android rendering/accessibility. Need independent reference images of new isolated Android application and semantic interaction tests. |

Paths for Kotlin files above are under app/src/main/java/com/aryan/custudentportal/{,ui/}, with tests in app/src/test. Application resources under app/src/main/res include four launcher graphics, inter_regular.ttf, values and backup rules. Preserve suitable assets and their licenses, distinguish source licensing from permission to publish upstream. Compare actual selected branch if scope expands beyond the frozen pin. No real student data is in this crate.

To test: cargo test -p cu-ui-model (or cargo test --offline in the crate when not integrated).

### Scoped reader (Rust HTML, pinned bd6bf45 only)

`AccountScreens` is a read-only projection supplied by the verified local account adapter.
The renderer serves Home, its eight shortcut targets, seven timetable weekdays, marks
expansion, result semesters, and six module lists. Partial fee receipts suppress global
totals. Text is escaped, null/empty/error are distinct, hidden CGPA values are omitted,
and the ID-card page keeps the UID hidden. The real Android entry must supply an
unlocked, hydrated and account-bound context; public navigation and loading an official
portal page do not grant that context. A synthetic fixture is available only in the
host QA example, never in Android. There is no private data in the anonymous build.

The reader does not implement all CRUD dialogs, radar graphics, biometrics, all
original animation, personal photo, complete ID toggle, or live CUIMS synchronization.
Read-only pages are not feature parity. Host test commands:

```sh
cargo test --locked --offline -p cu_portal --lib android_render_tests
cargo build --locked --offline --example scoped_document
python3 qa/browser_academics.py --driver target/debug/examples/scoped_document --chromium /path/to/chromium
```
