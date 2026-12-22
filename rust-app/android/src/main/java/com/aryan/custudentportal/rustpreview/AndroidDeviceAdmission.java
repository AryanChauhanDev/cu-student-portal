package com.aryan.custudentportal.rustpreview;

import android.app.KeyguardManager;
import android.content.Context;
import android.content.pm.PackageManager;
import android.os.Build;
import java.io.File;
import static com.aryan.custudentportal.rustpreview.DeviceAdmission.Observation;

/** Android adapter for the pinned application's existing root signals. */
final class AndroidDeviceAdmission implements DeviceAdmission.Signals {
    private static final String[] ROOT_PATHS = {
        "/system/bin/su", "/system/xbin/su", "/sbin/su", "/system/su",
        "/system/bin/.ext/.su", "/system/usr/we-need-root/su-backup",
        "/data/local/xbin/su", "/data/local/bin/su", "/data/local/su",
        "/su/bin/su", "/magisk/.core/bin/su", "/data/adb/magisk", "/data/adb/ksu",
        "/sbin/.magisk", "/data/adb/modules"
    };
    private static final String[] ROOT_PACKAGES = {
        "com.topjohnwu.magisk", "io.github.huskydg.magisk", "me.weishu.kernelsu",
        "eu.chainfire.supersu", "com.noshufou.android.su", "com.koushikdutta.superuser",
        "com.thirdparty.superuser", "com.yellowes.su", "com.zachspong.temprootremovejb",
        "com.ramdroid.appquarantine", "com.devadvance.rootcloak", "de.robv.android.xposed.installer"
    };

    private final Context context;
    AndroidDeviceAdmission(Context context) {
        this.context = context;
    }

    private static native int nativeBaselineSystemProperties();

    @Override public Observation deviceLocked() {
        KeyguardManager keyguard = context.getSystemService(KeyguardManager.class);
        if (keyguard == null) return Observation.UNAVAILABLE;
        return keyguard.isDeviceLocked() || keyguard.isKeyguardLocked()
                ? Observation.PRESENT : Observation.ABSENT;
    }

    @Override public Observation testKeys() {
        String tags = Build.TAGS;
        if (tags == null || tags.trim().isEmpty()) return Observation.UNAVAILABLE;
        return tags.contains("test-keys") ? Observation.PRESENT : Observation.ABSENT;
    }

    @Override public Observation rootPaths() {
        // Same unprivileged metadata-only probes as the legacy app. A file not
        // visible to this app is not proof of the device's global state.
        for (String path : ROOT_PATHS) {
            if (new File(path).exists()) return Observation.PRESENT;
        }
        return Observation.ABSENT;
    }

    @Override
    public Observation rootPackages() {
        PackageManager packages = context.getPackageManager();
        if (packages == null) return Observation.UNAVAILABLE;
        for (String name : ROOT_PACKAGES) {
            try {
                if (packages.getPackageInfo(name, 0) == null) return Observation.UNAVAILABLE;
                return Observation.PRESENT;
            } catch (PackageManager.NameNotFoundException notVisible) {
                // Manifest declares visibility for exactly these baseline IDs.
            }
        }
        return Observation.ABSENT;
    }

    @Override public Observation unsafeSystemProperties() {
        // Android 13+ SELinux policy deliberately denies these legacy
        // properties to ordinary modern apps. Do not try other access paths.
        // Use the supported public Build.TYPE classification there; on older
        // Android retain any positive legacy signal the platform provides.
        int legacy = Build.VERSION.SDK_INT >= 33 ? -1 : nativeBaselineSystemProperties();
        return DeviceAdmission.baselineBuildSignal(Build.TYPE, legacy);
    }
}
