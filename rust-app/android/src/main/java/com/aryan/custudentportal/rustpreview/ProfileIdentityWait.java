package com.aryan.custudentportal.rustpreview;

/** Monotonic, non-renewable readiness window. Waiting is never identity proof. */
final class ProfileIdentityWait {
    static final long MAX_MILLIS = 15_000L;
    private final long start;
    ProfileIdentityWait(long now) { start = now; }
    boolean active(long now) {
        return start >= 0 && now >= start && now - start < MAX_MILLIS;
    }
}
