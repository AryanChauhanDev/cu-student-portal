# Explicit local pasted academic records

Native protected-pane actions are exactly:

- `https://cu-preview.invalid/action/manual-import`
- `https://cu-preview.invalid/action/manual-import-review`
- `https://cu-preview.invalid/action/manual-import-confirm`
- `https://cu-preview.invalid/action/manual-import-cancel`

The IDs carry no text, storage ID, URL parameter, file path or navigation
capability. The Android adapter must check that these came from the app's
own private pane. A portal WebView cannot invoke them.

Use an explicit native input box. Only the user's reviewed text is sent to
`LocalPasteSession::review`; neither this service nor a hidden page reads
the clipboard. Present a section picker and the resulting plain text fields
using safe native text or escaped private HTML. No copied text is supplied
to Confirm and no UID is collected. The worker's already verified, expiring
`OfflineSession` is passed through both steps. Returning a preview does not
open an academic database or write. Accept user confirmation only on the
same live unlock, opaque review token and current private pane. Clear
staging on lock, logout, background or cancellation; recheck lease before
showing a worker result in the UI.

The local parser expects a copied table with recognizable headers, tabs,
comma-separated cells (single-line quoted CSV supported) or explicit pipes.
Credentials-looking header columns, oversized, mixed-width and ambiguous
inputs are rejected. The parser never infers an account, grade point credit
or attendance totals from a percentage. Profile and official CGPA are not
pasted here. Existing records are preserved, including official attendance
and its timestamps. New rows have `paste:v1` or its fee-observation tags,
never a CUIMS source or sync stamp. Timetable and marks require an exact
unique existing matching subject; the receipt counts unresolved rows
separately rather than inventing a course. A checked explicit local
attendance table can add a missing local subject with its pasted totals,
but cannot modify an existing subject. A pasted result is a local record,
not proof of an official CGPA.

Confirmation can be used once, including on failure, and the typed batch is
merged only into the existing account database in one SQLite transaction.
The transaction adds new rows, reports preserved duplicates/matches and
unresolved courses, and doesn't create an account, upgrade a schema, or
verify a portal session. Without an existing bound and OS-unlocked private
account, the active-lease API refuses to review or write.

This Java-neutral service does not claim that an Android screen or a live
portal was tested. Host tests use a synthetic account, disposable SQLite
and no browser, clipboard or network.
