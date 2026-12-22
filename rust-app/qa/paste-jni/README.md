# Native-only local paste Android hook

This successor does **not** edit MainActivity. The Activity owner may wire
the following once the private route and focus guard are active:

- On a main-frame user gesture from the already-unlocked app-owned pane,
  call `PasteController.recognizes(requestUrl)`. It accepts only
  `https://cu-preview.invalid/action/manual-import`. The link carries no data.
  Do not recognize it from the official portal WebView, untrusted content,
  an Android deep link, or a background callback.
- Use `new PasteController(host, reviewWorker)`. Supply the active offline
  handle and application `getNoBackupFilesDir()` as the trusted root through
  `Host.currentHandle` / `Host.trustedPrivateRoot`; never from page data.
  `Host.visible` is the existing UI private-pane proof and
  `Host.workerAllowed` the existing worker private-admission check.
- Sample `controller.ownsFocusedDialog()` alongside the other explicit
  secure native dialogs in the Activity's focus proof. Set
  `Host.reevaluateOwnedWindow` to the existing focus reconciliation.
  The same owned FLAG_SECURE dialog stays visible from review through final
  Save, with inline selection and no extra dropdown or confirmation window.
- Call `invalidate()` with other private dialogs on lock, pane/route change,
  background, destroy and cancellation. The native session also clears
  pending review data on lock, expiry, new challenge and session retirement.
- Only `Review` in the native dialog reads the EditText supplied by the user.
  The app calls no clipboard API. Review displays bounded typed candidates as
  plain native text. The separate Save button sends only the opaque ticket
  and the trusted native host state. A fresh Rust lease and reviewed
  transaction decide actual saved, preserved and unavailable counts.
  Stale native results cannot be displayed in an invalid/locked pane.

Host verification uses the exact PasteNative JNI exports, synthetic
platform unlock callbacks, a disposable SQLite database and real committed
receipts. It separately inspects raw SQLite after the Java process exits to
verify local provenance, untouched official counts and no new sync stamp.
This is not a physical-phone or live CUIMS claim.

```sh
cargo build --manifest-path rust-app/Cargo.toml --offline --features host-jni-qa --lib --example seed_editor_qa
python3 rust-app/qa/paste-jni/run.py --jdk "$JDK_HOME" \
  --lib rust-app/target/debug/libcu_portal.so \
  --seed rust-app/target/debug/examples/seed_editor_qa
```
