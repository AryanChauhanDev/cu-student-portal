# Manual attendance review: offline acceptance

This checks only the next explicit manual attendance transaction in the Rust prototype. It uses synthetic documents and a disposable app-private SQLite directory. It must not contact CUIMS, log real UIDs or private rows, talk to a connected device, grant a trust session, or submit forms.

| Case | Actions | Required result |
|---|---|---|
| Complete | Scope synthetic document, stage permitted visible rows, inspect review, explicitly request confirmation, finish a fresh capture from that same unchanged document | Review and capture request do not write. Save commits exactly two verified rows. SQLite reopened from disk returns those rows and independent attendance observation time. Verify redacted copy or display separately at its UI boundary. |
| Discard | Cancel a staged review or cancel after confirm is requested | Late completion cannot save. Attendance and its observation remain unchanged. |
| Account changes | Begin review as synthetic account A; supply confirmation from synthetic account B | Neither account is updated; a subsequent new explicit review must not use A's staged rows. |
| Document changes | Replace the capture epoch before confirmation or between request and callback | No save from stale review; currently valid-looking rows do not make a stale capture valid. |
| Payload changes | Change one otherwise valid visible row on the same document | No save until explicitly reviewed again. Do not replace the displayed approval data silently. |
| Ambiguous row mapping | Two sanitized rows resolve to the same saved subject | Reject ambiguous review or roll back the full SQLite transaction; do not advance the receipt or observation time. |
| Lock or teardown | Simulate invalidation while waiting for a recapture callback | Closing the UI discards the staged transaction. A late callback cannot cause a database write. |
| Single use | Try to apply the already completed confirmation twice or after starting a new review | At most one save; no reuse of a consumed request or venue state. |

Use validated nonzero opaque account aliases. Use one genuine 0 count and an inconsistent visible attendance percentage in a separate row so unverified data is never silently promoted. A matching synthetic origin/context fixture is not proof of Android WebView identity, view visibility, DOM routing, or real CUIMS. Compile/test Android interop separately; never describe the host tests as device checks.

Run the production state-machine and database tests from `rust-app/`:

```sh
cargo test --locked --offline --test manual_attendance_acceptance
```

The UI state and Java lifecycle are distinct boundaries. The Rust tests model invalidation directly; they do not claim Android lock/unlock or Activity teardown was performed by a deployed app.
