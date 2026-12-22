package com.aryan.custudentportal.rustpreview;

/** Local UI half of the one-use OS-verifier challenge and time-limited lease. */
final class OfflineUnlockGate {
    static final long MAX_LEASE_MILLIS = 60_000L;
    private static final long PROMPT_WINDOW_MILLIS = 45_000L;
    private static final long RESUME_WINDOW_MILLIS = 5_000L;

    private enum Phase { LOCKED, REQUESTING, PROMPTING, OS_VERIFIED, ACCEPTING, APP_PIN, OPEN }
    static final class Ticket {
        private Ticket() {}
    }

    enum Proof {
        ORDINARY(1), VERIFIED_STRONG_BIOMETRIC(2);
        final int nativeCode;
        Proof(int nativeCode) { this.nativeCode=nativeCode; }

        // Usable only for the API 30+ OS prompt explicitly configured to
        // BIOMETRIC_STRONG|DEVICE_CREDENTIAL. Untyped device success remains ordinary.
        static Proof fromStrongOrCredentialPrompt(int sdk,int reported,int biometricType) {
            return sdk>=30 && reported==biometricType ? VERIFIED_STRONG_BIOMETRIC : ORDINARY;
        }
    }

    static final class Claim {
        final long challenge;
        final Proof proof;
        private Claim(long challenge,Proof proof) { this.challenge=challenge; this.proof=proof; }
    }

    private Ticket current;
    private Phase phase = Phase.LOCKED;
    private long deadline;
    private long challenge;
    private Proof proof;

    private static long until(long now, long span) {
        return now >= 0 && span > 0 && now <= Long.MAX_VALUE - span ? now + span : -1;
    }

    private boolean fresh(Ticket attempt, long now) {
        return current != null && attempt == current && now >= 0 && now < deadline;
    }

    synchronized Ticket begin(long now) {
        if (phase != Phase.LOCKED && fresh(current, now)) return null;
        lock();
        long limit = until(now, PROMPT_WINDOW_MILLIS);
        if (limit < 0) return null;
        current = new Ticket();
        deadline = limit;
        phase = Phase.REQUESTING;
        return current;
    }

    synchronized boolean requesting(Ticket attempt, long now) {
        return phase == Phase.REQUESTING && fresh(attempt, now);
    }

    synchronized boolean promptReady(Ticket attempt, long issuedChallenge, long now) {
        if (!requesting(attempt, now) || issuedChallenge <= 0) return false;
        challenge = issuedChallenge;
        phase = Phase.PROMPTING;
        return true;
    }

    // The host invokes this only from BiometricPrompt success or the matching
    // system device-credential RESULT_OK. A button or WebView cannot call it.
    synchronized boolean osVerified(Ticket attempt, Proof reported, long now) {
        if (reported == null || phase != Phase.PROMPTING || !fresh(attempt, now)) return false;
        long limit = until(now, RESUME_WINDOW_MILLIS);
        if (limit < 0) return false;
        deadline = Math.min(deadline, limit);
        proof = reported;
        phase = Phase.OS_VERIFIED;
        return true;
    }

    synchronized boolean verified(Ticket attempt, long now) {
        return phase == Phase.OS_VERIFIED && fresh(attempt, now);
    }

    synchronized boolean promptPending(Ticket attempt, long now) {
        return (phase == Phase.PROMPTING || phase == Phase.OS_VERIFIED) && fresh(attempt, now);
    }

    synchronized Claim claim(Ticket attempt, boolean focused, long now) {
        if (!focused || !verified(attempt, now) || proof == null || challenge <= 0) return null;
        phase = Phase.ACCEPTING;
        Claim value = new Claim(challenge,proof);
        challenge = 0;
        proof = null;
        return value;
    }

    synchronized boolean accepting(Ticket attempt, long now) {
        return phase == Phase.ACCEPTING && fresh(attempt, now);
    }

    synchronized boolean beginAppPin(Ticket attempt, long now, long remaining) {
        if (!accepting(attempt,now) || remaining<=0 || remaining>MAX_LEASE_MILLIS) return false;
        long limit = until(now,remaining);
        if (limit<0) return false;
        deadline=limit;
        phase=Phase.APP_PIN;
        return true;
    }

    synchronized boolean appPinPending(Ticket attempt,long now) {
        return phase==Phase.APP_PIN && fresh(attempt,now);
    }

    synchronized boolean publish(Ticket attempt, boolean focused, long now, long measuredAt, long remaining) {
        if (!focused || !(accepting(attempt, now) || appPinPending(attempt,now)) || measuredAt > now || remaining > MAX_LEASE_MILLIS) return false;
        long expiry = until(measuredAt, remaining);
        if (expiry <= now) return false; // Includes zero, negative, or overflow.
        deadline = expiry;
        phase = Phase.OPEN;
        return true;
    }

    synchronized Ticket openTicket(long now) {
        return phase == Phase.OPEN && fresh(current, now) ? current : null;
    }

    synchronized boolean visible(Ticket attempt, long now) {
        return phase == Phase.OPEN && fresh(attempt, now);
    }

    synchronized long confine(Ticket attempt, long now, long measuredAt, long remaining) {
        if (!visible(attempt, now) || measuredAt > now || remaining > MAX_LEASE_MILLIS) return 0;
        long expiry = until(measuredAt, remaining);
        if (expiry <= now) return 0;
        deadline = Math.min(deadline, expiry); // Never extend a visible lease.
        return deadline - now;
    }

    synchronized boolean pauseForOwnPrompt(Ticket attempt, long now) {
        if (promptPending(attempt, now)) return true;
        lock();
        return false;
    }

    synchronized boolean currentlyLive(Ticket attempt,long now) { return fresh(attempt,now); }

    synchronized boolean current(Ticket attempt) {
        return current != null && attempt == current;
    }

    synchronized void lock() {
        current = null;
        phase = Phase.LOCKED;
        challenge = 0;
        proof = null;
        deadline = 0;
    }
}
