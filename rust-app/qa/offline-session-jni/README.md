# Offline read gate JNI acceptance

Historical comparison: this independent lab fixture originally called the seven native offline session methods from frozen source `914a1eb86ebaba4616096cb7b90ff13978e62253`. It seeds two authentic Rust SQLite fixtures via the earlier real-JNI review/commit method. Input is collected using the existing synthetic Chromium attendance-capture fixture, with all external page requests disallowed.

The host explicitly **simulates** the successful OS credential callback. It does not replace, test, bypass or perform actual Android authentication. Rejecting stale prompts, lock, crossed Activity/directory, teardown and unbound store is host logic coverage only. The distinct Rust clock-injected unit tests evaluate the exact lease expiry separately.

Build the frozen comparison source with the opt-in feature:

```sh
cargo build --manifest-path /path/to/frozen-source/rust-app/Cargo.toml --locked --offline --features host-jni-qa --lib
python3 rust-app/qa/offline-session-jni/run.py \
  --library /path/to/frozen-source/rust-app/target/debug/libcu_portal.so \
  --chromium /path/to/chrome-headless-shell --java /path/to/java --javac /path/to/javac
```

The temporary Java credential-stub class matches the Android JNI class name only to resolve native symbols. It is never packaged in the APK. The harness checks true byte digests and reopens both academic SQLite stores from outside the JVM after exercising the read-only lease. No real device, password, account data, networked CUIMS request, launcher, or app publication is involved.

Use --require-subjects when gating the separate Subjects route. The frozen comparison commit renders Home after simulated successful authentication, but does not render the stored data through the standalone Subjects route. This known missing UI surface never counts as an accepted feature. SQLite may create an empty WAL and an SHM coordination file on the first read-only connection. The harness distinguishes those from mutation of the academic database or account registry; it does not claim zero filesystem effects.

On current app-PIN-integrated candidates, each seeded sandbox deliberately completes an authorized synthetic initial Setup→Keep Device Verification Only decision before pristine read fingerprints. A real product default with no policy must not slip through. For enrolled app-PIN/returning write integration coverage, use the separate pin-flow-jni runner.
