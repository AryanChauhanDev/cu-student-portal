package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.os.Handler;
import android.os.SystemClock;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.ValueCallback;
import android.webkit.WebView;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.net.URI;
import java.net.URISyntaxException;
import java.util.EnumSet;
import java.util.HashSet;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.RejectedExecutionException;
import org.json.JSONException;
import org.json.JSONObject;
import org.json.JSONTokener;

import com.aryan.custudentportal.rustpreview.OfficialSectionController.Document;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Read;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Section;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Step;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Task;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Ticket;

/** Foreground official sign-in, bounded identity recovery and verified local sync. */
final class PortalSections {
    enum Presentation { SIGN_IN, CHECKING, COLLECTING, CONFIRMING, SAVING, BLOCKED }

    interface Host {
        void syncPresentation(Presentation state, String message);
        boolean active(WebView pane);
        PortalPaneLease grant(WebView pane);
        boolean finishSectionSave(WebView pane, PortalPaneLease grant,
                                  boolean afterVerifiedLogin, boolean confirmed);
        void beforeSectionFlow();
        DeviceAdmission.Verdict checkPrivate();
        DeviceAdmission.Verdict checkScreen();
        String privatePath();
        void showOfflineReview(String safeHtml);
        void clearOfflineReview();
    }

    interface NativeAccess {
        long open();
        void end(long session);
        void invalidate(long session);
        String review(long session, String key, String wire, String origin, long epoch);
        String commit(long session, String key, String wire, String origin, String root, long epoch,long offlineHandle);
        boolean beginAuto(long session, String origin);
        boolean beginAutoFromIdentity(long session, String origin, String wire, String root, long epoch);
        String profileBootstrapLink(long session, String wire, String origin, String currentPath, long epoch);
        boolean beginAutoFromProfile(long session, String origin, String wire, String root, String profilePath, long epoch);
        int autoStageAt(long session, String key, String wire, String origin, String currentPath, String root, long epoch);
        String approveLinkAt(long session, String key, String wire, String origin, String currentPath, String root, long epoch);
        String profileReturnPath(long session, String origin, String currentPath, long epoch);
        boolean verifyProfileReturn(long session, String wire, String origin, String currentPath, long epoch);
        int autoStage(long session, String key, String wire, String origin, String root, long epoch);
        String approveLink(long session, String key, String wire, String origin, String path, String root, long epoch);
        String summary(long session);
        boolean autoSaveIdentityMatches(long session, String wire, String origin, long epoch);
        String commitAuto(long session, String wire, String origin, String root, long epoch,long offlineHandle);
    }

    private static final String[] LABELS = {
        "Profile", "Attendance", "Timetable", "Marks", "Syllabus", "Results",
        "Date sheet", "Notices", "Messages", "Fees", "Leaves", "Hostel & mess"
    };
    private static final int MAX_WIRE = 256 * 1024;
    private static final int MAX_HTML = 512 * 1024;
    private static final long FLOW_MILLIS = 5 * 60 * 1000L;
    private static final long NAVIGATION_TIMEOUT_MILLIS = 12_000L;
    private static final long READ_SETTLE_MILLIS = 350L;
    private static final int MAX_IDENTITY_RECHECKS = 4;
    private static final int MAX_IDENTITY_WIRE = 1024;
    private static final long IDENTITY_RECHECK_MILLIS = 500L;
    private static final long LOGIN_RECHECK_MILLIS = 2_500L;
    private static final long LOGIN_RECHECK_WINDOW_MILLIS = 10 * 60_000L;
    private final Activity activity;
    private final Handler ui;
    private final ExecutorService worker;
    private final Host host;
    private final NativeAccess backend;
    private final HashSet<Long> handles = new HashSet<>();

    private WebView pane;
    private String asset;
    private String committedUrl;
    private String plannedGet;
    private long documentEpoch;
    private long startSerial;
    private boolean starting;
    private boolean retired;
    private boolean overlayShown;
    private boolean loginPreviewArmed;
    private long loginRecheckDeadline;
    private Document loginProbeDocument;
    private PortalPaneLease loginProbeGrant;
    private ProfileIdentityWait profileIdentityWait;
    private Document presentationProbeDocument;
    private PortalPaneLease presentationProbeGrant;
    private ProfileIdentityWait presentationWait;
    private Presentation presentation = Presentation.SIGN_IN;
    private boolean profileBootstrapAttempted;
    private ProfileBootstrap profileBootstrap;
    private Document profileIdentityAnchor;
    private Flow flow;

    private int chosen=Section.ATTENDANCE.ordinal();
    private TextView selector;
    private Button previousSection,nextSection;
    private Button manual;
    private Button auto;
    private Button save;
    private Button cancel;
    private TextView progress;

    PortalSections(Activity activity, Handler ui, ExecutorService worker, Host host, NativeAccess backend) {
        this.activity = activity;
        this.ui = ui;
        this.worker = worker;
        this.host = host;
        this.backend = backend;
    }

    void attach(WebView view, String packagedAsset) {
        close();
        pane = view;
        asset = packagedAsset;
        // Only called when the user opens CUIMS through native Login or Sync.
        // One foreground handoff per visit. No background collection or rearm.
        if (packagedAsset != null) armLoginPreview();
    }

    View controls() {
        LinearLayout panel = new LinearLayout(activity);
        panel.setOrientation(LinearLayout.VERTICAL);
        LinearLayout choice=new LinearLayout(activity);
        choice.setGravity(android.view.Gravity.CENTER_VERTICAL);
        choice.setPadding(0,UiChrome.dp(activity,5),0,UiChrome.dp(activity,4));
        previousSection=sectionArrow(choice,"‹","Previous section",-1);
        selector=new TextView(activity);
        selector.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        selector.setGravity(android.view.Gravity.CENTER);
        UiChrome.text(selector, UiChrome.dialogDark(activity), false);
        choice.addView(selector,new LinearLayout.LayoutParams(0,ViewGroup.LayoutParams.WRAP_CONTENT,1));
        nextSection=sectionArrow(choice,"›","Next section",1);
        panel.addView(choice,new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,ViewGroup.LayoutParams.WRAP_CONTENT));
        chooseSection(0);
        LinearLayout row = new LinearLayout(activity);
        manual = button(row, "Review section", new Runnable() {
            @Override public void run() { begin(false); }
        });
        auto = button(row, "Sync now", new Runnable() {
            @Override public void run() { syncFromButton(); }
        });
        save = button(row, "Save reviewed rows", new Runnable() {
            @Override public void run() { save(); }
        });
        cancel = button(row, "Cancel review", new Runnable() {
            @Override public void run() {
                disarmLoginPreview();
                cancel("Sync or review closed. Closing it does not undo a save already accepted.");
            }
        });
        panel.addView(row, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        progress = new TextView(activity);
        progress.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        UiChrome.text(progress, UiChrome.dialogDark(activity), false);
        progress.setPadding(UiChrome.dp(activity, 4), UiChrome.dp(activity, 4), UiChrome.dp(activity, 4), 0);
        panel.addView(progress, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        refresh("After you sign in, this app checks and saves supported records for your verified account. It never submits CUIMS forms.");
        return panel;
    }

    // In-pane selector: a dialog/PopupWindow would transfer focus and correctly
    // close the protected official browser. No window-focus exception is needed.
    private void chooseSection(int change) {
        if (selector==null || flow!=null || starting) return;
        chosen=(chosen+change+LABELS.length)%LABELS.length;
        selector.setText(LABELS[chosen]+" ("+(chosen+1)+"/"+LABELS.length+")");
    }

    private Button sectionArrow(LinearLayout row,String glyph,String label,int delta) {
        Button button=new Button(activity);
        button.setText(glyph);
        button.setContentDescription(label);
        UiChrome.button(button,UiChrome.dialogDark(activity),false);
        button.setTextSize(android.util.TypedValue.COMPLEX_UNIT_SP,22);
        button.setSoundEffectsEnabled(false);
        button.setOnClickListener(v -> chooseSection(delta));
        LinearLayout.LayoutParams slot=new LinearLayout.LayoutParams(
                UiChrome.dp(activity,48),ViewGroup.LayoutParams.WRAP_CONTENT);
        slot.setMarginStart(UiChrome.dp(activity,3));
        slot.setMarginEnd(UiChrome.dp(activity,3));
        row.addView(button,slot);
        return button;
    }

    private Button button(LinearLayout group, String label, final Runnable clicked) {
        Button button = new Button(activity);
        button.setText(label);
        UiChrome.button(button, UiChrome.dialogDark(activity), "Save reviewed rows".equals(label));
        button.setSoundEffectsEnabled(false);
        button.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View view) { clicked.run(); }
        });
        group.addView(button, UiChrome.actionSlot(group));
        return button;
    }

    private void present(Presentation state, String message) {
        presentation = state;
        refresh(message);
    }

    private void refresh(String message) {
        host.syncPresentation(presentation, message);
        if (progress == null) return;
        boolean available = currentDocument() != null && asset != null;
        boolean idle = flow == null && !starting && profileBootstrap == null;
        boolean canSave = flow != null && flow.reviewReady && !flow.saveRequested && overlayShown && available;
        previousSection.setEnabled(idle);
        nextSection.setEnabled(idle);
        manual.setEnabled(available && idle);
        auto.setEnabled(available && idle);
        save.setVisibility(canSave ? View.VISIBLE : View.GONE);
        save.setEnabled(canSave);
        save.setText(flow != null && flow.auto ? "Save collected records" : "Save reviewed rows");
        cancel.setText(loginPreviewArmed || flow != null && flow.autoCommit ? "Cancel sync" : "Cancel review");
        cancel.setVisibility(!idle || overlayShown || loginPreviewArmed ? View.VISIBLE : View.GONE);
        if (message != null) progress.setText(message);
    }

    private Document currentDocument() {
        if (pane == null || committedUrl == null || !committedUrl.equals(pane.getUrl())) return null;
        return Document.committed(pane, documentEpoch, committedUrl, host.active(pane));
    }

    private static String canonicalPath(String url) {
        try {
            String path = new URI(url).getRawPath();
            return path == null || path.isEmpty() ? "/" : path;
        } catch (URISyntaxException invalid) {
            return null;
        }
    }

    void navigationStarted(WebView view, String url) {
        if (view != pane) return;
        committedUrl = null;
        documentEpoch++;
        profileIdentityWait = null;
        loginProbeGrant = null;
        if (authenticationLocation(url)) present(Presentation.SIGN_IN, "Complete sign-in on the official CUIMS page.");
        else if (OriginPolicy.portalPage(url)) present(Presentation.CHECKING, "Checking the official CUIMS page. Nothing has been saved.");
        if (profileBootstrap != null) {
            if (profileBootstrap.waiting && url != null && url.equals(profileBootstrap.targetUrl)) {
                refresh("Opening the visible CUIMS Profile to verify your account. Nothing has been saved.");
            } else if (authenticationLocation(url)) {
                stopForSignIn("CUIMS needs sign-in again. Nothing was saved.");
            } else {
                failProfileBootstrap("CUIMS changed to an unexpected page. Nothing was saved.");
            }
            return;
        }
        if (plannedGet == null || !plannedGet.equals(url)) {
            cancel(null);
            if (authenticationLocation(url)) present(Presentation.SIGN_IN, "Complete sign-in on the official CUIMS page.");
            else if (OriginPolicy.portalPage(url)) present(Presentation.CHECKING, "Checking the signed-in account. Nothing has been saved.");
        }
        else refresh("Opening a verified visible academic link. Nothing has been saved.");
    }

    void visible(WebView view, String url) {
        if (view != pane || url == null || !url.equals(view.getUrl()) || !OriginPolicy.portalPage(url)) return;
        committedUrl = url;
        if (documentEpoch <= 0) documentEpoch = 1;
        if (profileBootstrap != null) {
            ProfileBootstrap pending = profileBootstrap;
            if (!pending.waiting || !url.equals(pending.targetUrl)
                    || documentEpoch <= pending.document.epoch
                    || host.grant(pane) != pending.grant
                    || pending.grant.remaining(SystemClock.elapsedRealtime()) <= 0
                    || host.checkScreen() != DeviceAdmission.Verdict.ALLOW) {
                failProfileBootstrap("The CUIMS Profile page could not be verified. Nothing was saved.");
                return;
            }
            profileBootstrap = null;
            profileIdentityAnchor = currentDocument();
            loginProbeDocument = null;
            refresh("Checking the student identity on the CUIMS Profile. Nothing has been saved.");
            queueLoginPreview();
            return;
        }
        if (plannedGet != null) {
            String expected = plannedGet;
            plannedGet = null;
            Flow current = flow;
            if (current == null || !url.equals(expected)) {
                cancel("Auto preview stopped at an unexpected page. Nothing was saved.");
                return;
            }
            Step next = current.controller.didCommitGet(currentDocument());
            if (next == null) cancel("Could not confirm a new official page. Nothing was saved.");
            else takeStep(current, next);
        } else {
            refresh(null);
            queueLoginPreview();
            queueStoppedSignInProbe();
        }
    }

    void finished(WebView view, String url) {
        // Not a synthetic commit: only reconsider the same already committed
        // page if an earlier callback could not start its read-only probe.
        if (view == pane && url != null && url.equals(committedUrl) && url.equals(view.getUrl())) {
            queueLoginPreview();
        }
    }

    void historyMoved(WebView view, String url, boolean reload) {
        if (view != pane || url == null || (url.equals(committedUrl) && !reload)) return;
        if (profileBootstrap != null) {
            if (profileBootstrap.waiting && url.equals(profileBootstrap.targetUrl) && !reload) return;
            failProfileBootstrap("The official page changed during Profile verification. Nothing was saved.");
            return;
        }
        if (plannedGet != null && plannedGet.equals(url)) return; // Wait for onPageCommitVisible.
        boolean sameDocument = !reload && committedUrl != null
                && OriginPolicy.portalOrigin(url) != null
                && OriginPolicy.portalOrigin(url).equals(OriginPolicy.portalOrigin(committedUrl));
        documentEpoch++;
        committedUrl = sameDocument ? url : null;
        cancel("The visible page changed. Start a fresh section review.");
        if (sameDocument) {
            present(Presentation.CHECKING, "Checking the changed official page. Previous sync was stopped.");
            queueLoginPreview();
            queueStoppedSignInProbe();
        }
    }

    void pause() {
        disarmLoginPreview();
        cancel("Section review ended when the app left the foreground.");
    }

    void resume() {
        refresh(null);
        queueLoginPreview();
    }

    void close() {
        disarmLoginPreview();
        cancel(null);
        pane = null; asset = null; committedUrl = null; documentEpoch = 0;
        selector = null; manual = null; auto = null; save = null; cancel = null; progress = null;
    }

    void destroy() {
        close();
        Long[] orphaned;
        synchronized (handles) {
            retired = true;
            orphaned = handles.toArray(new Long[0]);
            handles.clear();
        }
        for (final long handle : orphaned) submit(new Runnable() {
            @Override public void run() { backend.end(handle); }
        });
    }

    private void cancel(String message) {
        startSerial++;
        starting = false;
        plannedGet = null;
        profileBootstrap = null;
        profileIdentityAnchor = null;
        profileIdentityWait = null;
        loginProbeGrant = null;
        presentationProbeDocument = null;
        presentationProbeGrant = null;
        presentationWait = null;
        Flow previous = flow;
        flow = null;
        if (previous != null) {
            previous.disarm();
            previous.controller.cancel();
            end(previous.handle);
        }
        if (overlayShown) {
            overlayShown = false;
            host.clearOfflineReview();
        }
        if (message != null) presentation = Presentation.BLOCKED;
        refresh(message);
    }

    boolean hasActiveReview() { return starting || flow != null || overlayShown || profileBootstrap != null; }

    void stopForOtherReview() {
        disarmLoginPreview();
        cancel("Section review closed. Closing does not undo any Save already accepted.");
    }

    void syncFromButton() {
        final Document doc = currentDocument();
        if (doc == null || asset == null || flow != null || starting || profileBootstrap != null || host.grant(pane) == null
                || host.checkScreen() != DeviceAdmission.Verdict.ALLOW) return;
        // This foreground user gesture authorizes one new verified Sync, never
        // a bare read-only preview. Earlier callbacks are no longer current.
        armLoginPreview();
        present(Presentation.CHECKING, "Checking the current CUIMS student account before sync.");
        queueLoginPreview();
    }

    private void armLoginPreview() {
        loginPreviewArmed = true;
        profileBootstrapAttempted = false;
        profileBootstrap = null;
        profileIdentityAnchor = null;
        loginRecheckDeadline = SystemClock.elapsedRealtime() + LOGIN_RECHECK_WINDOW_MILLIS;
        loginProbeDocument = null;
        loginProbeGrant = null;
        profileIdentityWait = null;
    }

    private void disarmLoginPreview() {
        loginPreviewArmed = false;
        profileBootstrap = null;
        loginRecheckDeadline = 0;
        loginProbeDocument = null;
        loginProbeGrant = null;
        profileIdentityWait = null;
    }

    private void queueLoginPreview() {
        final Document doc = currentDocument();
        if (!loginPreviewArmed || doc == null || flow != null || starting || profileBootstrap != null || doc.same(loginProbeDocument)) return;
        final PortalPaneLease grant = host.grant(pane);
        final long now = SystemClock.elapsedRealtime();
        if (grant == null || grant.remaining(now) <= 0 || now >= loginRecheckDeadline) return;
        loginProbeDocument = doc;
        loginProbeGrant = grant;
        if (doc.isPlainGet() && OfficialSectionController.selectsProfileProtocol(canonicalPath(committedUrl))) {
            // This anchor permits waiting only; it does not establish an account.
            profileIdentityAnchor = doc;
            final ProfileIdentityWait wait = new ProfileIdentityWait(now);
            profileIdentityWait = wait;
            present(Presentation.CHECKING, "Waiting for the official Profile to finish loading. Nothing has been saved.");
            ui.postDelayed(() -> {
                if (profileIdentityWait == wait && loginProbeIsCurrent(doc) && !wait.active(SystemClock.elapsedRealtime())) {
                    failProfileBootstrap("CUIMS Profile did not finish exposing a verifiable identity. Nothing was saved.");
                }
            }, ProfileIdentityWait.MAX_MILLIS);
        }
        ui.postDelayed(() -> probeLogin(doc, 0), READ_SETTLE_MILLIS);
    }

    private boolean loginProbeIsCurrent(Document doc) {
        return loginPreviewArmed && !starting && flow == null && profileBootstrap == null && doc == loginProbeDocument
                && doc.same(currentDocument()) && loginProbeGrant != null && host.grant(pane) == loginProbeGrant
                && loginProbeGrant.remaining(SystemClock.elapsedRealtime()) > 0
                && SystemClock.elapsedRealtime() < loginRecheckDeadline
                && host.checkScreen() == DeviceAdmission.Verdict.ALLOW;
    }

    private void probeLogin(final Document doc, final int rechecks) {
        if (!loginProbeIsCurrent(doc)) return;
        if (profileIdentityWait != null && !profileIdentityWait.active(SystemClock.elapsedRealtime())) {
            failProfileBootstrap("CUIMS Profile identity verification timed out. Nothing was saved.");
            return;
        }
        pane.evaluateJavascript(expression("identity", null, doc.origin), wire -> {
            if (!loginProbeIsCurrent(doc)) return;
            if (profileIdentityWait != null && !profileIdentityWait.active(SystemClock.elapsedRealtime())) {
                failProfileBootstrap("CUIMS Profile identity verification timed out. Nothing was saved.");
                return;
            }
            JSONObject parsed = smallWireObject(wire);
            if (parsed == null) {
                failProfileBootstrap("The official identity response could not be verified. Nothing was saved.");
                return;
            }
            if (positiveIdentity(parsed, doc.origin)) {
                // This shape only selects the worker preflight. Native must
                // parse it, match any existing account, and seed this run's
                // identity before any collection or navigation can begin.
                begin(true, wire);
            } else if (pendingIdentity(parsed) && profileIdentityWait != null) {
                ui.postDelayed(() -> probeLogin(doc, rechecks + 1), IDENTITY_RECHECK_MILLIS);
            } else if (pendingIdentity(parsed) && rechecks < MAX_IDENTITY_RECHECKS) {
                ui.postDelayed(() -> probeLogin(doc, rechecks + 1), IDENTITY_RECHECK_MILLIS);
            } else if (missingIdentity(wire)) {
                startProfileBootstrap(doc);
            } else if (pendingIdentity(parsed)) {
                failProfileBootstrap("CUIMS has not finished loading a verifiable student identity. Nothing was saved.");
            } else if (Boolean.FALSE.equals(parsed.opt("ok")) && "sign_in".equals(parsed.opt("error"))) {
                if (profileIdentityAnchor != null) {
                    stopForSignIn("CUIMS needs sign-in again. Nothing was saved.");
                    return;
                }
                present(Presentation.SIGN_IN, "Complete sign-in on CUIMS. Sync starts after account verification.");
                // CUIMS may change an authenticated dashboard in place:
                // the fixed identity classifier never reads credential values,
                // submits a form or requests the network. Continue to wait on
                // the same committed foreground document only for this window.
                if (loginRecheckDeadline - SystemClock.elapsedRealtime() >= LOGIN_RECHECK_MILLIS) {
                    refresh("Complete sign-in on CUIMS. Sync starts after the app verifies your student account.");
                    ui.postDelayed(() -> {
                        if (SystemClock.elapsedRealtime() <= loginRecheckDeadline) probeLogin(doc, 0);
                    }, LOGIN_RECHECK_MILLIS);
                } else {
                    refresh("The protected sign-in window has ended. Return to the app to start a fresh sign-in.");
                }
            } else if (Boolean.FALSE.equals(parsed.opt("ok")) && "ambiguous_student_uid".equals(parsed.opt("error"))) {
                failProfileBootstrap("CUIMS showed conflicting student IDs. Nothing was saved.");
            } else {
                failProfileBootstrap("CUIMS account identity could not be verified. Nothing was saved.");
            }
        });
    }

    // A stopped sync may have been redirected to a login page with an
    // unfamiliar pathname. This read-only presentation probe can only reveal
    // official sign-in; it cannot establish identity, navigate, stage or save.
    private void queueStoppedSignInProbe() {
        final Document doc = currentDocument();
        final PortalPaneLease grant = host.grant(pane);
        if (loginPreviewArmed || flow != null || starting || profileBootstrap != null
                || presentation != Presentation.CHECKING || doc == null || asset == null
                || grant == null || doc.same(presentationProbeDocument)) return;
        presentationProbeDocument = doc;
        presentationProbeGrant = grant;
        final ProfileIdentityWait wait = new ProfileIdentityWait(SystemClock.elapsedRealtime());
        presentationWait = wait;
        ui.postDelayed(() -> {
            if (stoppedProbeCurrent(doc, grant, wait) && !wait.active(SystemClock.elapsedRealtime())) {
                presentationWait = null;
                present(Presentation.BLOCKED, "The changed CUIMS page could not be confirmed. Sync stopped without another save.");
            }
        }, ProfileIdentityWait.MAX_MILLIS);
        ui.postDelayed(() -> probeStoppedSignIn(doc, grant, wait), READ_SETTLE_MILLIS);
    }

    private boolean stoppedProbeCurrent(Document doc, PortalPaneLease grant, ProfileIdentityWait wait) {
        return presentationWait == wait && presentationProbeDocument == doc && presentationProbeGrant == grant
                && !loginPreviewArmed && flow == null && !starting && profileBootstrap == null
                && doc.same(currentDocument()) && host.grant(pane) == grant
                && grant.remaining(SystemClock.elapsedRealtime()) > 0
                && host.checkScreen() == DeviceAdmission.Verdict.ALLOW;
    }

    private void probeStoppedSignIn(Document doc, PortalPaneLease grant, ProfileIdentityWait wait) {
        if (!stoppedProbeCurrent(doc, grant, wait) || !wait.active(SystemClock.elapsedRealtime())) return;
        pane.evaluateJavascript(expression("identity", null, doc.origin), wire -> {
            if (!stoppedProbeCurrent(doc, grant, wait) || !wait.active(SystemClock.elapsedRealtime())) return;
            JSONObject parsed = smallWireObject(wire);
            if (isSignIn(parsed)) {
                presentationWait = null;
                present(Presentation.SIGN_IN, "CUIMS needs sign-in again. Previous sync was stopped without another save.");
            } else if (pendingIdentity(parsed)) {
                ui.postDelayed(() -> probeStoppedSignIn(doc, grant, wait), IDENTITY_RECHECK_MILLIS);
            } else {
                presentationWait = null;
                present(Presentation.BLOCKED, "CUIMS changed page during sync. Previous sync was stopped without another save.");
            }
        });
    }

    private void stopForSignIn(String message) {
        disarmLoginPreview();
        cancel(null);
        present(Presentation.SIGN_IN, message);
    }

    // Presentation only. Authentication remains on the official WebView; no
    // field values, cookies or credentials are inspected here.
    static boolean authenticationLocation(String url) {
        if (!OriginPolicy.portalPage(url)) return false;
        String path = canonicalPath(url);
        if (path == null) return false;
        path = path.toLowerCase(java.util.Locale.ROOT);
        return "/".equals(path) || path.contains("login") || path.contains("sign-in")
                || path.contains("signin") || path.contains("captcha") || path.contains("password")
                || path.contains("authentication");
    }

    /** Navigation proof is deliberately not an identity proof. It cannot stage,
     * bind or save a row; the newly committed Profile must pass a fresh identity
     * read and the existing native account gate before auto collection starts. */
    private void startProfileBootstrap(final Document doc) {
        if (!loginProbeIsCurrent(doc)) return;
        if (profileBootstrapAttempted) {
            failProfileBootstrap("CUIMS did not expose a verifiable student identity on its Profile. Nothing was saved.");
            return;
        }
        final PortalPaneLease grant = host.grant(pane);
        if (grant == null || grant.remaining(SystemClock.elapsedRealtime()) <= 0) return;
        // One attempt for this user-opened foreground pane, consumed before JS.
        // Navigation callbacks, delayed frames and a UID-less Profile cannot loop.
        profileBootstrapAttempted = true;
        final ProfileBootstrap attempt = new ProfileBootstrap(doc, grant);
        profileBootstrap = attempt;
        present(Presentation.CHECKING, "Looking for the visible CUIMS Profile to verify your account. Nothing has been saved.");
        ui.postDelayed(() -> {
            if (profileBootstrap == attempt) {
                failProfileBootstrap("CUIMS Profile verification timed out. Nothing was saved.");
            }
        }, NAVIGATION_TIMEOUT_MILLIS);
        readProfileBootstrap(attempt, 0);
    }

    private void readProfileBootstrap(final ProfileBootstrap attempt, final int rechecks) {
        if (!profileBootstrapIsCurrent(attempt)) return;
        final Document doc = attempt.document;
        pane.evaluateJavascript(expression("profile-bootstrap-link", "profile", doc.origin), wire -> {
            if (!profileBootstrapIsCurrent(attempt)) return;
            final JSONObject route = smallWireObject(wire);
            if (!positiveProfileRoute(route, doc.origin)) {
                if (isSignIn(route)) {
                    stopForSignIn("CUIMS needs sign-in again. Nothing was saved.");
                    return;
                }
                if (pendingProfileRoute(route) && rechecks < MAX_IDENTITY_RECHECKS) {
                    // Dynamic menu hydration may trail the dashboard commit.
                    // Retry only read-only unavailable/not-ready observations
                    // on this same document and grant, never navigation or auth.
                    ui.postDelayed(() -> readProfileBootstrap(attempt, rechecks + 1), IDENTITY_RECHECK_MILLIS);
                    return;
                }
                failProfileBootstrap("CUIMS did not expose a verifiable student identity or a safe Profile link. Nothing was saved.");
                return;
            }
            final String path = canonicalPath(committedUrl);
            submit(() -> {
                String approved = null;
                if (path != null && host.checkPrivate() == DeviceAdmission.Verdict.ALLOW) {
                    long handle = backend.open();
                    if (handle > 0) {
                        if (remember(handle)) {
                            try {
                                approved = backend.profileBootstrapLink(handle, wire, doc.origin, path, doc.epoch);
                            } finally {
                                end(handle);
                            }
                        } else {
                            backend.end(handle);
                        }
                    }
                }
                final String nativePath = approved;
                ui.post(() -> {
                    if (!profileBootstrapIsCurrent(attempt)) return;
                    final String target = safeProfileGet(doc.origin, nativePath, committedUrl);
                    if (target == null) {
                        failProfileBootstrap("CUIMS Profile navigation could not be verified. Nothing was saved.");
                        return;
                    }
                    // Re-read the exact fixed proof after worker validation. A
                    // changed/hidden link, sign-in DOM or foreign account page is
                    // not navigated based on an earlier callback.
                    pane.evaluateJavascript(expression("profile-bootstrap-link", "profile", doc.origin), fresh -> {
                        if (!profileBootstrapIsCurrent(attempt)) return;
                        if (isSignIn(smallWireObject(fresh))) {
                            stopForSignIn("CUIMS needs sign-in again. Nothing was saved.");
                            return;
                        }
                        if (!wire.equals(fresh)) {
                            failProfileBootstrap("The visible CUIMS Profile link changed. Nothing was saved.");
                            return;
                        }
                        attempt.targetUrl = target;
                        attempt.waiting = true;
                        pane.loadUrl(target);
                    });
                });
            });
        });
    }

    private boolean profileBootstrapIsCurrent(ProfileBootstrap attempt) {
        return profileBootstrap == attempt && !attempt.waiting && loginPreviewArmed
                && !starting && flow == null && attempt.document.same(currentDocument())
                && host.grant(pane) == attempt.grant
                && attempt.grant.remaining(SystemClock.elapsedRealtime()) > 0
                && host.checkScreen() == DeviceAdmission.Verdict.ALLOW;
    }

    private void failProfileBootstrap(String message) {
        disarmLoginPreview();
        cancel(message);
    }

    private static boolean pendingProfileRoute(JSONObject wire) {
        return wire != null && wire.length() == 2 && Boolean.FALSE.equals(wire.opt("ok"))
                && ("section_unavailable".equals(wire.opt("error")) || "not_ready".equals(wire.opt("error")));
    }

    private static boolean positiveProfileRoute(JSONObject wire, String origin) {
        return wire != null && wire.length() == 4 && Boolean.TRUE.equals(wire.opt("ok"))
                && origin.equals(wire.opt("origin")) && "profile".equals(wire.opt("section"))
                && wire.opt("path") instanceof String;
    }

    private static String safeProfileGet(String origin, String path, String currentUrl) {
        if (path == null || !path.startsWith("/") || path.startsWith("//") || path.length() > 256) return null;
        try {
            URI parsed = new URI(path);
            if (parsed.isAbsolute() || parsed.getRawAuthority() != null || parsed.getRawQuery() != null
                    || parsed.getRawFragment() != null || !path.equals(parsed.getRawPath())) return null;
            String target = origin + path;
            return !target.equals(currentUrl) && origin.equals(OriginPolicy.portalOrigin(target)) ? target : null;
        } catch (URISyntaxException invalid) {
            return null;
        }
    }

    private static final class ProfileBootstrap {
        final Document document;
        final PortalPaneLease grant;
        String targetUrl;
        boolean waiting;
        ProfileBootstrap(Document document, PortalPaneLease grant) {
            this.document = document;
            this.grant = grant;
        }
    }

    private static JSONObject smallWireObject(String wire) {
        if (wire == null || wire.length() < 2 || wire.length() > MAX_IDENTITY_WIRE
                || wire.charAt(0) != '"' || wire.charAt(wire.length() - 1) != '"') return null;
        try {
            Object inside = new JSONTokener(wire).nextValue();
            return inside instanceof String ? new JSONObject((String) inside) : null;
        } catch (JSONException invalid) {
            return null;
        }
    }

    private static boolean positiveIdentity(JSONObject wire, String origin) {
        return wire != null && wire.length() == 3 && Boolean.TRUE.equals(wire.opt("ok"))
                && wire.opt("studentUid") instanceof String && origin.equals(wire.opt("origin"));
    }

    private static boolean pendingIdentity(JSONObject wire) {
        return wire != null && wire.length() == 2 && Boolean.FALSE.equals(wire.opt("ok"))
                && ("missing_student_uid".equals(wire.opt("error")) || "not_ready".equals(wire.opt("error")));
    }

    private static boolean missingIdentity(String wire) {
        final JSONObject parsed = smallWireObject(wire);
        return pendingIdentity(parsed) && "missing_student_uid".equals(parsed.opt("error"));
    }

    private void begin(boolean automatic) { begin(automatic, null); }

    private void begin(final boolean automatic, final String visibleIdentity) {
        final Document doc = currentDocument();
        final WebView expected = pane;
        final PortalPaneLease grant=host.grant(expected);
        if (grant==null || doc == null || asset == null || flow != null || starting || profileBootstrap != null) return;
        final boolean autoCommit = visibleIdentity != null;
        final String observedPath = canonicalPath(committedUrl);
        // This only selects the native Profile protocol. Native independently
        // checks the exact current path, fresh UID and any existing app owner.
        final boolean profileChain = autoCommit && ((profileIdentityAnchor != null && profileIdentityAnchor.same(doc))
                || doc.isPlainGet() && OfficialSectionController.selectsProfileProtocol(observedPath));
        final String profilePath = profileChain ? observedPath : null;
        final Document probe = loginProbeDocument;
        if (autoCommit && (probe == null || !probe.same(doc) || !loginProbeIsCurrent(probe))) return;
        disarmLoginPreview();
        final String root = autoCommit ? host.privatePath() : null;
        final int picked = chosen;
        if (picked < 0 || picked >= Section.values().length) return;
        final Section target = Section.values()[picked];
        host.beforeSectionFlow();
        starting = true;
        final long serial = ++startSerial;
        present(Presentation.CHECKING, autoCommit ? "Checking the signed-in student account before sync."
                : automatic ? "Checking up to 12 sections; this preview does not save records."
                : "Checking the visible " + LABELS[target.ordinal()] + " page.");
        submit(new Runnable() {
            @Override public void run() {
                DeviceAdmission.Verdict admitted = host.checkPrivate();
                long id = admitted == DeviceAdmission.Verdict.ALLOW ? backend.open() : 0;
                if (id > 0 && !remember(id)) {
                    backend.end(id);
                    id = 0;
                }
                final long handle = id;
                final boolean permitted = id > 0 && (autoCommit
                        ? root != null && (profileChain
                            ? profilePath != null && backend.beginAutoFromProfile(id, doc.origin, visibleIdentity, root, profilePath, doc.epoch)
                            : backend.beginAutoFromIdentity(id, doc.origin, visibleIdentity, root, doc.epoch))
                        : !automatic || backend.beginAuto(id, doc.origin));
                ui.post(new Runnable() {
                    @Override public void run() {
                        if (serial != startSerial || pane != expected || !doc.same(currentDocument())) {
                            end(handle);
                            return;
                        }
                        starting = false;
                        if (!permitted || host.grant(expected) != grant || grant.remaining(SystemClock.elapsedRealtime()) <= 0
                                || host.checkScreen() != DeviceAdmission.Verdict.ALLOW) {
                            end(handle);
                            present(Presentation.BLOCKED, autoCommit
                                    ? "CUIMS sync could not verify that student for this app account. Nothing was saved."
                                    : "Private section review could not be started. Nothing was saved.");
                            return;
                        }
                        final Flow begun = new Flow(handle, automatic,grant,autoCommit,profileChain);
                        flow = begun;
                        ui.postDelayed(new Runnable() {
                            @Override public void run() {
                                if (flow == begun) cancel("The section review expired. No automatic save was attempted.");
                            }
                        }, FLOW_MILLIS);
                        if (automatic) {
                            takeStep(begun, begun.controller.beginAuto(doc));
                        } else {
                            Ticket ticket = begun.controller.beginReview(target, doc);
                            if (ticket == null) cancel("The visible section could not be reviewed.");
                            else capture(begun, ticket, "capture", target.key);
                        }
                    }
                });
            }
        });
    }

    private void capture(Flow current, Ticket ticket, String action, String key) {
        capture(current, ticket, action, key, 0);
    }

    private void capture(final Flow current, final Ticket ticket, final String action, final String key,
                         final int rechecks) {
        final Document doc = currentDocument();
        final WebView expected = pane;
        if (!live(current, doc) || !current.controller.isPending(ticket, doc)
                || host.checkScreen() != DeviceAdmission.Verdict.ALLOW) {
            if (flow == current) cancel("The official page changed or the device was locked.");
            return;
        }
        final String canonical = canonicalPath(expected.getUrl());
        expected.evaluateJavascript(expression(action, key, ticket.origin()), new ValueCallback<String>() {
            @Override public void onReceiveValue(final String wire) {
                final Document after = currentDocument();
                if (!live(current, after) || !current.controller.isPending(ticket, after)) return;
                if (ticket.task == Task.AUTO_READ && rechecks < MAX_IDENTITY_RECHECKS && missingIdentity(wire)) {
                    // The committed document may finish before its account
                    // banner loads. Re-read ONLY this unconsumed read ticket.
                    // A persistent absence still goes unchanged to native and
                    // aborts. No retry for ambiguity, sign-in, or wrong UID.
                    ui.postDelayed(() -> {
                        Document same = currentDocument();
                        if (live(current, same) && current.controller.isPending(ticket, same)) {
                            capture(current, ticket, action, key, rechecks + 1);
                        }
                    }, IDENTITY_RECHECK_MILLIS);
                    return;
                }
                final String root = host.privatePath();
                submit(new Runnable() {
                    @Override public void run() {
                        final Reply reply = execute(current, ticket, wire, canonical, root);
                        ui.post(new Runnable() {
                            @Override public void run() { accept(current, ticket, reply); }
                        });
                    }
                });
            }
        });
    }

    private Reply execute(Flow current, Ticket ticket, String wire, String canonical, String root) {
        Reply reply = new Reply(ticket);
        if (!current.valid() || host.checkPrivate() != DeviceAdmission.Verdict.ALLOW) {
            reply.blocked = true;
            return reply;
        }
        final boolean hasWire = wire != null && wire.length() >= 2 && wire.length() <= MAX_WIRE
                && wire.charAt(0) == '"' && wire.charAt(wire.length()-1) == '"';
        if (!hasWire && ticket.task != Task.AUTO_READ && ticket.task != Task.AUTO_LINK) return reply;
        final String bounded = hasWire ? wire : "";
        switch (ticket.task) {
            case REVIEW:
                reply.html = safeHtml(backend.review(current.handle, ticket.section.key, wire, ticket.origin(), ticket.documentEpoch()));
                break;
            case CONFIRM:
                long permit=root!=null && current.authorizeSave() ? current.grant.claimSave(SystemClock.elapsedRealtime()) : -1;
                if (permit>=0) {
                    reply.writeAttempted=true;
                    reply.html = safeHtml(backend.commit(current.handle, ticket.section.key, wire, ticket.origin(),
                            root, ticket.documentEpoch(),permit));
                }
                break;
            case AUTO_READ:
                int value = current.profileChain
                        ? canonical == null ? Read.WRONG_ACCOUNT.ordinal()
                            : backend.autoStageAt(current.handle, ticket.section.key, bounded, ticket.origin(), canonical, root, ticket.documentEpoch())
                        : backend.autoStage(current.handle, ticket.section.key, bounded, ticket.origin(), root, ticket.documentEpoch());
                if (value >= 0 && value < Read.values().length) reply.read = Read.values()[value];
                reply.identityMissing = reply.read == Read.WRONG_ACCOUNT && missingIdentity(wire);
                break;
            case AUTO_LINK:
                if (current.profileChain && canonical == null) {
                    // Missing native-document path cannot be downgraded to an
                    // optional unavailable link in the provisional chain.
                    reply.path = OfficialSectionController.TERMINAL_ACCOUNT_BOUNDARY;
                    break;
                }
                if (canonical != null) reply.path = current.profileChain
                        ? backend.approveLinkAt(current.handle, ticket.section.key, bounded, ticket.origin(), canonical, root, ticket.documentEpoch())
                        : backend.approveLink(current.handle, ticket.section.key, bounded, ticket.origin(), canonical, root, ticket.documentEpoch());
                break;
        }
        return reply;
    }

    private void accept(Flow current, Ticket ticket, Reply reply) {
        Document doc = currentDocument();
        if (reply.writeAttempted
                && host.finishSectionSave(pane, current.grant, false, confirmedWrite(reply.html))) return;
        if (!live(current, doc) || !current.controller.isPending(ticket, doc)) return;
        if (reply.blocked || host.checkScreen() != DeviceAdmission.Verdict.ALLOW) {
            cancel("Private section work stopped. No new save was authorized after the device check.");
            return;
        }
        if (OfficialSectionController.TERMINAL_ACCOUNT_BOUNDARY.equals(reply.path)) {
            // A native identity/chain rejection is terminal. Do not let the
            // section controller mistake it for an unavailable optional link
            // and schedule any further academic page reads or navigation.
            cancel("CUIMS could not confirm the same student account. Nothing was saved.");
            return;
        }
        current.reply = reply;
        try {
            // The controller receives only a harmless bounded surrogate. The exact
            // raw wire has already been consumed by the ticket-bound worker JNI.
            final String syntheticDelivery = "typed-native-reply";
            switch (ticket.task) {
                case REVIEW:
                    if (!current.controller.didReview(ticket, doc, syntheticDelivery)) {
                        cancel("No supported visible records were reviewed. Nothing was saved.");
                        break;
                    }
                    show(reply.html);
                    current.reviewReady = true;
                    refresh("Review the visible rows, then choose whether to save.");
                    break;
                case CONFIRM:
                    if (current.controller.didConfirm(ticket, doc, syntheticDelivery) && reply.html != null) {
                        show(reply.html);
                        refresh("Read the actual save result below.");
                    } else {
                        cancel("No save outcome could be confirmed. No automatic retry was attempted.");
                    }
                    break;
                case AUTO_READ:
                    if (reply.read == Read.READY) current.reviewed.add(ticket.section);
                    Step read = current.controller.didAutoRead(ticket, doc, syntheticDelivery);
                    if (read == null) {
                        if (reply.read == Read.HUMAN_STEP) {
                            stopForSignIn("CUIMS needs sign-in again. Nothing was saved.");
                        } else if (reply.identityMissing) {
                            cancel("CUIMS did not show the Student UID on this page. Open your CUIMS profile, then try again. Nothing was saved.");
                        } else {
                            cancel("CUIMS could not confirm the same student account. Nothing was saved.");
                        }
                        break;
                    }
                    if (read.ready || (read.read != null && read.read.section != ticket.section)) current.finished.add(ticket.section);
                    takeStep(current, read);
                    break;
                case AUTO_LINK:
                    Step link = current.controller.didFindGet(ticket, doc, syntheticDelivery);
                    if (link == null) {
                        cancel("The official link was not confirmed. Nothing was saved.");
                        break;
                    }
                    if (link.ready || (link.read != null && link.read.section != ticket.section)) current.finished.add(ticket.section);
                    takeStep(current, link);
                    break;
            }
        } finally {
            current.reply = null;
        }
    }

    private void takeStep(final Flow current, final Step next) {
        final Document doc = currentDocument();
        if (!live(current, doc) || next == null) {
            if (flow == current) cancel("The official page changed. Nothing was saved automatically.");
            return;
        }
        present(Presentation.COLLECTING, current.counts());
        if (next.ready) {
            finishAuto(current, doc);
        } else if (next.read != null) {
            ui.postDelayed(new Runnable() {
                @Override public void run() {
                    if (!live(current, currentDocument())) return;
                    boolean provisional = current.profileChain && next.read.section != Section.PROFILE;
                    String action = next.read.task == Task.AUTO_LINK
                            ? provisional ? "staged-menu-link" : "menu-link"
                            : provisional ? "staged-capture" : "capture";
                    capture(current, next.read, action, next.read.section.key);
                }
            }, READ_SETTLE_MILLIS);
        } else if (next.safeGetUrl != null) {
            if (!doc.origin.equals(OriginPolicy.portalOrigin(next.safeGetUrl))
                    || host.checkScreen() != DeviceAdmission.Verdict.ALLOW) {
                cancel("Auto preview did not open an unverified link. Nothing was saved.");
                return;
            }
            plannedGet = next.safeGetUrl;
            final String awaited = plannedGet;
            final WebView expected = pane;
            expected.loadUrl(awaited);
            ui.postDelayed(new Runnable() {
                @Override public void run() {
                    if (flow == current && awaited.equals(plannedGet) && pane == expected) {
                        cancel("Auto preview could not confirm the expected official page. Nothing was saved.");
                    }
                }
            }, NAVIGATION_TIMEOUT_MILLIS);
        }
    }

    private void finishAuto(final Flow current, final Document doc) {
        if (current.controller.readyFlow(doc) == 0) return;
        if (current.profileChain && !current.profileReturnVerified) {
            if (!current.profileReturnStarted) {
                current.profileReturnStarted = true;
                prepareProfileReturn(current, doc);
            } else if (!current.profileReturnVerifying) {
                current.profileReturnVerifying = true;
                current.profileReturnWait = startFinalIdentityWait(current, doc, false);
                verifyReturnedProfile(current, doc, 0);
            }
            return;
        }
        submit(new Runnable() {
            @Override public void run() {
                final String summary = current.valid() && host.checkPrivate() == DeviceAdmission.Verdict.ALLOW
                        ? safeHtml(backend.summary(current.handle)) : null;
                ui.post(new Runnable() {
                    @Override public void run() {
                        if (!live(current, currentDocument()) || !doc.same(currentDocument())
                                || current.controller.readyFlow(doc) == 0) return;
                        if (summary == null || current.reviewed.isEmpty()) {
                            String counts = current.counts();
                            cancel(counts + " No collected records are available to save.");
                            return;
                        }
                        current.reviewReady = true;
                        if (current.autoCommit) {
                            // A user's portal-login/sync action granted exactly this foreground
                            // import. Save still rechecks the fresh official document and UID.
                            save(true);
                        } else {
                            show(summary);
                            refresh(current.counts() + " Review this collected snapshot before choosing whether to save.");
                        }
                    }
                });
            }
        });
    }

    private void prepareProfileReturn(final Flow current, final Document doc) {
        final String canonical = canonicalPath(committedUrl);
        present(Presentation.CONFIRMING, "Returning to the verified CUIMS Profile before saving. Nothing has been saved.");
        submit(() -> {
            final String path = canonical != null && current.valid()
                    && host.checkPrivate() == DeviceAdmission.Verdict.ALLOW
                    ? backend.profileReturnPath(current.handle, doc.origin, canonical, doc.epoch) : null;
            ui.post(() -> {
                if (!live(current, currentDocument()) || !doc.same(currentDocument())
                        || current.controller.readyFlow(doc) == 0) return;
                Step next = current.controller.beginProfileReturn(doc, path);
                if (next == null) {
                    cancel("The original CUIMS Profile could not be verified for final account confirmation. Nothing was saved.");
                } else {
                    takeStep(current, next);
                }
            });
        });
    }

    private void verifyReturnedProfile(final Flow current, final Document doc, final int rechecks) {
        if (!currentAutoConfirmation(current, doc) || !finalWaitActive(current, doc, current.profileReturnWait)) return;
        final String canonical = canonicalPath(committedUrl);
        pane.evaluateJavascript(expression("identity", null, doc.origin), wire -> {
            if (current.profileReturnIdentityAccepted || !currentAutoConfirmation(current, doc)
                    || !finalWaitActive(current, doc, current.profileReturnWait)) return;
            final JSONObject identity = smallWireObject(wire);
            if (!positiveIdentity(identity, doc.origin)) {
                if (pendingIdentity(identity)) {
                    ui.postDelayed(() -> verifyReturnedProfile(current, doc, rechecks + 1), IDENTITY_RECHECK_MILLIS);
                } else if (isSignIn(identity)) {
                    stopForSignIn("CUIMS needs sign-in again. Nothing was saved.");
                } else {
                    cancel("CUIMS could not confirm the same student on the original Profile. Nothing was saved.");
                }
                return;
            }
            current.profileReturnIdentityAccepted = true;
            current.profileReturnWait = null; // Fresh callback received; worker still verifies account equality.
            submit(() -> {
                final boolean verified = canonical != null && current.valid()
                        && host.checkPrivate() == DeviceAdmission.Verdict.ALLOW
                        && backend.verifyProfileReturn(current.handle, wire, doc.origin, canonical, doc.epoch);
                ui.post(() -> {
                    if (!currentAutoConfirmation(current, doc)) return;
                    if (!verified) {
                        cancel("CUIMS Profile identity changed or could not be confirmed. Nothing was saved.");
                        return;
                    }
                    current.profileReturnVerified = true;
                    current.profileReturnWait = null;
                    finishAuto(current, doc);
                });
            });
        });
    }

    private void save() {
        save(false);
    }

    private void save(boolean afterVerifiedLogin) {
        final Document doc = currentDocument();
        final Flow current = flow;
        if (!live(current, doc) || !current.reviewReady || current.saveRequested
                || (afterVerifiedLogin ? !current.autoCommit || !current.auto : !overlayShown)) return;
        current.saveRequested = true;
        current.reviewReady = false;
        present(Presentation.CONFIRMING, afterVerifiedLogin
                ? "Verifying the official account before saving the collected CUIMS records."
                : "Checking the current official page. Closing this panel does not undo a Save already accepted.");
        if (!current.auto) {
            Ticket ticket = current.controller.beginConfirm(doc);
            if (ticket == null) cancel("The reviewed section is no longer current.");
            else capture(current, ticket, "capture", ticket.section.key);
            return;
        }
        if (current.controller.readyFlow(doc) == 0 || host.checkScreen() != DeviceAdmission.Verdict.ALLOW) {
            cancel("The collected review is no longer current.");
            return;
        }
        current.confirmWait = startFinalIdentityWait(current, doc, true);
        confirmAuto(current, doc, afterVerifiedLogin, 0);
    }

    private boolean currentAutoConfirmation(Flow current, Document doc) {
        final Document actual = currentDocument();
        return live(current, actual) && doc.same(actual) && current.controller.readyFlow(doc) != 0
                && host.checkScreen() == DeviceAdmission.Verdict.ALLOW;
    }

    private void confirmAuto(final Flow current, final Document doc, final boolean afterVerifiedLogin,
                             final int rechecks) {
        if (!currentAutoConfirmation(current, doc) || !finalWaitActive(current, doc, current.confirmWait)) return;
        final WebView expected = pane;
        expected.evaluateJavascript(expression("identity", null, doc.origin), new ValueCallback<String>() {
            @Override public void onReceiveValue(final String wire) {
                if (current.confirmIdentityAccepted || !currentAutoConfirmation(current, doc)
                        || !finalWaitActive(current, doc, current.confirmWait)) return;
                final JSONObject identity = smallWireObject(wire);
                if (!positiveIdentity(identity, doc.origin)) {
                    if (afterVerifiedLogin && pendingIdentity(identity)
                            && (current.profileChain || rechecks < MAX_IDENTITY_RECHECKS)) {
                        // No permit has been consumed. Only a fresh result on
                        // the same ready flow and document may continue.
                        ui.postDelayed(() -> confirmAuto(current, doc, true, rechecks + 1), IDENTITY_RECHECK_MILLIS);
                    } else if (pendingIdentity(identity)) {
                        cancel("CUIMS did not show a verified Student UID before save. Nothing was saved.");
                    } else if (identity != null && Boolean.FALSE.equals(identity.opt("ok"))
                            && "sign_in".equals(identity.opt("error"))) {
                        stopForSignIn("CUIMS needs sign-in again. Nothing was saved.");
                    } else if (identity != null && Boolean.FALSE.equals(identity.opt("ok"))
                            && "ambiguous_student_uid".equals(identity.opt("error"))) {
                        cancel("CUIMS showed conflicting student IDs before save. Nothing was saved.");
                    } else {
                        cancel("The current official page could not be verified. Nothing was saved.");
                    }
                    return;
                }
                // A fresh response was received inside the exact bounded wait.
                // Stop only its callback watchdog; native equality and save
                // permission checks remain mandatory on the worker.
                current.confirmIdentityAccepted = true;
                current.confirmWait = null;
                present(Presentation.SAVING, "Saving verified CUIMS records on this device.");
                final String root = host.privatePath();
                submit(new Runnable() {
                    @Override public void run() {
                        final boolean sameAccount = current.valid() && root != null
                                && host.checkPrivate()==DeviceAdmission.Verdict.ALLOW
                                && backend.autoSaveIdentityMatches(current.handle, wire, doc.origin, doc.epoch);
                        if (!sameAccount) {
                            ui.post(() -> {
                                if (currentAutoConfirmation(current, doc)) {
                                    cancel("CUIMS could not confirm the same student account before save. Nothing was saved.");
                                }
                            });
                            return;
                        }
                        final long permit=current.authorizeSave()
                                ? current.grant.claimSave(SystemClock.elapsedRealtime()) : -1;
                        final String result=permit<0 ? null : safeHtml(backend.commitAuto(
                                current.handle,wire,doc.origin,root,doc.epoch,permit));
                        ui.post(new Runnable() {
                            @Override public void run() {
                                final Document latest = currentDocument();
                                final boolean stillCurrent = live(current, latest) && doc.same(latest);
                                if (permit >= 0 && host.finishSectionSave(expected, current.grant,
                                        afterVerifiedLogin && stillCurrent, confirmedWrite(result))) return;
                                if (!stillCurrent) return;
                                if (result == null) {
                                    cancel("Collected save outcome could not be confirmed. No automatic retry.");
                                } else if (afterVerifiedLogin) {
                                    cancel(confirmedWrite(result)
                                            ? "CUIMS records were saved, but automatic return did not finish. Use Back to app."
                                            : "CUIMS did not confirm a successful save. No automatic retry was attempted.");
                                } else {
                                    show(result);
                                    refresh("Read the actual collected save result below.");
                                }
                            }
                        });
                    }
                });
            }
        });
    }

    private static boolean isSignIn(JSONObject identity) {
        return identity != null && Boolean.FALSE.equals(identity.opt("ok"))
                && "sign_in".equals(identity.opt("error"));
    }

    private ProfileIdentityWait startFinalIdentityWait(Flow current, Document doc, boolean confirm) {
        final ProfileIdentityWait wait = new ProfileIdentityWait(SystemClock.elapsedRealtime());
        present(Presentation.CONFIRMING, "Confirming the same official student account before saving.");
        ui.postDelayed(() -> {
            ProfileIdentityWait active = confirm ? current.confirmWait : current.profileReturnWait;
            if (active == wait && currentAutoConfirmation(current, doc) && !wait.active(SystemClock.elapsedRealtime())) {
                cancel("CUIMS final account confirmation timed out. Nothing was saved.");
            }
        }, ProfileIdentityWait.MAX_MILLIS);
        return wait;
    }

    private boolean finalWaitActive(Flow current, Document doc, ProfileIdentityWait wait) {
        if (wait != null && wait.active(SystemClock.elapsedRealtime())) return true;
        if (currentAutoConfirmation(current, doc)) cancel("CUIMS final account confirmation timed out. Nothing was saved.");
        return false;
    }

    private String expression(String action, String key, String origin) {
        final String expectedUrl = committedUrl;
        if (expectedUrl == null) return "null";
        final String call = "(" + asset + ")(" + JSONObject.quote(action) + ","
                + (key == null ? "null" : JSONObject.quote(key)) + "," + JSONObject.quote(origin) + ")";
        return "(function(){return window===window.top && location.href===" + JSONObject.quote(expectedUrl)
                + " ? " + call + " : " + JSONObject.quote("{\"ok\":false,\"error\":\"not_ready\"}") + ";})()";
    }

    private boolean live(Flow current, Document doc) {
        return current != null && current == flow && doc != null && current.valid()
                && host.grant(pane) == current.grant
                && current.grant.remaining(SystemClock.elapsedRealtime()) > 0;
    }

    // Only inspect the fixed prefix of the JNI-generated local receipt, never
    // the portal document or its text. Missing/invalid markers mean no verified write.
    static boolean confirmedWrite(String nativeReceipt) {
        return nativeReceipt != null && nativeReceipt.startsWith(
                "<!doctype html><!--cuims-native-save-confirmed--><html");
    }

    private static String safeHtml(String html) {
        return html != null && !html.isEmpty() && html.length() <= MAX_HTML ? html : null;
    }

    private void show(String html) {
        overlayShown = true;
        host.showOfflineReview(html);
    }

    private boolean remember(long handle) {
        synchronized (handles) {
            return !retired && handles.add(handle);
        }
    }

    private void end(final long handle) {
        if (handle <= 0) return;
        synchronized (handles) {
            if (!handles.remove(handle)) return;
        }
        submit(new Runnable() {
            @Override public void run() { backend.end(handle); }
        });
    }

    private void submit(Runnable work) {
        try {
            worker.execute(work);
        } catch (RejectedExecutionException retiredActivity) {
            // Destruction has already closed/revoked the known handles.
        }
    }

    private static final class Reply {
        final Ticket ticket;
        boolean blocked;
        boolean identityMissing;
        boolean writeAttempted;
        String html;
        String path;
        Read read = Read.UNAVAILABLE;
        Reply(Ticket ticket) { this.ticket = ticket; }
    }

    private final class Flow implements OfficialSectionController.NativeAccess {
        final long handle;
        final boolean auto;
        final boolean autoCommit;
        final boolean profileChain;
        final PortalPaneLease grant;
        final long expires = SystemClock.elapsedRealtime() + FLOW_MILLIS;
        final OfficialSectionController controller = new OfficialSectionController(this);
        final EnumSet<Section> reviewed = EnumSet.noneOf(Section.class);
        final EnumSet<Section> finished = EnumSet.noneOf(Section.class);
        Reply reply;
        private boolean cancelled;
        private boolean authorized;
        boolean reviewReady;
        boolean saveRequested;
        boolean profileReturnStarted;
        boolean profileReturnVerifying;
        boolean profileReturnVerified;
        ProfileIdentityWait profileReturnWait;
        ProfileIdentityWait confirmWait;
        boolean profileReturnIdentityAccepted;
        boolean confirmIdentityAccepted;

        Flow(long handle,boolean auto,PortalPaneLease grant,boolean autoCommit,boolean profileChain) {
            this.handle=handle; this.auto=auto; this.grant=grant; this.autoCommit=autoCommit;
            this.profileChain=profileChain;
        }

        synchronized boolean valid() { return !cancelled && SystemClock.elapsedRealtime() < expires; }
        synchronized void disarm() { cancelled = true; }
        synchronized boolean authorizeSave() {
            if (!valid() || authorized) return false;
            authorized = true;
            return true;
        }
        String counts() {
            return (autoCommit ? "CUIMS sync: " : "Auto Sync preview: ") + finished.size() + "/12 checked, "
                    + reviewed.size() + " supported. Nothing saved yet.";
        }
        @Override public void invalidate(long ignoredFlow) {
            submit(new Runnable() {
                @Override public void run() { backend.invalidate(handle); }
            });
        }
        @Override public boolean preview(Ticket ticket, String ignored) {
            return reply != null && reply.ticket == ticket && reply.html != null;
        }
        @Override public boolean saveReviewed(Ticket ticket, String ignored) {
            return reply != null && reply.ticket == ticket && reply.html != null;
        }
        @Override public boolean beginAuto(long ignoredFlow, String ignoredOrigin) { return auto && valid(); }
        @Override public Read autoStage(Ticket ticket, String ignored) {
            return reply != null && reply.ticket == ticket ? reply.read : Read.UNAVAILABLE;
        }
        @Override public String approveGetPath(Ticket ticket, String ignored) {
            return reply != null && reply.ticket == ticket ? reply.path : null;
        }
    }
}
