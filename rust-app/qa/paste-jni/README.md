# Retired academic paste JNI acceptance

CU Portal accepts academic records only through reviewed official CUIMS capture.
The historical paste ABI remains callable by a migration QA harness, but both
functions return a constant CUIMS-only denial before reading any input, and no
route opens a paste dialog. Cancel is a no-op because there is no pending ticket.

This fixture tests the actual native symbols against synthetic locked, unlocked,
and retired session states. It independently verifies that neither authoritative
nor legacy academic SQLite bytes or receipt counts change.

```sh
cargo build --manifest-path rust-app/Cargo.toml --offline --locked --features host-jni-qa --lib --example seed_editor_qa
python3 rust-app/qa/paste-jni/run.py --jdk "$JDK_HOME" \
  --lib rust-app/target/debug/libcu_portal.so \
  --seed rust-app/target/debug/examples/seed_editor_qa
```

No real account, live CUIMS session, or physical phone is used.
