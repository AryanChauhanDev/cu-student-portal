# Android admission compatibility

Android 13's standard SELinux policy prevents ordinary modern applications
from reading the legacy `ro.debuggable` and `ro.secure` flags, including
through an otherwise supported NDK API. Treating those restricted reads as
mandatory would deny private flows even on ordinary production devices.
The Android host intentionally does not attempt those reads on API 33+
or seek an alternate route to them.

The supported Android `Build.TYPE` value supplies a public classification:
`user` is a candidate for admission, `userdebug` and `eng` are positive
denials, and missing/unrecognized values fail closed. On older Android,
a positive legacy property reading still denies. The Keyguard must be
available and currently unlocked, and the pinned app's test-key, exact
path and limited package probes still deny upon positive detection.

This is not hardware attestation, proof that the device is unmodified, or
a real Android acceptance result. Synthetic policy tests verify each decision
branch; current stock hardware must still be tested to prove product behavior.

Primary Android policy: https://android.googlesource.com/platform/system/sepolicy/+/9fd568871
