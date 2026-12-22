# Offline attendance JNI acceptance

The same five Rust JNI exports declared by the Android `MainActivity` are exercised from a desktop JVM. The host fixture class has that exact package name only to resolve JNI symbols; it is compiled in a disposable directory and is never part of an Android APK. The opt-in Rust `host-jni-qa` feature is for this check, not required by Android.

From `rust-app/`, with offline dependencies cached and local POSIX Chromium/Playwright and Java tools:

```sh
cargo build --locked --offline --features host-jni-qa --lib
python3 qa/attendance-jni/run.py \
  --library target/debug/libcu_portal.so --chromium /path/to/chrome-headless-shell \
  --java /path/to/java --javac /path/to/javac
```

Pass `--ecj /path/to/ecj.jar` if using ECJ instead of javac. The runner intercepts a single synthetic page in Chromium, aborts any other page request, invokes the production read-only capture script, and sends initial, fresh Android-wrapped, changed-row, and changed-account captures through the real JNI call. The accepted capture saves two rows; a separate read-only SQLite process validates rows, source and exact single receipt count after JVM exit. A premature, stale, edited, replayed, cancelled or terminated review cannot create another acceptance result.

The test uses no live account, Android WebView, APK installation, or real device. The separate pure-JVM lifecycle test exercises cancellation and loss of stale UI authority; cancellation after the current explicit Save entered an atomic native transaction suppresses a stale receipt, not a claim that an in-progress write rolled back.
