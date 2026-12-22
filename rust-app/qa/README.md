# CU Portal rewrite parity

Reference: **bd6bf45332a21a916d0a719953285b437ac0ba9e** (Git tree **51de9a8bcd5800d266178a4a6540567882a644ca**). This is the only source reference for the requested APK rewrite. The immutable inventory counts 80 tracked paths, 81 annotated Kotlin source test methods, and six visual references. Expanded baseline runs count individual fixture inputs; source methods and APK/device tests are not interchangeable. The 32 pinned baseline row IDs remain unchanged. The current [CUIMS-only product policy](../docs/CUIMS_ONLY.md) intentionally restricts several original flows; those rows record the retained official behavior and its negative controls, not fabricated parity for retired features.

The historical `independent_parity_bd6.json` evidence stays with its original comparison commit. Use `release_source_parity.py` for current tracked anchors. It distinguishes connected source, connected source with an intentional bounded difference, deliberately retired behavior, and device-evidence-only rows. A passing static audit is not runtime acceptance.

## Reproduce

Use Python 3.11+ (standard library only) in the repository root.

```sh
python3 rust-app/qa/parity.py verify-baseline
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s rust-app/qa -v
python3 rust-app/qa/parity.py template > /tmp/cu-rust-parity-mapping.json
```

Once the Rust work is committed and the checkout is clean, run actual host tests on an exact candidate. Pick a new directory outside the checkout. Use the package identifier from the candidate Android manifest; it must differ from the stable package during trials.

```sh
PYTHONDONTWRITEBYTECODE=1 python3 rust-app/qa/record_host.py \
  --android-package com.aryan.custudentportal.rustpreview.identityrepair \
  --reviewer 'actual test operator' --out /tmp/cu-rust-host-evidence
```

The recorder runs offline, locked Cargo library and integration tests, retaining stdout/stderr. Failed compilation, no selected tests, ignored/filtered cases, ambiguous output or a changed checkout produces **no passing receipt**. The host runner doesn't use a network or emulator, and the supplied package identity is not verified from an APK.

## Fill and audit a candidate mapping

1. Enter the exact candidate Git commit/tree, isolated application ID and minimum API 29. Never reuse receipts from another commit, even when its version label matches.
2. Map every old tracked file to its tracked Rust counterpart, an explicitly substituted tracked path, or (non-runtime only) a reference-only disposition. Use `pending` while unresolved.
3. Map every baseline source test to a concrete passing `scope:check-id`; map each feature to receipts in all of its requested scopes. Don't reuse a generic passing test for unrelated behaviors; verify intent against the fixture and assertions.
4. Include sanitized reviewed receipts and local raw evidence files (relative sibling `artifact.name`, positive passed count, exact checks, no failures/skips, SHA-256). Evidence scopes are `host`, `browser`, `android`, `visual`, `live`, `decision`; never relabel one as another. Use `decision` to record the accepted product differences. Credential replay and restore/import into official records are not provided; manual academic CRUD, paste, local portraits, and public calculators are retired subflows. A decision records scope, not an Android or live pass. Screenshots use synthetic records; do not defeat secure-screen behavior to capture real data.

```sh
python3 rust-app/qa/parity.py audit --mapping /tmp/cu-rust-parity-mapping.json \
  --receipt /tmp/cu-rust-host-evidence/cargo-host.json
```

Repeat `--receipt` for each scoped receipt. Add `--scope host` to inspect a partial scope; that is not full acceptance. Exit 1 is incomplete and exit 2 is invalid or unresolvable input. Independently inspect the contents of all attached evidence: a matching digest binds the supplied bytes, but does not prove the test assertions or the origin of a manual log.

**Not interchangeable:** synthetic Cargo/browser checks, screenshot parity, APK build/sign/alignment/install, and owner-authorized Android live verification. A future live device plan needs isolated package/synthetic fixture runs first, then user-entered official sign-in and CAPTCHA, only redacted result receipts, API 29 compatibility, overnight official session behavior, identity isolation, launcher/restart and biometric/Keystore checks. The gate cannot release, dispatch, merge, upload, update an existing install, or authorize any of those effects.

### Public entry and retired-route browser check

From `rust-app/`, build `cargo build --offline --locked --example preview_document --example scoped_document`.
Run:

```sh
python3 qa/browser_login.py --driver target/debug/examples/preview_document --chromium /path/to/chromium
python3 qa/browser_entry_motion.py --driver target/debug/examples/scoped_document --chromium /path/to/chromium
```

These check the one official Students action, separately protected returning unlock, absence of app-local credential fields, retired public routes, and stationary tap targets. The official handoff is intercepted locally. No CUIMS credentials or network are used; this is desktop Chromium evidence, not actual Android WebView sign-in or device acceptance.

### Protected screen controls and device boundary

The [Android lifecycle suite](../android/qa/robolectric/README.md) uses the actual
Activity and Rust JNI with a simulated Android framework. It is distinct from
browser-only checks of local HTML rendering and SQLite-only regression tests.
For the in-page radar, syllabus, subject/exam counters, and reduced-motion paths,
build the `scoped_document` example and run `browser_reference_surfaces.py`
and `browser_marks_motion.py` with a supported local Chromium. Those use
synthetic records from the reference fixture, never real student data.
See the [device checklist](ANDROID_DEVICE_ACCEPTANCE.md) for the steps no host
result establishes. Do not treat a previous proof as attached to new source.
