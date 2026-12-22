# Independent CU Rust acceptance audit

Reference: `bd6bf45332a21a916d0a719953285b437ac0ba9e`, exactly. Implementation comparison: `26dfb28c1545b1aed58dcb4274eaf373dc52ce3d`. The independent ledger records each of the 32 obligations, 80 baseline paths and 81 annotated baseline methods, with named paths/tests and a reason for each disposition. A snapshot cannot silently transfer to any future commit.

| Disposition | Meaning |
|---|---|
| `verified_offline` | Named observable behavior covered on host/synthetic evidence. This does not accept any end-to-end obligation. |
| `partial` | Some specific parts have code or evidence; remaining behavior is called out. |
| `requires_device` | Android and/or live portal evidence must be obtained separately. |
| `absent` | Target behavior is missing, even if scaffolding exists. |
| `intentional_difference` | Deliberate safer behavior is documented; not counted as equivalent or user acceptance. |
| `reference_only` | Historical asset/setup remains only as comparison input. |

Run from the repository root:

```sh
python3 rust-app/qa/verify_independent_inventory.py
cargo test --manifest-path rust-app/Cargo.toml --locked --offline --test bd6_synthetic_academics
```

The first command verifies inventory completeness and anchors against the exact comparison commit; it does not run or accept the named behaviors. The second checks the baseline's exact frozen localhost browser response objects and direct synthetic academic tables against actual Rust parsing, scoped SQLite reopen, independent receipt counts and the display model. It proves 12 equivalent parsed fixture sections and 11 durable sections; the absent profile write is explicit and must not be described as a twelfth save. No Android or live login takes place.

## Prioritized independent acceptance work

1. Review the separate Android protected-read candidate. A stored attendance row must be durable and readable in the actual Android screen only after a locally authenticated unlock; relaunch, background, account switch and stale callbacks must hide old data. Host JNI with simulated OS success is an intermediate test only.
2. Wire all-section official capture, routing and confirmed per-section results. Each section needs wrong-account, delayed/expired, unrecognized markup and partial-write tests using local synthetic fixtures first. Old Android UI behavior cannot be inferred from a typed parser.
3. Add durable scoped verified profile and preference merge. Preserve actual student/mentor/course/section, CGPA provenance and a legitimate avatar path. A parsed fixture is not a stored profile.
4. Complete the device academic controls: subject/course plan, calendar edit flow, radar, semester selector, local management, ID card, settings, accessibility and animation. Make user-selectable behavior observable through the actual installed entry point.
5. Verify secure local access and data lifecycle: no exposed legacy username/password, protected lock screen, legitimate biometric/PIN policy and controlled wipe, no backup leakage, and safe explicit encrypted import/export. Preserve intentional differences without marking them as parity.
6. Generate new exact-candidate Android screenshots under synthetic/redacted accounts and compare all six reference surfaces. Validate install and runtime on Android API 29+ before asking for any real CUIMS verification or production delivery.

Neither a fixture count, full Cargo pass, nor a source code checklist authorizes an APK release, branch change, actual install, Unicode credential handling or access to personal records.
