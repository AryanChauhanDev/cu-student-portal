# App-local PIN core

Independent implementation against the local PIN behavior in bd6bf45. The new caller must first verify the local system credential or Android strong biometric through its real native callback. No CUIMS password, CAPTCHA, WebView, or Android account credential is read by this module.

- Pinned 4–6 ASCII digits, library PBKDF2-HMAC-SHA256 using the original parameters, independently random 16-byte salt, 32-byte verifier, constant-time final comparison. Scratch PIN byte arrays are cleared by Rust before it returns. Native UI/JNI must use independently cleared scratch buffers and never put a PIN into an ordinary string, a query URL, a log, or a message.
- A private POSIX 0700 directory and 0600 database are scoped to the previously confirmed opaque account alias and application no-backup root. Every operation rechecks existing binding. Missing policy means an explicit setup/skip is required. An existing namespace with a missing database, corruption, an unknown schema, wrong/private-file mode, or a different bound alias is refused. No implicit migration or recovery.
- Transactions persist failure count and reset it only after verified current PIN. Fifth wrong attempt locks the PIN and alternative admission until a separately approved recovery procedure. No automatic data wipe, and the module does not erase academic records. Original automatic-wipe behavior is an explicit safety difference, not declared equivalence.
- Only an explicit setup skip or verified-PIN disarm stores OS-only mode. Enabled app PIN cannot be bypassed by an ordinary Android device credential. An enrolled strong biometric alternative must be selected explicitly using current PIN and still requires an actual platform callback; the core produces a policy decision, not a verified biometric event. Changing PIN clears the biometric opt-in.

Use a security-worker thread for derivation and storage. The Android integration must keep the app locked until `policy()` is known; do not treat setup-required as a read grant or null/invalid state as disabled. Constrain accepted PIN results to the same foreground Android Activity, account, pending native callback and generation that requested them. Invalidate staged prompts/leases on lock, timeout, navigation, logout, account change and teardown. Setup, change, off, biometric opt-in and recovery remain real native UI/platform acceptance work. Do not copy the verifier database into backups, migration exports or diagnostic artifacts.

```sh
cargo test --locked --offline --test app_pin_policy
cargo test --locked --offline --lib -- app_pin::tests::uses_the_frozen_baseline_kdf_parameters
```

These synthetic tests verify policy, persistence and a functional KDF reference only. They do not assert true Android unlock, BiometricPrompt, Keystore, migration of existing encrypted preferences, complete wipe or release readiness.
