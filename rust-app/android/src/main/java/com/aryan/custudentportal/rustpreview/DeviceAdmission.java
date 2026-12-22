package com.aryan.custudentportal.rustpreview;

/** Conservative use of existing baseline signals, not a device attestation. */
final class DeviceAdmission {
    enum Observation { PRESENT, ABSENT, UNAVAILABLE }
    enum Verdict { ALLOW, LOCKED, INSECURE, UNAVAILABLE }

    interface Signals {
        Observation deviceLocked();
        Observation testKeys();
        Observation rootPaths();
        Observation rootPackages();
        Observation unsafeSystemProperties();
    }

    private interface Probe { Observation get(); }

    private DeviceAdmission() {}

    private static Observation read(Probe probe) {
        try {
            Observation value = probe.get();
            return value == null ? Observation.UNAVAILABLE : value;
        } catch (RuntimeException | LinkageError inaccessible) {
            return Observation.UNAVAILABLE;
        }
    }

    static Observation baselineBuildSignal(String publicBuildType, int legacyPropertySignal) {
        // Do not reinterpret unavailable private properties as a positive
        // security attestation. Require Android's supported public user-build
        // classification and independently deny each observed unsafe signal.
        if (legacyPropertySignal == 1 || "userdebug".equals(publicBuildType)
                || "eng".equals(publicBuildType)) return Observation.PRESENT;
        if ("user".equals(publicBuildType) && (legacyPropertySignal == 0 || legacyPropertySignal == -1)) {
            return Observation.ABSENT;
        }
        return Observation.UNAVAILABLE;
    }

    static Verdict checkScreen(final Signals platform) {
        if (platform == null) return Verdict.UNAVAILABLE;
        switch (read(new Probe() { @Override public Observation get() { return platform.deviceLocked(); } })) {
            case PRESENT: return Verdict.LOCKED;
            case ABSENT: return Verdict.ALLOW;
            default: return Verdict.UNAVAILABLE;
        }
    }

    static Verdict checkPrivate(final Signals platform) {
        Verdict screen = checkScreen(platform);
        if (screen != Verdict.ALLOW) return screen;
        Probe[] root = {
            new Probe() { @Override public Observation get() { return platform.testKeys(); } },
            new Probe() { @Override public Observation get() { return platform.rootPaths(); } },
            new Probe() { @Override public Observation get() { return platform.rootPackages(); } },
            new Probe() { @Override public Observation get() { return platform.unsafeSystemProperties(); } }
        };
        boolean unknown = false;
        for (Probe probe : root) {
            Observation value = read(probe);
            if (value == Observation.PRESENT) return Verdict.INSECURE;
            if (value == Observation.UNAVAILABLE) unknown = true;
        }
        return unknown ? Verdict.UNAVAILABLE : checkScreen(platform);
    }
}
