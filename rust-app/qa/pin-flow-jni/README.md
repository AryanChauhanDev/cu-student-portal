# App PIN and returning write JNI fixture

From the Rust project root, compile the real library using `cargo build --locked --offline --features host-jni-qa --lib`, and run:

```sh
python3 qa/pin-flow-jni/run.py --library target/debug/libcu_portal.so
```

The runner starts a desktop JVM and uses the exact exported JNI methods. It seeds synthetic SQLite data through a real explicit first official attendance review. A successful OS credential callback is simulated only in the host class; the previously unconfigured policy must deny implicit unlock. The fixture tests PIN enrollment and scratch clearing, locked/stale/legacy write denial, returning portal-only authorization, one permitted returning write, and confirms the final database/receipt from outside the JVM. No actual Android unlock, enrollment, APK or CUIMS connection occurs.
