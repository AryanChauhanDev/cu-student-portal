# CU offline store: pinned-source coverage

Only source reference: bd6bf45332a21a916d0a719953285b437ac0ba9e.
The interface is Rust; SQLite and Android components are dependencies, not
rewritten Rust application code. No old app database is opened automatically.

**Implemented and host-tested on synthetic SQLite files**

- New private databases have the pinned Room v2 layout and identity, including
  all seven academic tables. The pinned v1-to-v2 migration preserves row IDs,
  course links, and existing records; unknown schemas are refused without reset.
- Scoped files and every scoped operation require the same nonzero opaque binding.
  Android must establish that binding from a verified student, not typed input.
- Transactional attendance batches return saved semantic keys only after commit.
  Invalid or ambiguous rows roll back the batch. Empty batches do not advance sync.
- Timetable, marks, result and seven module categories now have account-scoped,
  transactional writes plus scoped read APIs. Stored-row identities, not attempted
  writes, produce receipts; wrong or colliding keys roll the batch back. A
  recognized explicit empty observation is not a missing response and does not
  clear cached records. Callers still must prove the portal response.
- Result and module read APIs retain source/provenance and distinct
  subjects. Unknown field sentinels do not become invented grades or denominators.
- Official totals and local scenario edits are intentionally distinguished: the
  verified count is not overwritten by a manual mark. This is a safety rule;
  do not describe displaying a projection as reporting official CUIMS totals.

**Baseline inventory**: subjects, slots, attendance_records, assessments,
semester_results, module_items and sync_log. The pinned DataStore profile/settings and photo
reference were separate from Room; the rewrite uses an independent private preferences database. Neither credentials nor sessions belong in either.
One course may have multiple exams; different courses may share a title, and
course-code-less timetable subjects are valid. Schema JSON and Dao.kt override
README shorthand: semester_results has a semester index, no unique semester/code
index; module kind/date are separate; marks summaries compare sums, not a mean
of percentages.

**Not proven**: live student sync, Android UI/store lifecycle, on-device encrypted backup
interop or complete Android CRUD/import routes for every screen, Android backup/restore,
APK installation, or cross-version upgrade on an actual student's phone. No
personal files or devices were read or modified in these tests.

Numeric zero is preserved when measured. Historical Room values which lacked evidence about a missing 0/3 default cannot retroactively prove a measured value. Scoped profile/preferences, manual CRUD and synthetic Java/Rust backup interoperability are implemented here; see [service boundaries and tests](OFFLINE_SERVICES.md). On-device UI/WebView integration is outside this crate.
