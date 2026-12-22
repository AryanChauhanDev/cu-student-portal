package com.aryan.custudentportal.rustpreview;

/** No data, URL, permission, or navigation decisions are owned by presentation feedback. */
final class UiFeedbackPolicy {
    private static final long MIN_GAP_MILLIS = 90;
    private long lastPlayed = -1;

    static boolean localActivation(boolean exactOwnedView, boolean mainFrame, boolean get,
                                   boolean gesture, boolean redirect) {
        return exactOwnedView && mainFrame && get && gesture && !redirect;
    }

    static boolean allowed(boolean optedIn, boolean foreground, boolean soundEffectsEnabled,
                           boolean normalRinger, boolean noInterruptionFilter, boolean streamAudible,
                           boolean touchExploration, boolean normalAudioMode) {
        return optedIn && foreground && soundEffectsEnabled && normalRinger && noInterruptionFilter
                && streamAudible && !touchExploration && normalAudioMode;
    }

    boolean spaced(long elapsed) {
        return elapsed >= 0 && (lastPlayed < 0
                || elapsed >= lastPlayed && elapsed - lastPlayed >= MIN_GAP_MILLIS);
    }

    void played(long elapsed) { lastPlayed = elapsed; }

    void reset() { lastPlayed = -1; }
}
