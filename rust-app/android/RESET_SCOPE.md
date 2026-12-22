# Preview-only account reset and sign-out

The Settings privacy controls use native secure Android sheets. A full reset
requires two differently labeled confirmations and a fresh system-device
verification. The app drains native sessions, closes the official/private
WebViews, fences new portal panes, and asks AndroidX WebKit for completion of a
default-profile browser cleanup before asking Rust to erase this preview's
private account. The separate sign-out performs browser cleanup only; it
keeps academic records, local registration and the PIN.

The public `WebStorageCompat.deleteBrowsingData` API (AndroidX WebKit 1.13+)
and the `DELETE_BROWSING_DATA` provider feature must both be present. The
standalone SDK/NDK preview does not add AndroidX dependencies implicitly. If an
approved AndroidX artifact and its declared dependencies are not packaged, or
the Android WebView provider cannot prove completion, these operations
report unavailable rather than remove local records or claim sign-out. Android's
older void `WebStorage.deleteAllData` is not accepted as proof. No private/hidden
Android methods or directory removals are used for browser cleanup.

Browser deletion itself is not an atomic OS transaction. If the frontend loses
the foreground after clearing starts, app-only browser data might be cleared,
but the app does not authorize a new local-account erase from that callback.
If a certified callback never arrives, official browsing stays fenced in
this process rather than race ongoing cleanup. The host-side test does not
establish behavior on a real Android WebView provider or student account.

## Opt-in verified runtime

Use `CU_WEBKIT_OUT=/path/outside/checkout bash rust-app/android/build-webkit-preview.sh`
with a clean Git checkout, JDK 17+, Gradle 8.9, SDK/build tools 36, NDK 27c,
and Rust Android targets. Set `CU_ANDROID_GRADLE` to the local verified Gradle
8.9 executable if it is not on PATH. This opt-in build resolves the exact
`androidx.webkit:webkit:1.13.0` AAR from Google Maven using standard Gradle
transitives, not the test fixture or an AndroidX file from another repository.
The normal no-AndroidX SDK builder remains available unchanged.

The script records the complete resolved module hashes, source commit/tree,
debug certificate and APK digest, checks both published AndroidX classes are
defined in signed DEX, checks all packaged assets and four Rust libraries
against the separately built SDK-only preview, and checks 16 KiB ZIP alignment.
The signed artifact is still a preview: a real Android WebView provider must
advertise the cleanup feature and deliver the real completion callback.
