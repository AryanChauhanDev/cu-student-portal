# Official-section WebView adapter boundary (verified source only)

The static JS asset returns a read-only, bounded observation for a
specific section or one candidate for a known visible academic GET link.
It does not navigate, click, submit, inspect credential values or make
requests. It is never injected via a bridge exposed to a portal document.

## Native review and optional read-only queue

1. The Activity constructs `OfficialSectionController.Document` only from a
   foreground official pane with an independently canonicalized origin,
   a fresh main-frame commit and the exact current navigation epoch.
   Recreate/advance the epoch on reload and same-document route changes.
2. On an explicit Review tap, use `beginReview`. Ask native for the fixed
   script and evaluate it on the one live committed WebView; use the
   ticket section and origin, not values supplied by page script. Deliver
   only if the live pane, epoch, route and ticket still match.
3. Java preview only requests a bounded native preview. Native obtains a
   typed `OfficialCaptureSeal` without an account binding or storage.
   It exposes the explicitly observed UID only to the native account
   selector, never to logs, filenames, copied status or the preview page.
4. Only a separate Save tap gets a confirmation ticket. Re-observe
   the same committed visible document, compare the opaque review seal
   and fresh seal in native, then perform at most one authorized write.
   Compare account, section, rows, metadata and limits. Rust results must
   reflect real committed store receipts. A DOM read or passed JS callback
   is not a write. Cancellation, logout, lock and background invalidate.
5. Explicit AutoSync starts a bounded twelve-section staging queue, not
   an unattended save. The Android adapter should delay retries without
   holding the UI thread. A native-approved candidate is an exact
   origin-relative known academic GET path only, with no query, fragment,
   action or credential. Native Java still checks path syntax and accepts
   a new read only after the expected same-origin current main-frame
   commit. A hidden-only menu, ASP.NET POST-back-only link, login
   challenge, changed account, or unexpected redirect is not automated.
   Cached data remains available. Completed staging needs a separate
   stable native confirmation and actual store receipts.

Manual attendance from the previous candidate retains its separate
fallback/limitations. This controller is intentionally not yet bound to
`MainActivity`; the host tests call its public-facing state operations
with synthetic data only. In particular, an Activity cannot simply pass
an estimated, stale, hidden or copied browser table into the native
official store. Live CUIMS and physical-device behavior remain unverified.

## Reproduce

From the repository root, run the Chromium fixture script with an
available executable and an empty scratch output directory:

```sh
python3 rust-app/qa/browser_cuims_sections.py --chromium "$CHROMIUM" --wire-dir "$WIRE_DIR"
cargo run --manifest-path rust-app/Cargo.toml --offline --example replay_visible_sections -- "$WIRE_DIR" "$NEW_STORE_DIR"
cargo test --manifest-path rust-app/Cargo.toml --offline --lib sync::wire::
```

The fixture harness intercepts every fixture navigation, rejects all
other requests, and never visits the real university service. The
browser-to-Rust replay at the pinned base stages all 12 sections, confirms
SQLite receipts in 11, and reports profile storage as unconfirmed.
Explicit on-page CGPA is separate evidence, not a computed CGPA or a
durable-save claim. Match receipt assertions to the exact candidate, not
to older releases.

### Standard academic menu disclosure
Only the explicitly started Auto Sync path uses `menu-link`. If no visible safe link already exists, this mode may open a single native `<details>` inside a visible navigation landmark, with a visible plain Academics summary and passive navigation elements. A visible labeled UID in the main document, no sign-in challenge and the expected official origin are prerequisites. It then returns a visible same-origin academic GET candidate for the existing Rust path, account and document checks. There is no simulated click, form submission or arbitrary handler execution by this code. Generic toggles, interactive subtrees, ambiguous disclosures and non-GET web actions are left for the user. Manual capture, ordinary link lookup and final identity proof never change the document. The portal may independently react to its own browser events.
