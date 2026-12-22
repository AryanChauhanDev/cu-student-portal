package com.aryan.custudentportal.rustpreview;

import static com.aryan.custudentportal.rustpreview.DeviceAdmission.Observation;
import static com.aryan.custudentportal.rustpreview.DeviceAdmission.Verdict;

/** Injected policy checks; no device, package, filesystem or school data is queried. */
public final class DeviceAdmissionTest {
    private static int assertions;

    private static void check(boolean valid, String message) {
        assertions++;
        if (!valid) throw new AssertionError(message);
    }

    private static class Signals implements DeviceAdmission.Signals {
        Observation firstLock = Observation.ABSENT;
        Observation secondLock = Observation.ABSENT;
        final Observation[] root = {Observation.ABSENT, Observation.ABSENT, Observation.ABSENT, Observation.ABSENT};
        int lockCalls;
        int rootCalls;
        @Override public Observation deviceLocked() { return lockCalls++ == 0 ? firstLock : secondLock; }
        @Override public Observation testKeys() { rootCalls++; return root[0]; }
        @Override public Observation rootPaths() { rootCalls++; return root[1]; }
        @Override public Observation rootPackages() { rootCalls++; return root[2]; }
        @Override public Observation unsafeSystemProperties() { rootCalls++; return root[3]; }
    }

    public static void main(String[] args) {
        check(DeviceAdmission.checkPrivate(null) == Verdict.UNAVAILABLE, "missing platform: deny");
        Signals clear = new Signals();
        check(DeviceAdmission.checkPrivate(clear) == Verdict.ALLOW, "explicit unlocked and no legacy signal allows");
        check(clear.lockCalls == 2 && clear.rootCalls == 4, "finite probes and second lock check");
        Signals locked = new Signals();
        locked.firstLock = Observation.PRESENT;
        check(DeviceAdmission.checkPrivate(locked) == Verdict.LOCKED, "currently locked denies");
        check(locked.lockCalls == 1 && locked.rootCalls == 0, "locked never probes other signals");
        Signals unavailable = new Signals();
        unavailable.firstLock = Observation.UNAVAILABLE;
        check(DeviceAdmission.checkPrivate(unavailable) == Verdict.UNAVAILABLE, "unknown lock denies");
        check(unavailable.rootCalls == 0, "unknown lock never probes other signals");
        Signals locksDuringCheck = new Signals();
        locksDuringCheck.secondLock = Observation.PRESENT;
        check(DeviceAdmission.checkPrivate(locksDuringCheck) == Verdict.LOCKED, "screen locks during assessment");
        Signals stale = new Signals();
        stale.secondLock = Observation.UNAVAILABLE;
        check(DeviceAdmission.checkPrivate(stale) == Verdict.UNAVAILABLE, "screen state lost during check denies");
        for (int i = 0; i < 4; i++) {
            Signals flagged = new Signals();
            flagged.root[i] = Observation.PRESENT;
            check(DeviceAdmission.checkPrivate(flagged) == Verdict.INSECURE, "every legacy positive denies: " + i);
            check(flagged.rootCalls == i + 1 && flagged.lockCalls == 1, "definite root short-circuits: " + i);
            Signals unknown = new Signals();
            unknown.root[i] = Observation.UNAVAILABLE;
            check(DeviceAdmission.checkPrivate(unknown) == Verdict.UNAVAILABLE, "every unknown denies: " + i);
            check(unknown.rootCalls == 4 && unknown.lockCalls == 1, "unknown is finite: " + i);
        }
        Signals mixed = new Signals();
        mixed.root[0] = Observation.UNAVAILABLE;
        mixed.root[3] = Observation.PRESENT;
        check(DeviceAdmission.checkPrivate(mixed) == Verdict.INSECURE, "known insecurity remains known");
        Signals exception = new Signals() {
            @Override public Observation unsafeSystemProperties() {
                throw new UnsatisfiedLinkError("test only");
            }
        };
        check(DeviceAdmission.checkPrivate(exception) == Verdict.UNAVAILABLE, "missing NDK adapter denies");
        Signals denied = new Signals() {
            @Override public Observation deviceLocked() { throw new SecurityException("test only"); }
        };
        check(DeviceAdmission.checkScreen(denied) == Verdict.UNAVAILABLE, "unreadable Keyguard denies");
        Signals nullResponse = new Signals();
        nullResponse.root[0] = null;
        check(DeviceAdmission.checkPrivate(nullResponse) == Verdict.UNAVAILABLE, "null signal denies");
        check(DeviceAdmission.baselineBuildSignal("user", -1) == Observation.ABSENT, "documented public production build when private flags inaccessible");
        check(DeviceAdmission.baselineBuildSignal("user", 0) == Observation.ABSENT, "public production build with no positive legacy flag");
        check(DeviceAdmission.baselineBuildSignal("user", 1) == Observation.PRESENT, "known insecure legacy value still denies");
        check(DeviceAdmission.baselineBuildSignal("userdebug", -1) == Observation.PRESENT, "public userdebug denies without private reads");
        check(DeviceAdmission.baselineBuildSignal("eng", 0) == Observation.PRESENT, "public engineering build denies");
        check(DeviceAdmission.baselineBuildSignal(null, 0) == Observation.UNAVAILABLE, "missing public type denies even with legacy signal");
        check(DeviceAdmission.baselineBuildSignal("custom", -1) == Observation.UNAVAILABLE, "unknown public build type denies");
        check(DeviceAdmission.baselineBuildSignal(null, 1) == Observation.PRESENT, "positive unsafe value is decisive");
        check(DeviceAdmission.baselineBuildSignal("user", 7) == Observation.UNAVAILABLE, "invalid adapter status denies");
        System.out.println("DeviceAdmissionTest: " + assertions + " checks passed");
    }
}
