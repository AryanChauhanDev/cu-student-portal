package org.cuportal.fixtureqa;

import android.app.Instrumentation;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.os.Bundle;
import android.os.SystemClock;
import android.webkit.WebView;

/** Lab-only runner; never linked into or distributed with the application APK.
 * No shadows, application-field writes, native stubs, callback injection,
 * credential access, device-property substitution or security bypasses. */
public final class FixtureInstrumentation extends Instrumentation {
    @Override public void onCreate(Bundle args) { super.onCreate(args); start(); }
    @Override public void onStart() {
        if ((getTargetContext().getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) == 0) {
            throw new IllegalStateException("Only the unchanged debug preview is admitted");
        }
        runOnMainSync(() -> WebView.setWebContentsDebuggingEnabled(true));
        Intent intent = getTargetContext().getPackageManager()
            .getLaunchIntentForPackage(getTargetContext().getPackageName());
        if (intent == null) throw new IllegalStateException("No launcher");
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivitySync(intent);
        Bundle ready = new Bundle(); ready.putString("fixtureRunner", "ready");
        // The same trusted Context path used by production, metadata only.
        // No canonical path is passed to or substituted into the application.
        java.io.File root = getTargetContext().getNoBackupFilesDir();
        String absolute = root.getAbsolutePath();
        String targetPackage = getTargetContext().getPackageName();
        ready.putString("fixtureRootAbsolute", absolute.replace(targetPackage, "<package>"));
        try {
            String canonical = root.getCanonicalPath();
            ready.putString("fixtureRootCanonical", canonical.replace(targetPackage, "<package>"));
            ready.putString("fixtureRootHasAlias", Boolean.toString(!absolute.equals(canonical)));
        } catch (java.io.IOException unavailable) {
            ready.putString("fixtureRootCanonical", "unavailable");
        }
        sendStatus(1, ready);
        // Node/CDP observes the real WebView, taps links, and serves synthetic
        // documents inside a host network namespace with loopback only.
        // A timeout is NOT a passing instrumentation result.
        SystemClock.sleep(240_000L);
        Bundle timeout = new Bundle(); timeout.putString("fixtureRunner", "timeout"); finish(2, timeout);
    }
}

