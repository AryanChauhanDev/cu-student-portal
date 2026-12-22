package com.aryan.custudentportal.rustpreview;

/** A process-local permission for exactly one foreground WebView. No cookies or student data. */
final class PortalPaneLease {
    private static PortalPaneLease active;
    private static Maintenance browserMaintenance;

    static final class Maintenance {
        private Maintenance() {}
        void release() {
            synchronized (PortalPaneLease.class) {
                if (browserMaintenance==this) browserMaintenance=null;
            }
        }
    }

    static synchronized Maintenance reserveMaintenance() {
        if (active!=null || browserMaintenance!=null) return null;
        browserMaintenance=new Maintenance();
        return browserMaintenance;
    }
    private static final long FIRST_LOGIN_MAX_MILLIS = 10 * 60_000L;
    private final long ownerHandle, expiry;
    private boolean revoked, firstSaveClaimed;

    private PortalPaneLease(long handle,long expiry) {
        this.ownerHandle=handle;
        this.expiry=expiry;
    }

    static synchronized PortalPaneLease acquire(long ownerHandle, long now, long remaining,
                                                boolean genuinelyUnbound) {
        if (active!=null || browserMaintenance!=null || now<0 || ownerHandle<0
                || (genuinelyUnbound != (ownerHandle==0))) return null;
        if (genuinelyUnbound) remaining = FIRST_LOGIN_MAX_MILLIS;
        else if (remaining<=0 || remaining>OfflineUnlockGate.MAX_LEASE_MILLIS) return null;
        if (now>Long.MAX_VALUE-remaining) return null;
        active=new PortalPaneLease(ownerHandle,now+remaining);
        return active;
    }

    boolean isFirst() { return ownerHandle==0; }

    long remaining(long now) {
        synchronized(PortalPaneLease.class) {
            return active==this && !revoked && now>=0 && now<expiry ? expiry-now : 0;
        }
    }

    // First-login grants allow exactly one accepted call; JNI independently verifies
    // that handle 0 is still unbound. Never turn a revoked grant into an unbound write.
    long claimSave(long now) {
        synchronized(PortalPaneLease.class) {
            if (remaining(now)==0 || (isFirst()&&firstSaveClaimed)) return -1;
            if (isFirst()) firstSaveClaimed=true;
            return ownerHandle;
        }
    }

    void revoke() {
        synchronized(PortalPaneLease.class) {
            revoked=true;
            if (active==this) active=null;
        }
    }
}
