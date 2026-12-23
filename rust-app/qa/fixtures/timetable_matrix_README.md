# Timetable matrix regression

This is synthetic fixture data, not a CUIMS account export or proof of live sync.

Public original implementation evidence is pinned to:
- https://github.com/Arshgill01/cuims-clear/blob/77aa0364adf79e2dea4d7bb679d32cb93131a78a/outputs/cuims-clear-chrome/attendance-parse.js#L285-L351
- https://github.com/Arshgill01/cuims-clear/blob/77aa0364adf79e2dea4d7bb679d32cb93131a78a/tests/fake-cuims.mjs#L41-L52

The public implementation documents weekday columns, time rows, two grid IDs,
visible course-code/title mapping tables, and coded class cells. Its test page
has no semantic timetable heading. It is third-party implementation evidence,
not an official schema or authenticated current CUIMS markup.

`browser_cuims_timetable_matrix.py` intercepts all requests and runs the actual
production capture asset in Chromium. The stored JSON is that script's emitted
wire. Native `chromium_timetable_matrix_wire_preserves_explicit_values_and_account_boundary`
replays this wire without inventing courses, times, or optional fields.

Intentional limits:
- Only the exact observed read-only timetable route and known grid IDs qualify.
- Explicit visible course mapping is required; no arbitrary text becomes a class.
- A trailing AM/PM qualifies the whole range only when both qualified times are
  valid and increasing. An ambiguous noon crossing is not guessed.
- Multi-row/column cells, hidden/control/editable text, conflicting mappings,
  duplicate weekdays, and malformed times are rejected, not guessed.
- Regular capture still needs main-document UID proof. UID-less staged capture
  remains provisional and does not change native final identity verification.
- No credentials, cookies, live CUIMS account, or physical Android device was used.
