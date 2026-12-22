package com.aryan.custudentportal.rustpreview;

/**
 * Ephemeral, per-official-pane authorization. This class keeps neither student
 * identity nor captured records. The lock orders navigation/cancellation and
 * the one-shot Save authorization, never the storage work itself. The Android
 * worker serializes native calls in order without blocking Activity callbacks.
 */
final class AttendanceReviewGate {
    private enum Phase { IDLE, READING, PREVIEWING, REVIEWED, CONFIRMING, WRITING, RESULT }
    private static final int MAX_OFFLINE_HTML_UNITS = 256 * 1024;

    interface NativeAccess {
        void invalidate(long session);
        void end(long session);
        String preview(long session, String wire, String origin, long generation);
        String confirm(long session, String wire, String origin, String noBackupDirectory, long generation);
    }

    static final class Ticket {
        private final Object pane;
        private final long session;
        private final long generation;
        private final String exactUrl;
        private final String origin;

        private Ticket(Object pane, long session, long generation, String exactUrl, String origin) {
            this.pane = pane;
            this.session = session;
            this.generation = generation;
            this.exactUrl = exactUrl;
            this.origin = origin;
        }
    }

    private final NativeAccess nativeAccess;
    private Object pane;
    private long session;
    private long generation;
    private String exactUrl;
    private boolean resumed;
    private boolean committedPage;
    private Phase phase = Phase.IDLE;
    private Ticket activeTicket;

    AttendanceReviewGate(NativeAccess nativeAccess) {
        this.nativeAccess = nativeAccess;
    }

    synchronized void open(Object view, long newSession, boolean foreground) {
        close();
        pane = view;
        session = newSession;
        resumed = foreground;
    }

    synchronized void started(Object view, String url) {
        if (pane != view) return;
        disarm();
        exactUrl = url;
        committedPage = false;
    }

    synchronized void visible(Object view, String url) {
        if (pane == view && OriginPolicy.portalOrigin(url) != null && url.equals(exactUrl)) {
            committedPage = true;
        }
    }

    synchronized boolean historyMoved(Object view, String url, boolean reload) {
        if (pane != view || url == null || (!reload && url.equals(exactUrl))) return false;
        String previousOrigin = OriginPolicy.portalOrigin(exactUrl);
        boolean stillReady = committedPage && !reload && previousOrigin != null
                && previousOrigin.equals(OriginPolicy.portalOrigin(url));
        disarm();
        exactUrl = url;
        committedPage = stillReady;
        return true;
    }

    synchronized void foreground(boolean foreground) {
        resumed = foreground;
        if (!foreground) disarm();
    }

    synchronized void cancel() {
        disarm();
    }

    synchronized void close() {
        if (session > 0) nativeAccess.end(session);
        session = 0;
        pane = null;
        exactUrl = null;
        resumed = false;
        committedPage = false;
        generation++;
        phase = Phase.IDLE;
        activeTicket = null;
    }

    private void disarm() {
        generation++;
        phase = Phase.IDLE;
        activeTicket = null;
        if (session > 0) nativeAccess.invalidate(session);
    }

    private boolean isDocument(Object view, String url) {
        return session > 0 && pane != null && pane == view && resumed && committedPage
                && OriginPolicy.portalOrigin(url) != null && url.equals(exactUrl);
    }

    private boolean isTicket(Ticket ticket, Object view, String url) {
        return ticket != null && ticket == activeTicket && ticket.pane == view && ticket.session == session
                && ticket.generation == generation && ticket.exactUrl.equals(url)
                && isDocument(view, url);
    }

    synchronized boolean canReview(Object view, String url) {
        return (phase == Phase.IDLE || phase == Phase.RESULT) && isDocument(view, url);
    }

    synchronized boolean canConfirm(Object view, String url) {
        return phase == Phase.REVIEWED && isDocument(view, url);
    }

    synchronized boolean hasPending() {
        return phase == Phase.READING || phase == Phase.PREVIEWING || phase == Phase.REVIEWED
                || phase == Phase.CONFIRMING || phase == Phase.WRITING;
    }

    synchronized boolean isWriting() {
        return phase == Phase.WRITING;
    }

    synchronized Ticket beginReview(Object view, String url) {
        if (!canReview(view, url)) return null;
        disarm();  // Every user review gets a fresh generation, even on the same page.
        phase = Phase.READING;
        activeTicket = new Ticket(view, session, generation, url, OriginPolicy.portalOrigin(url));
        return activeTicket;
    }

    synchronized boolean reading(Ticket ticket, Object view, String url) {
        return phase == Phase.READING && isTicket(ticket, view, url);
    }

    String preview(Ticket ticket, String wire) {
        synchronized (this) {
            if (ticket == null || phase != Phase.READING || !isTicket(ticket, ticket.pane, ticket.exactUrl)) return null;
            phase = Phase.PREVIEWING;
        }
        String html = nativeAccess.preview(ticket.session, wire, ticket.origin, ticket.generation);
        synchronized (this) {
            if (phase != Phase.PREVIEWING || !isTicket(ticket, ticket.pane, ticket.exactUrl)) return null;
            if (!safeHtmlSize(html)) {
                phase = Phase.IDLE;
                nativeAccess.invalidate(session);
                return null;
            }
            phase = Phase.REVIEWED;
            return html;
        }
    }

    synchronized boolean showPreview(Ticket ticket, Object view, String url) {
        return phase == Phase.REVIEWED && isTicket(ticket, view, url);
    }

    synchronized Ticket beginConfirm(Object view, String url) {
        if (!canConfirm(view, url)) return null;
        phase = Phase.CONFIRMING;
        activeTicket = new Ticket(view, session, generation, url, OriginPolicy.portalOrigin(url));
        return activeTicket;
    }

    synchronized boolean confirming(Ticket ticket, Object view, String url) {
        return phase == Phase.CONFIRMING && isTicket(ticket, view, url);
    }

    String confirm(Ticket ticket, String wire, String noBackupDirectory) {
        synchronized (this) {
            if (ticket == null || phase != Phase.CONFIRMING || !isTicket(ticket, ticket.pane, ticket.exactUrl)) return null;
            // Linearization point: a later navigation can't retroactively undo
            // a current explicit Save. It does prevent a stale receipt display.
            phase = Phase.WRITING;
        }
        String html = nativeAccess.confirm(ticket.session, wire, ticket.origin, noBackupDirectory, ticket.generation);
        synchronized (this) {
            if (phase != Phase.WRITING || !isTicket(ticket, ticket.pane, ticket.exactUrl)) return null;
            phase = Phase.RESULT;
            return safeHtmlSize(html) ? html : null;
        }
    }

    private static boolean safeHtmlSize(String html) {
        return html != null && !html.isEmpty() && html.length() <= MAX_OFFLINE_HTML_UNITS;
    }

    synchronized boolean showResult(Ticket ticket, Object view, String url) {
        return phase == Phase.RESULT && isTicket(ticket, view, url);
    }

    synchronized boolean sameDocument(Ticket ticket, Object view, String url) {
        return isTicket(ticket, view, url);
    }
}
