# Isolated Rust Android preview

The manifest declares Android 10+ and a **different application ID**,
`com.aryan.custudentportal.rustpreview.identityrepair`. The Java namespace remains unchanged. This development package cannot
replace the existing CU Portal app. It requires no account for the offline
shell. Going to an official CUIMS page requires a deliberate tap and handles
CAPTCHA and final submit manually inside Android WebView.

The Android host starts a script-free local WebView for pages rendered in Rust
and opens a separate official HTTPS WebView only after a deliberate tap. The
official view has no JavaScript interface, application password field, file
picker, camera or microphone permission grant, or third-party cookies. Its
first-party session cookies stay within Android WebView. CU Portal does not
read cookies, credentials, form values, hidden page content, or the full HTML.
Blocked top-level navigation and TLS failures show a generic offline message,
without sharing the original URL or an error string with the Rust renderer.

The experimental attendance panel evaluates one fixed, packaged read-only
script after the user taps **Review visible attendance**. Only allowlisted
visible attendance fields and an explicit visible student identifier can be
handed one way from the official document to Rust. The review is shown in an
offline panel and performs no save. A separate **Save reviewed rows** tap
re-reads the active official document; Rust requires the same origin,
identifier, and reviewed rows, then writes eligible rows to the app-private,
no-backup account store. A previously bound different account is refused.
Navigation, backgrounding or Cancel before Save is accepted invalidate the
review. Closing the panel does not undo a Save already accepted. Only a
transaction receipt can report saved rows. The private portal and attendance
actions require an explicitly unlocked Keyguard state and no detected
insecurity from the pinned app's test-key, fixed path and scoped package
signals. Where Android restricts its older system properties, a supported
public user-build signal is required instead; see [device admission](ADMISSION_COMPAT.md). Reported unavailable device state
blocks private handling; this is not a device attestation. Public
calculators do not need this check.

The public Rust shell, build status, official browser launcher, offline
attendance calculator and What-if calculator are wired. Numeric form input
is not retained in navigation history. Opening or closing CUIMS never marks
login or synchronization successful. Android account/lock behavior, official
session persistence, live CUIMS markup, authenticated multi-section sync,
and physical-device acceptance remain unverified. This development package
does not replace the legacy install.

The Android offline-account host uses explicit platform identity verification
to open saved data. API 30+ uses the OS strong-biometric or
device-credential prompt; API 29 uses the system device-credential activity.
The operating system's device credentials and biometric samples are never
provided to the app. The separate app PIN is entered only in its native
protected prompt; an opt-in policy can accept a system-verified strong result. The challenge is one-use,
private pages never run script or access the network, and locking,
backgrounding, losing focus, or the non-sliding native lease ending removes
the private display. This device verification does not sign in to CUIMS.
Official academic rows cannot be entered, pasted, edited or restored manually.
A read-only encrypted backup export remains available. A returned system
picker requires a new native lease for the same account.
Actual device, WebView-provider and backup-provider behavior still need
acceptance.

## Official CUIMS sync and optional section review

Use **Review section** to read a supported section on the visible, committed
official document. The review is script-free; the one read-only packaged
capture runs only on the separate official view. A manual save re-captures
the same section before Rust may commit. This does not bypass login or CAPTCHA.

**Login with CUIMS** and the official pane's **Sync now** button each authorize
one foreground, time-bounded sync over twelve supported academic sections.
Sign-in, credentials and CAPTCHA stay on CUIMS. Before collecting, the app
checks the visible UID against any existing app account. Only an exact
same-origin visible academic GET link approved by the native route policy
may be opened, including a link exposed by one allowed visible HTML-native
academic navigation disclosure. Hidden routes, guessed URLs, script actions,
sign-in controls and postbacks are not automated. The progress counts describe
sections checked, not records saved. Before one save attempt, the app verifies
the same UID again on the current committed official document. That final
identity check does not re-read previously collected rows. A positive native
save receipt returns to protected app access; partial or missing records
remain unavailable. Cancel, unexpected navigation, loss of foreground and
expiry disarm the run.

The local debug APK must contain byte-identical packaged scripts for both
attendance and the general section observer or the build fails before moving
it into the artifact output. These safeguards and host fixtures are not
proof that all real CUIMS pages or physical Android UI work as expected.

## Build locally

Install Android SDK platform 36, Build Tools 36.0.0, Android NDK r27c
(`27.2.12479018`) or later, a JDK, zip, and the Rust
`aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android` and
`i686-linux-android` targets. From the Rust project:

```sh
export ANDROID_SDK_ROOT=/path/to/android/sdk
export ANDROID_NDK_HOME="$ANDROID_SDK_ROOT/ndk/27.2.12479018"
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
bash android/test-origin-policy.sh
bash android/build-preview.sh
```

`ECJ_JAR` can point to an installed Eclipse Java compiler if only a Java runtime
is available. `CU_ANDROID_ABIS` can select a space-separated subset for local
smoke tests; the default contains all four legacy Android ABIs. The build
produces a local preview APK and isolated debug keystore
under the ignored build directory. It verifies signing and archive alignment and
does not install, publish, or prepare a release.

The standalone SDK build has no AndroidX browsing-data provider adapter and
cannot confirm sign-out/reset. The separate [official WebKit preview build](RESET_SCOPE.md)
includes genuine AndroidX WebKit and verifies application scope and artifact
identity. On an actual phone it still requires the provider's cleanup
capability and real completion callback before it can report clearing.

An offline Java origin-policy test is not proof that all Android WebView callback
paths were observed. Test renderer launch, links, back navigation, safe-failure
behavior, and the official website on a dedicated Android test device before
claiming those results. Do not enter student credentials in CI or test logs.

### Interface sounds and motion

**Settings → Interface sounds** is off until explicitly enabled. It is a
presentation preference for this Android installation, not part of a CUIMS
account, academic backup, or account reset. Local route taps and local editor
actions can play short, distinct cues. The official portal, its review toolbar,
PIN entry, automatic navigation, page refresh, and background work do not play
these cues.

Sound uses the system sonification channel and stays silent in mute/vibrate,
Do Not Disturb, when system touch sounds are off, during calls and when touch
exploration is in use. The tiny PCM files in `src/main/assets` were designed
as damped oscillators. Verify reproducible PCM with
`python3 rust-app/android/qa/ui_sounds.py`. No external sound files, service,
new permission, credential, or web scripting are involved. Native buttons use
Android's animation setting; the local attendance document uses
`prefers-reduced-motion`. Physical speaker/earbud output, response latency,
and physical-device accessibility still require on-device QA.
