package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.net.http.SslError;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.webkit.CookieManager;
import android.webkit.GeolocationPermissions;
import android.webkit.PermissionRequest;
import android.webkit.SslErrorHandler;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.TextView;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.Collections;
import java.util.HashSet;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.RejectedExecutionException;

/** Android lifecycle and transport only. Offline screen output is generated in Rust. */
public final class MainActivity extends Activity {
    private final Handler ui = new Handler(Looper.getMainLooper());
    private WebView local;
    private UiFeedback feedback;
    private WebView portal;
    private volatile PortalPaneLease portalPermit;
    private volatile long attendanceSession;
    private static final class PortalTarget {
        final String entry;
        PortalTarget(String entry) { this.entry=entry; }
    }
    private PortalTarget portalUnlock;
    private long verifiedMeasure;
    private long verifiedRemaining;
    private final NativePinPrompt pinPrompt =
            new NativePinPrompt(this, job -> enqueueNativeCleanup(job), this::reevaluateSecureFocus);
    private WebView reviewView;
    private boolean sectionOverlay;
    private FrameLayout portalBody;
    private LinearLayout syncCover;
    private TextView syncTitle, syncMessage;
    private android.widget.ProgressBar syncSpinner;
    private Button syncRetry;
    private Button reviewButton;
    private Button confirmButton;
    private Button cancelButton;
    private TextView reviewStatus;
    private String reviewScript;
    private volatile boolean resumed;
    private boolean launchingPortal;
    private long accessEpoch;
    private AndroidDeviceAdmission admission;
    private WebView offlineView;
    private boolean uidRevealed;
    private volatile long protectedFocusHandle;
    private boolean editorRefreshPending;
    private EditorController editor;
    private AlertDialog privacyDialog;
    private int deferredAccountAction;
    private long deferredAccountHandle;
    private PreviewAccountActions accountActions;
    private AcademicClearController academicClear;
    private PrivateDocumentController documents;
    private static final class DocumentProof {
        final long ticket;
        final int nonce;
        final OfflineUnlockGate.Ticket attempt;
        final PrivateDocumentController.Unlock reply;
        DocumentProof(long ticket,int nonce,OfflineUnlockGate.Ticket attempt,PrivateDocumentController.Unlock reply) {
            this.ticket=ticket;this.nonce=nonce;this.attempt=attempt;this.reply=reply;
        }
    }
    private DocumentProof documentProof;
    private volatile long documentHandle;
    private String documentReturnRoute;
    private volatile byte[] packagedInter;
    private String offlineRoute;
    private final ArrayDeque<String> offlineHistory = new ArrayDeque<>();
    private final OfflineUnlockGate offlineGate = new OfflineUnlockGate();
    private final AndroidDeviceVerifier offlineVerifier = new AndroidDeviceVerifier();
    private OfflineUnlockGate.Ticket offlineAttempt;
    private final Object offlineHandlesLock = new Object();
    private final HashSet<Long> liveOfflineHandles = new HashSet<>();
    private boolean offlineHostRetired;
    private volatile long offlineHandle;
    private long offlineRenderGeneration;
    private boolean checkingOfflineApproval;
    private final ExecutorService reviewWorker = Executors.newSingleThreadExecutor();
    private final AttendanceReviewGate reviewGate = new AttendanceReviewGate(new NativeAttendance());
    private final PortalSections portalSections = new PortalSections(this, ui, reviewWorker,
            new SectionHost(), new NativeSections());
    private String route = "startup";
    private long startupGeneration;
    private boolean checkingStartup;
    private final ArrayDeque<String> history = new ArrayDeque<>();
    private static final int HISTORY_LIMIT = 32;
    private static final int MAX_CAPTURE_UNITS = 96 * 1024;
    // Fixed scripts shipped inside this APK, not portal replies or fetched
    // content. The integrated section extractor exceeds the former 64 KiB.
    // Network/capture wire/table budgets are independent and remain unchanged.
    private static final int MAX_SCRIPT_BYTES = 96 * 1024;
    private static final int MAX_OFFLINE_HTML_UNITS = 512 * 1024;
    private static final long OFFLINE_PROMPT_WINDOW_MILLIS = 45_000L;

    private static native String nativeHtml(String route);
    private static native long nativeNewOfflineSession();
    private static native void nativeEndOfflineSession(long handle);
    private static native long nativeRequestOfflineUnlock(long handle);
    private static native long nativeRequestPortalUnlock(long handle);
    private static native boolean nativeAcceptVerifiedUnlockWithProof(long handle, long challenge, String noBackupRoot, int proof);
    private static native void nativeLockOffline(long handle);
    private static native long nativeOfflineLeaseRemainingMillis(long handle);
    private static native String nativeOfflineHtml(long handle, String route, String noBackupRoot);
    private static native String nativeOfflineHtmlAt(long handle, String route, String noBackupRoot,
                                                     int isoDay, int minuteOfDay);
    private static native long nativePinAccountForPicker(long oldHandle,int operation,int nonce);
    private static native boolean nativeVerifyPickerLease(long ticket,int nonce,long newHandle);
    private static native void nativeReleasePickerTicket(long ticket,int nonce);
    private static native byte[] nativeExportEncryptedBackup(long h,String root,char[] passphrase);
    // Legacy symbol compatibility only. No live caller; Rust refuses restoration and photos.
    private static native int[] nativeImportAcademicBackup(long h,String root,byte[] bytes,char[] passphrase,boolean legacy);
    private static native boolean nativeSaveReviewedPhoto(long h,String root,byte[] png);
    private static native long[] nativePrepareAcademicClear(long handle,String noBackupRoot);
    private static native long[] nativeConfirmAcademicClear(long handle,String noBackupRoot,long ticket);
    private static native void nativeCancelAcademicClear(long handle,long ticket);
    private static native long nativeStartPreviewReset(long offlineHandle,String root);
    private static native String nativeDescribePreviewReset(long ticket);
    private static native boolean nativeAcceptResetFirst(long ticket);
    private static native long nativeAcceptResetFinal(long ticket);
    private static native void nativeCancelPreviewReset(long ticket);
    private static native String nativeFinishPreviewReset(long ticket,long nonce,String root,
            boolean osVerified,boolean webCleanupProven,boolean foreground);
    private static native String nativeCopyableSyncStatus(long handle,String root);
    private static native String nativeRevealedIdCard(long handle,String root,int isoDay,int minuteOfDay);
    private static native long nativeNewSectionSession();
    private static native void nativeEndSectionSession(long session);
    private static native void nativeInvalidateSectionReview(long session);
    private static native String nativeReviewSection(long session, String key, String wire, String origin, long epoch);
    private static native String nativeCommitSectionWithOfflineSession(
            long session, String key, String wire, String origin, String root, long epoch, long offlineHandle);
    private static native boolean nativeBeginAutoSections(long session, String origin);
    private static native boolean nativeBeginAutoSectionsFromIdentity(
            long session, String origin, String wire, String root, long epoch);
    private static native int nativeAutoSectionStage(long session, String key, String wire, String origin, String root, long epoch);
    private static native String nativeSectionLink(long session, String key, String wire, String origin, String canonicalPath, String root, long epoch);
    private static native String nativeProfileBootstrapLink(long session, String wire, String origin, String currentPath, long epoch);
    private static native boolean nativeBeginAutoSectionsFromProfile(long session, String origin, String wire, String root, String profilePath, long epoch);
    private static native int nativeAutoSectionStageAt(long session, String key, String wire, String origin, String currentPath, String root, long epoch);
    private static native String nativeSectionLinkAt(long session, String key, String wire, String origin, String currentPath, String root, long epoch);
    private static native String nativeProfileReturnPath(long session, String origin, String currentPath, long epoch);
    private static native boolean nativeVerifyProfileReturn(long session, String wire, String origin, String currentPath, long epoch);
    private static native String nativeAutoSummary(long session);
    private static native boolean nativeAutoSaveIdentityMatches(long session, String wire, String origin, long epoch);
    private static native String nativeCommitAutoSectionsWithOfflineSession(
            long session, String identityWire, String origin, String root, long epoch, long offlineHandle);
    private static native long nativeNewAttendanceSession();
    private static native void nativeEndAttendanceSession(long session);
    private static native void nativeInvalidateAttendanceReview(long session);
    private static native String nativeReviewAttendance(long session, String candidateJson, String authoritativeOrigin,
                                                        long generation);
    private static native String nativeCommitAttendanceWithOfflineSession(
            long session,String freshJson,String origin,String noBackupDir,long generation,long offlineHandle);

    private final class SectionHost implements PortalSections.Host {
        @Override public void syncPresentation(PortalSections.Presentation state, String message) {
            showSyncPresentation(state, message);
        }
        @Override public boolean active(WebView view) { return activePane(view); }
        @Override public PortalPaneLease grant(WebView view) { return activePane(view) ? portalPermit : null; }
        @Override public boolean finishSectionSave(WebView view, PortalPaneLease grant,
                                                   boolean afterVerifiedLogin, boolean confirmed) {
            return finishPortalWrite(view, grant, afterVerifiedLogin, Boolean.valueOf(confirmed));
        }
        @Override public void beforeSectionFlow() {
            cancelAttendanceWithStatus("Checking supported CUIMS records for this account.");
        }
        @Override public DeviceAdmission.Verdict checkPrivate() { return DeviceAdmission.checkPrivate(admission); }
        @Override public DeviceAdmission.Verdict checkScreen() { return DeviceAdmission.checkScreen(admission); }
        @Override public String privatePath() { return appPrivatePath(); }
        @Override public void showOfflineReview(String html) {
            showReviewHtml(html);
            sectionOverlay = true;
            updateReviewControls(null);
        }
        @Override public void clearOfflineReview() {
            sectionOverlay = false;
            clearReviewView();
            updateReviewControls(null);
        }
    }

    private static final class NativeSections implements PortalSections.NativeAccess {
        @Override public long open() { return nativeNewSectionSession(); }
        @Override public void end(long session) { nativeEndSectionSession(session); }
        @Override public void invalidate(long session) { nativeInvalidateSectionReview(session); }
        @Override public String review(long session, String key, String wire, String origin, long epoch) {
            return nativeReviewSection(session, key, wire, origin, epoch);
        }
        @Override public String commit(long session, String key, String wire, String origin, String root, long epoch, long handle) {
            return nativeCommitSectionWithOfflineSession(session, key, wire, origin, root, epoch, handle);
        }
        @Override public boolean beginAuto(long session, String origin) { return nativeBeginAutoSections(session, origin); }
        @Override public boolean beginAutoFromIdentity(long session, String origin, String wire, String root, long epoch) {
            return nativeBeginAutoSectionsFromIdentity(session,origin,wire,root,epoch);
        }
        @Override public int autoStage(long session, String key, String wire, String origin, String root, long epoch) {
            return nativeAutoSectionStage(session, key, wire, origin, root, epoch);
        }
        @Override public String approveLink(long session, String key, String wire, String origin, String path, String root, long epoch) {
            return nativeSectionLink(session, key, wire, origin, path, root, epoch);
        }
        @Override public String profileBootstrapLink(long session, String wire, String origin, String currentPath, long epoch) {
            return nativeProfileBootstrapLink(session, wire, origin, currentPath, epoch);
        }
        @Override public boolean beginAutoFromProfile(long session, String origin, String wire, String root, String profilePath, long epoch) {
            return nativeBeginAutoSectionsFromProfile(session, origin, wire, root, profilePath, epoch);
        }
        @Override public int autoStageAt(long session, String key, String wire, String origin, String currentPath, String root, long epoch) {
            return nativeAutoSectionStageAt(session, key, wire, origin, currentPath, root, epoch);
        }
        @Override public String approveLinkAt(long session, String key, String wire, String origin, String currentPath, String root, long epoch) {
            return nativeSectionLinkAt(session, key, wire, origin, currentPath, root, epoch);
        }
        @Override public String profileReturnPath(long session, String origin, String currentPath, long epoch) {
            return nativeProfileReturnPath(session, origin, currentPath, epoch);
        }
        @Override public boolean verifyProfileReturn(long session, String wire, String origin, String currentPath, long epoch) {
            return nativeVerifyProfileReturn(session, wire, origin, currentPath, epoch);
        }
        @Override public String summary(long session) { return nativeAutoSummary(session); }
        @Override public boolean autoSaveIdentityMatches(long session, String wire, String origin, long epoch) {
            return nativeAutoSaveIdentityMatches(session,wire,origin,epoch);
        }
        @Override public String commitAuto(long session, String wire, String origin, String root, long epoch, long handle) {
            return nativeCommitAutoSectionsWithOfflineSession(session, wire, origin, root, epoch, handle);
        }
    }

    private final class NativeAttendance implements AttendanceReviewGate.NativeAccess {
        @Override public void invalidate(final long session) {
            enqueueNativeCleanup(new Runnable() {
                @Override public void run() { nativeInvalidateAttendanceReview(session); }
            });
        }
        @Override public void end(final long session) {
            enqueueNativeCleanup(new Runnable() {
                @Override public void run() { nativeEndAttendanceSession(session); }
            });
        }
        @Override public String preview(long session, String wire, String origin, long generation) {
            return nativeReviewAttendance(session, wire, origin, generation);
        }
        @Override public String confirm(long session, String wire, String origin, String directory, long generation) {
            final PortalPaneLease grant=portalPermit;
            long handle=grant!=null && session==attendanceSession
                    ? grant.claimSave(SystemClock.elapsedRealtime()) : -1;
            return handle<0 ? null : nativeCommitAttendanceWithOfflineSession(
                    session,wire,origin,directory,generation,handle);
        }
    }

    private void enqueueNativeCleanup(Runnable cleanup) {
        try {
            reviewWorker.execute(cleanup);
        } catch (RejectedExecutionException shuttingDown) {
            // Destruction queues the final native session close before shutting down this worker.
        }
    }

    private static WebResourceResponse blocked() {
        return new WebResourceResponse("text/plain", "UTF-8", 403, "Internal browser policy",
                Collections.emptyMap(), new ByteArrayInputStream("Page blocked.".getBytes(StandardCharsets.UTF_8)));
    }

    @Override
    public void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        admission = new AndroidDeviceAdmission(getApplicationContext());
        feedback = new UiFeedback(this);
        try {
            System.loadLibrary("cu_portal");
            local = new WebView(this);
            setupWebView(local, false);
            local.setBackgroundColor(Color.BLACK);
            present(local);
            local.setWebViewClient(new LocalClient());
            show(route, false);
            resolveColdStart();
        } catch (LinkageError missingNativeLibrary) {
            TextView error = new TextView(this);
            error.setText("This preview does not contain the Rust library for your device.");
            setContentView(error);
        }
    }

    /** Pick only the public first screen. An account receipt never grants a data
     * lease or establishes that the website still has a valid session. */
    private void resolveColdStart() { resolveColdStart(false); }

    private void resolveColdStart(final boolean verifyAfterSync) {
        if (checkingStartup || local==null || !"startup".equals(route) || !foregroundForPrivate()) return;
        checkingStartup=true;
        final long epoch=++startupGeneration;
        reviewWorker.execute(() -> {
            String page="startup-unavailable";
            try {
                if (DeviceAdmission.checkPrivate(admission)==DeviceAdmission.Verdict.ALLOW) {
                    String root=appPrivatePath();
                    if (root!=null) {
                        NativePinPrompt.PortalAccess hint=NativePinPrompt.portalAccess(0,root);
                        if (hint==NativePinPrompt.PortalAccess.UNBOUND_FIRST_LOGIN) page="login";
                        else if (hint==NativePinPrompt.PortalAccess.BOUND_NEEDS_UNLOCK) page="returning";
                    }
                }
            } catch (RuntimeException | LinkageError unavailable) { /* never infer first login */ }
            final String resolved=page;
            ui.post(() -> {
                if (epoch!=startupGeneration) return;
                checkingStartup=false;
                if (!foregroundForPrivate() || !"startup".equals(route)) return;
                String next = DeviceAdmission.checkScreen(admission)==DeviceAdmission.Verdict.ALLOW
                        ? resolved : "startup-unavailable";
                if (show(next,false) && verifyAfterSync && "returning".equals(next)) {
                    // A successful CUIMS save only directs the user to the normal fresh
                    // device/app PIN gate. It never grants an offline data lease itself.
                    requestOfflineUnlock();
                }
            });
        });
    }
    private void suspendColdStart() {
        startupGeneration++;
        checkingStartup=false;
    }

    @SuppressWarnings("deprecation")
    private static void setupWebView(WebView view, boolean remote) {
        view.setBackgroundColor(Color.rgb(12, 18, 22));
        WebSettings settings = view.getSettings();
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setAllowFileAccessFromFileURLs(false);
        settings.setAllowUniversalAccessFromFileURLs(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        settings.setSupportMultipleWindows(false);
        settings.setJavaScriptCanOpenWindowsAutomatically(false);
        settings.setGeolocationEnabled(false);
        settings.setSafeBrowsingEnabled(true);
        settings.setJavaScriptEnabled(remote);
        settings.setDomStorageEnabled(remote);
        settings.setBlockNetworkLoads(!remote);
        // Same-origin official session cookies, if any, are managed only by WebView.
        // This application does not read, write, copy or expose the cookie jar.
        CookieManager.getInstance().setAcceptThirdPartyCookies(view, false);
        if (remote) settings.setCacheMode(WebSettings.LOAD_NO_CACHE);
    }

    private boolean show(String next, boolean remember) {
        if (!OriginPolicy.publicScreen(next)) return false;
        String html = nativeHtml(next);
        if (html == null) return false; // An unknown Rust route is not a navigation.
        if (offlineAttempt != null) lockOffline(false);
        accessEpoch++;
        launchingPortal = false;
        if (remember && !route.equals(next)) {
            history.addLast(route);
            if (history.size() > HISTORY_LIMIT) history.removeFirst();
        }
        route = next;
        local.loadDataWithBaseURL(OriginPolicy.APP_BASE, html, "text/html", "UTF-8", null);
        return true;
    }

    private void localCue(WebView source, WebResourceRequest request, boolean action) {
        if (feedback != null && portal == null && resumed && hasWindowFocus()
                && UiFeedbackPolicy.localActivation(source != null && (source == local || source == offlineView),
                    request.isForMainFrame(), "GET".equals(request.getMethod()), request.hasGesture(), request.isRedirect())) {
            feedback.play(action);
        }
    }

    private WebResourceResponse localPackagedFont(WebResourceRequest request) {
        if (request.isForMainFrame() || !"GET".equals(request.getMethod())
                || !(OriginPolicy.APP_BASE+"assets/inter.ttf").equals(request.getUrl().toString())) return null;
        byte[] font=packagedInter;
        if (font==null) {
            try (InputStream source=getAssets().open("inter.ttf");
                    ByteArrayOutputStream bytes=new ByteArrayOutputStream()) {
                byte[] part=new byte[4096];
                for (int n;(n=source.read(part))!=-1;) {
                    if (bytes.size()+n>2*1024*1024) return blocked();
                    bytes.write(part,0,n);
                }
                if (bytes.size()<16) return blocked();
                font=bytes.toByteArray();
                packagedInter=font;
            } catch (IOException unavailable) {
                return blocked();
            }
        }
        return new WebResourceResponse("font/ttf",null,new ByteArrayInputStream(font));
    }

    private final class LocalClient extends WebViewClient {
        @Override public WebResourceResponse shouldInterceptRequest(WebView view,WebResourceRequest request) {
            return localPackagedFont(request);
        }
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            if (view!=local || offlineView!=null || !foregroundForPrivate()
                    || !request.isForMainFrame() || !request.hasGesture() || request.isRedirect()
                    || !"GET".equals(request.getMethod())) return true;
            String destination = request.getUrl().toString();
            if ("returning".equals(route) && OriginPolicy.offlineUnlockAction(destination)) {
                localCue(view, request, true);
                requestOfflineUnlock();
                return true;
            }
            String action = OriginPolicy.localAction(destination);
            if (!OriginPolicy.publicActionAt(route,action)) return true;
            if ("portal:students".equals(action)) {
                openPortal(OriginPolicy.STUDENTS_ENTRY);
            } else if ("retry-startup".equals(action)) {
                localCue(view, request, true);
                show("startup",false);
                resolveColdStart();
            } else if ("login".equals(action) && show(action,true)) {
                localCue(view, request, false);
            }
            return true;
        }
    }

    private void openPortal(final String officialEntry) {
        if (!foregroundForPrivate() || launchingPortal || accountActionActive() || !OriginPolicy.initialPortalEntry(officialEntry)) return;
        final OfflineUnlockGate.Ticket prior=offlineGate.openTicket(SystemClock.elapsedRealtime());
        final long candidate=prior==null ? 0 : offlineHandle;
        if (candidate==0 && offlineAttempt!=null) lockOffline(false);
        final long requested=++accessEpoch;
        final String root=appPrivatePath();
        launchingPortal=true;
        reviewWorker.execute(() -> {
            final DeviceAdmission.Verdict checked=DeviceAdmission.checkPrivate(admission);
            final NativePinPrompt.PortalAccess decision=checked==DeviceAdmission.Verdict.ALLOW
                    ? NativePinPrompt.portalAccess(candidate,root) : NativePinPrompt.PortalAccess.UNAVAILABLE;
            final long remaining=decision==NativePinPrompt.PortalAccess.BOUND_VERIFIED
                    ? nativeOfflineLeaseRemainingMillis(candidate) : 0;
            final long sampled=SystemClock.elapsedRealtime();
            ui.post(() -> {
                if (requested!=accessEpoch) return;
                launchingPortal=false;
                if (!foregroundForPrivate()) return;
                final DeviceAdmission.Verdict state=checkCurrentScreen(checked);
                if (state!=DeviceAdmission.Verdict.ALLOW) { showAdmissionDenied(state); return; }
                if (decision==NativePinPrompt.PortalAccess.UNBOUND_FIRST_LOGIN) {
                    lockOffline(true);
                    enterPortal(officialEntry,0,0,true);
                } else if (decision==NativePinPrompt.PortalAccess.BOUND_VERIFIED
                        && prior==offlineAttempt && candidate==offlineHandle) {
                    long bound=offlineGate.confine(prior,SystemClock.elapsedRealtime(),sampled,remaining);
                    if (bound>0) enterPortal(officialEntry,candidate,bound,false);
                    else requestUnlock(new PortalTarget(officialEntry));
                } else if (decision==NativePinPrompt.PortalAccess.BOUND_NEEDS_UNLOCK) {
                    requestUnlock(new PortalTarget(officialEntry));
                } else {
                    showOfflineUnavailable("The local account state could not be verified. CUIMS was not opened.");
                }
            });
        });
    }

    private void enterPortal(String entry,long handle,long remaining,boolean unbound) {
        if (!foregroundForPrivate() || !OriginPolicy.initialPortalEntry(entry)
                || DeviceAdmission.checkScreen(admission)!=DeviceAdmission.Verdict.ALLOW) return;
        final PortalPaneLease permit=PortalPaneLease.acquire(handle,SystemClock.elapsedRealtime(),remaining,unbound);
        if (permit==null) {
            lockOffline(true);
            showOfflineUnavailable("Another protected portal session is active or this session expired.");
            return;
        }
        offlineRenderGeneration++;
        uidRevealed=false;
        protectedFocusHandle=0;
        if (editor!=null) editor.close();
        if (academicClear!=null) academicClear.invalidate();
        destroyView(offlineView);
        offlineView=null;
        offlineRoute=null;
        offlineHistory.clear();
        portalUnlock=null;
        portalPermit=permit;
        if (feedback != null) feedback.quiet();
        try { showOfficialPortal(entry); }
        catch (RuntimeException unavailable) {
            if (portal!=null) closePortal(portal,null);
            else {
                permit.revoke();
                portalPermit=null;
                lockOffline(true);
            }
            showOfflineUnavailable("The protected official browser could not be opened.");
            return;
        }
        final WebView view=portal;
        ui.postDelayed(() -> {
            if (portal==view && portalPermit==permit) closePortal(view,null);
        },Math.max(1,permit.remaining(SystemClock.elapsedRealtime())));
    }

    private boolean closeAfterFirstSave(WebView expected,PortalPaneLease permit) {
        // Separate attendance workflow keeps its existing terminal recheck; it
        // does not provide the general section writer's native outcome flag.
        return finishPortalWrite(expected, permit, false, null);
    }

    private boolean finishPortalWrite(WebView expected, PortalPaneLease permit,
                                      boolean afterVerifiedLogin, Boolean confirmed) {
        if (permit == null || permit != portalPermit || expected != portal) return false;
        final boolean openSavedApp = afterVerifiedLogin && Boolean.TRUE.equals(confirmed);
        if (!permit.isFirst() && !openSavedApp) return false;
        closePortal(expected,null);
        recheckPublicWorkspace(openSavedApp);
        if (!openSavedApp && foregroundForPrivate()) {
            String title = Boolean.TRUE.equals(confirmed) ? "CUIMS records saved"
                    : confirmed != null ? "CUIMS save not confirmed" : "CUIMS review ended";
            String message = Boolean.TRUE.equals(confirmed)
                    ? "Use device verification to open your saved academics."
                    : confirmed != null
                        ? "No CUIMS records were confirmed saved. No automatic retry was made."
                        : "Use device verification if a saved account is available. No automatic retry was made.";
            new AlertDialog.Builder(this).setTitle(title).setMessage(message)
                    .setPositiveButton(android.R.string.ok,null).show();
        }
        return true;
    }

    private void recheckPublicWorkspace() { recheckPublicWorkspace(false); }

    private void recheckPublicWorkspace(boolean verifyAfterSync) {
        if (local==null || portal!=null || offlineView!=null || isDestroyed() || isFinishing()) return;
        // This is the same read-only registration probe as on app startup, not a
        // login, an authentication proof, or a claim that a previous write succeeded.
        history.clear();
        suspendColdStart();
        if (show("startup",false)) resolveColdStart(verifyAfterSync);
    }

    private boolean foregroundForPrivate() {
        return resumed && hasWindowFocus() && portal == null && !isFinishing() && !isDestroyed();
    }

    private String appPrivatePath() {
        File directory = getNoBackupFilesDir();
        return directory == null ? null : directory.getAbsolutePath();
    }

    private void showOfflineUnavailable(String message) {
        if (!foregroundForPrivate()) return;
        new AlertDialog.Builder(this).setTitle("Offline account unavailable")
                .setMessage(message).setPositiveButton(android.R.string.ok, null).show();
    }

    private void requestOfflineUnlock() { requestUnlock(null); }

    private void requestUnlock(final PortalTarget target) {
        if (!foregroundForPrivate() || launchingPortal || accountActionActive() || target==null && offlineView!=null) return;
        if (offlineAttempt!=null || offlineView!=null) lockOffline(true);
        portalUnlock=target;
        verifiedMeasure=verifiedRemaining=0;
        final long started = SystemClock.elapsedRealtime();
        final OfflineUnlockGate.Ticket attempt = offlineGate.begin(started);
        if (attempt == null) return;
        // Each attempt owns an independent native handle, never a recycled challenge.
        final long previous = offlineHandle;
        offlineHandle = 0;
        offlineAttempt = attempt;
        checkingOfflineApproval = false;
        offlineVerifier.cancel();
        queueOfflineEnd(previous);
        ui.postDelayed(new Runnable() {
            @Override public void run() {
                if (offlineAttempt==attempt && !offlineGate.currentlyLive(attempt,SystemClock.elapsedRealtime())) {
                    lockOffline(false);
                    showOfflineUnavailable("The device verification attempt expired.");
                }
            }
        }, OFFLINE_PROMPT_WINDOW_MILLIS);
        reviewWorker.execute(new Runnable() {
            @Override public void run() {
                DeviceAdmission.Verdict verdict = DeviceAdmission.checkPrivate(admission);
                long handle = 0, challenge = 0;
                if (verdict == DeviceAdmission.Verdict.ALLOW
                        && offlineGate.requesting(attempt, SystemClock.elapsedRealtime())) {
                    handle = nativeNewOfflineSession();
                    if (handle > 0) {
                        if (registerOfflineHandle(handle)) challenge = target==null ? nativeRequestOfflineUnlock(handle) : nativeRequestPortalUnlock(handle);
                        else {
                            closeOfflineHandleNow(handle);
                            handle = 0;
                        }
                    }
                }
                final DeviceAdmission.Verdict checked = verdict;
                final long opened = handle;
                final long issued = challenge;
                ui.post(new Runnable() {
                    @Override public void run() {
                        long now = SystemClock.elapsedRealtime();
                        if (offlineAttempt != attempt || !foregroundForPrivate()
                                || !offlineGate.requesting(attempt, now)) {
                            queueOfflineEnd(opened);
                            if (offlineAttempt == attempt && !offlineGate.promptPending(attempt, now)) lockOffline(false);
                            return;
                        }
                        DeviceAdmission.Verdict admitted = checkCurrentScreen(checked);
                        if (admitted != DeviceAdmission.Verdict.ALLOW || opened <= 0
                                || !offlineGate.promptReady(attempt, issued, now)) {
                            queueOfflineEnd(opened);
                            lockOffline(false);
                            showOfflineUnavailable(admitted == DeviceAdmission.Verdict.ALLOW
                                    ? "An offline unlock challenge was not available."
                                    : admissionMessage(admitted));
                            return;
                        }
                        offlineHandle = opened;
                        boolean shown = offlineVerifier.start(MainActivity.this, new AndroidDeviceVerifier.Listener() {
                            @Override public void verified(OfflineUnlockGate.Proof proof) {
                                if (offlineAttempt == attempt
                                        && offlineGate.osVerified(attempt,proof,SystemClock.elapsedRealtime())) {
                                    maybeAcceptOffline();
                                }
                            }
                            @Override public void closed() {
                                if (offlineAttempt == attempt) lockOffline(false);
                            }
                        });
                        if (!shown) {
                            lockOffline(false);
                            showOfflineUnavailable("The system device verifier is unavailable.");
                        }
                    }
                });
            }
        });
    }

    private void maybeAcceptOffline() {
        final OfflineUnlockGate.Ticket attempt = offlineAttempt;
        final long handle = offlineHandle;
        if (attempt == null || handle <= 0 || checkingOfflineApproval || !foregroundForPrivate()
                || !offlineGate.verified(attempt, SystemClock.elapsedRealtime())) return;
        checkingOfflineApproval = true;
        reviewWorker.execute(new Runnable() {
            @Override public void run() {
                final DeviceAdmission.Verdict admitted = DeviceAdmission.checkPrivate(admission);
                ui.post(new Runnable() {
                    @Override public void run() {
                        if (attempt != offlineAttempt || handle != offlineHandle) return;
                        checkingOfflineApproval = false;
                        if (!foregroundForPrivate() || !offlineGate.verified(attempt, SystemClock.elapsedRealtime())) return;
                        DeviceAdmission.Verdict verdict = checkCurrentScreen(admitted);
                        final String root = appPrivatePath();
                        if (verdict != DeviceAdmission.Verdict.ALLOW || root == null) {
                            lockOffline(false);
                            showOfflineUnavailable(verdict == DeviceAdmission.Verdict.ALLOW
                                    ? "The app-private account store is unavailable." : admissionMessage(verdict));
                            return;
                        }
                        final OfflineUnlockGate.Claim claim = offlineGate.claim(attempt,true,SystemClock.elapsedRealtime());
                        if (claim == null) return;
                        reviewWorker.execute(new Runnable() {
                            @Override public void run() {
                                if (!offlineGate.accepting(attempt, SystemClock.elapsedRealtime())) return;
                                final boolean accepted=DeviceAdmission.checkScreen(admission)==DeviceAdmission.Verdict.ALLOW
                                        && nativeAcceptVerifiedUnlockWithProof(handle,claim.challenge,root,claim.proof.nativeCode);
                                final NativePinPrompt.Stage stage=accepted ? null
                                        : NativePinPrompt.inspectUnlock(handle,claim.challenge,root);
                                final long remaining=accepted ? nativeOfflineLeaseRemainingMillis(handle) : 0;
                                final long measuredAt=SystemClock.elapsedRealtime();
                                ui.post(() -> {
                                    if (attempt!=offlineAttempt || handle!=offlineHandle || !foregroundForPrivate()) return;
                                    if (accepted) {
                                        publishVerified(attempt,handle,measuredAt,remaining);
                                    } else if (stage!=null && stage.showsPinUi()
                                            && offlineGate.beginAppPin(attempt,SystemClock.elapsedRealtime(),stage.remainingMillis())) {
                                        pinPrompt.showUnlock(stage,() -> appPinCurrent(attempt,handle), ready -> {
                                            if (!ready) { lockOffline(false); return; }
                                            reviewWorker.execute(() -> {
                                                final long left=nativeOfflineLeaseRemainingMillis(handle);
                                                final long sample=SystemClock.elapsedRealtime();
                                                ui.post(() -> publishVerified(attempt,handle,sample,left));
                                            });
                                        });
                                    } else {
                                        lockOffline(false);
                                        showOfflineUnavailable(stage!=null && stage.lockedOut()
                                                ? "The local PIN is temporarily locked."
                                                : "No verified local account could be opened.");
                                    }
                                });
                            }
                        });
                    }
                });
            }
        });
    }

    private boolean appPinCurrent(OfflineUnlockGate.Ticket attempt,long handle) {
        return attempt==offlineAttempt && handle==offlineHandle && resumed && portal==null
                && !isFinishing() && !isDestroyed()
                && offlineGate.appPinPending(attempt,SystemClock.elapsedRealtime())
                && DeviceAdmission.checkScreen(admission)==DeviceAdmission.Verdict.ALLOW
                && (hasWindowFocus() || pinPrompt.ownsFocusedDialog());
    }

    private void publishVerified(OfflineUnlockGate.Ticket attempt,long handle,long measuredAt,long remaining) {
        if (attempt!=offlineAttempt || handle!=offlineHandle || !resumed) return;
        if (remaining<=0 || DeviceAdmission.checkScreen(admission)!=DeviceAdmission.Verdict.ALLOW) {
            lockOffline(false);
            showOfflineUnavailable("No verified local account could be opened.");
            return;
        }
        verifiedMeasure=measuredAt;
        verifiedRemaining=remaining;
        maybePublishVerified();
    }

    private void maybePublishVerified() {
        if (!foregroundForPrivate() || verifiedRemaining<=0) return;
        long measured=verifiedMeasure, remaining=verifiedRemaining;
        verifiedMeasure=verifiedRemaining=0;
        long now=SystemClock.elapsedRealtime();
        OfflineUnlockGate.Ticket attempt=offlineAttempt;
        if (!offlineGate.publish(attempt,true,now,measured,remaining)
                || DeviceAdmission.checkScreen(admission)!=DeviceAdmission.Verdict.ALLOW) {
            lockOffline(false);
            return;
        }
        DocumentProof picker=documentProof;
        if (picker!=null && picker.attempt==attempt) {
            documentProof=null;
            final long handle=offlineHandle;
            if (!nativeVerifyPickerLease(picker.ticket,picker.nonce,handle)) {
                lockOffline(true);
                picker.reply.result(0);
                return;
            }
            documentHandle=handle;
            protectedFocusHandle=handle;
            picker.reply.result(handle);
            ui.postDelayed(() -> {
                if (documentHandle==handle && offlineGate.openTicket(SystemClock.elapsedRealtime())==null)
                    lockOffline(true);
            },Math.max(1,remaining-(now-measured)));
            return;
        }
        PortalTarget target=portalUnlock;
        if (target==null) renderOffline("home",false);
        else enterPortal(target.entry,offlineHandle,remaining-(now-measured),false);
    }

    private boolean privateUiAllowed(long handle) {
        if (handle<=0 || handle!=offlineHandle || !resumed || portal!=null || offlineView==null
                || isFinishing() || isDestroyed() || offlineGate.openTicket(SystemClock.elapsedRealtime())==null
                || DeviceAdmission.checkScreen(admission)!=DeviceAdmission.Verdict.ALLOW) return false;
        return hasWindowFocus() || editor!=null && editor.ownsFocusedDialog()
                || pinPrompt.ownsFocusedDialog() || ownedSecureDialog(privacyDialog)
                || accountActions!=null && accountActions.ownsFocusedDialog()
                || academicClear!=null && academicClear.ownsFocusedDialog();
    }

    private boolean privateWorkerAllowed(long handle) {
        return handle>0 && handle==offlineHandle && handle==protectedFocusHandle && resumed
                && offlineGate.openTicket(SystemClock.elapsedRealtime())!=null
                && DeviceAdmission.checkPrivate(admission)==DeviceAdmission.Verdict.ALLOW;
    }

    private boolean pickerForeground(long h) {
        return h>0 && h==documentHandle && h==offlineHandle && resumed && portal==null
                && !isDestroyed() && !isFinishing() && offlineGate.openTicket(SystemClock.elapsedRealtime())!=null
                && DeviceAdmission.checkScreen(admission)==DeviceAdmission.Verdict.ALLOW
                && (hasWindowFocus() || documents!=null && documents.ownsFocusedDialog());
    }

    private PrivateDocumentController documents() {
        if (documents==null) documents=new PrivateDocumentController(this,new PrivateDocumentController.Host() {
            @Override public long currentOfflineHandle() { return offlineHandle; }
            @Override public long pinAccountForPicker(long h,int operation,int nonce) {
                return operation==PrivateDocumentGuard.EXPORT && privateUiAllowed(h) && !accountActionActive()
                        ? nativePinAccountForPicker(h,operation,nonce) : 0;
            }
            @Override public void requireFreshSameAccount(long ticket,int nonce,PrivateDocumentController.Unlock reply) {
                if (!foregroundForPrivate() || accountActionActive() || documentProof!=null) {
                    reply.result(0);return;
                }
                lockOffline(true);
                requestUnlock(null);
                if (offlineAttempt==null) { reply.result(0);return; }
                documentProof=new DocumentProof(ticket,nonce,offlineAttempt,reply);
            }
            @Override public boolean leaseCurrent(long ticket,int nonce,long h) {
                return h>0 && h==documentHandle && h==protectedFocusHandle && h==offlineHandle && resumed
                        && offlineGate.openTicket(SystemClock.elapsedRealtime())!=null
                        && DeviceAdmission.checkScreen(admission)==DeviceAdmission.Verdict.ALLOW
                        && nativeVerifyPickerLease(ticket,nonce,h);
            }
            @Override public boolean foregroundForPrompt() {
                return foregroundForPrivate() && !accountActionActive();
            }
            @Override public void reevaluateOwnedWindow() { reevaluateSecureFocus(); }
            @Override public void worker(Runnable r) { enqueueNativeCleanup(r); }
            @Override public byte[] exportEncrypted(long h,char[] passphrase) {
                String root=appPrivatePath();
                return root==null || !privateWorkerAllowed(h) ? null : nativeExportEncryptedBackup(h,root,passphrase);
            }
            @Override public void releasePickerTicket(long ticket,int nonce) {
                nativeReleasePickerTicket(ticket,nonce);
                if (documentProof!=null && documentProof.ticket==ticket && documentProof.nonce==nonce) {
                    documentProof=null;
                    lockOffline(true);
                }
                long handle=documentHandle;
                documentHandle=0;
                if (handle>0 && handle==offlineHandle && documentReturnRoute!=null) {
                    final String route=documentReturnRoute;
                    ui.post(() -> {
                        if (handle==offlineHandle && !accountActionActive() && foregroundForPrivate())
                            renderOffline(route,false);
                        else if (handle==offlineHandle) lockOffline(true);
                    });
                }
                documentReturnRoute=null;
            }
            @Override public void status(String text) { notifyPrivate(text); }
        });
        return documents;
    }

    private boolean accountActionActive() { return accountActions!=null && accountActions.active(); }

    private AcademicClearController academicClear() {
        if (academicClear==null) academicClear=new AcademicClearController(new AcademicClearController.Host() {
            @Override public Activity activity() { return MainActivity.this; }
            @Override public boolean visible(long h) { return privateUiAllowed(h) && "settings".equals(offlineRoute); }
            @Override public boolean workerAllowed(long h) { return privateWorkerAllowed(h); }
            @Override public String privateRoot() { return appPrivatePath(); }
            @Override public void reevaluateOwnedWindow() { reevaluateSecureFocus(); }
            @Override public void refreshSettings() {
                editorRefreshPending=true;
                reevaluateSecureFocus();
            }
            @Override public void status(String text) { notifyPrivate(text); }
            @Override public long[] prepare(long h,String root) { return nativePrepareAcademicClear(h,root); }
            @Override public long[] confirm(long h,String root,long ticket) {
                return nativeConfirmAcademicClear(h,root,ticket);
            }
            @Override public void cancel(long h,long ticket) { nativeCancelAcademicClear(h,ticket); }
        },ui,reviewWorker);
        return academicClear;
    }

    private PreviewAccountActions accountActions() {
        if (accountActions==null) accountActions=new PreviewAccountActions(new PreviewAccountActions.Host() {
            @Override public Activity activity() { return MainActivity.this; }
            @Override public boolean foreground() { return foregroundForPrivate(); }
            @Override public boolean privateCurrent(long h) { return privateUiAllowed(h); }
            @Override public boolean privateWorkerAllowed(long h) { return MainActivity.this.privateWorkerAllowed(h); }
            @Override public boolean currentDeviceUnlocked() {
                return DeviceAdmission.checkScreen(admission)==DeviceAdmission.Verdict.ALLOW;
            }
            @Override public long handle() { return offlineHandle; }
            @Override public String privateRoot() { return appPrivatePath(); }
            @Override public void lockAndCloseViews() { lockOffline(true); }
            @Override public void reevaluateFocus() { reevaluateSecureFocus(); }
            @Override public void runWorker(Runnable task) { enqueueNativeCleanup(task); }
            @Override public void status(String text) { notifyPrivate(text); }
            @Override public void refreshLocalRegistration() { recheckPublicWorkspace(); }
            @Override public long prepare(long h,String root) { return nativeStartPreviewReset(h,root); }
            @Override public String describe(long t) { return nativeDescribePreviewReset(t); }
            @Override public boolean first(long t) { return nativeAcceptResetFirst(t); }
            @Override public long finalConfirmation(long t) { return nativeAcceptResetFinal(t); }
            // This short Rust cancellation touches only the ticket table and its
            // atomic live bit. Do not queue it behind a possible active reset.
            @Override public void cancel(long t) { nativeCancelPreviewReset(t); }
            @Override public String finish(long t,long nonce,String root) {
                return nativeFinishPreviewReset(t,nonce,root,true,true,true);
            }
        },ui);
        return accountActions;
    }

    private static boolean ownedSecureDialog(AlertDialog dialog) {
        if (dialog==null || !dialog.isShowing() || dialog.getWindow()==null) return false;
        android.view.Window window=dialog.getWindow();
        return (window.getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)!=0
                && window.getDecorView().isShown() && window.getDecorView().hasWindowFocus();
    }

    private void showPrivacySettings() {
        long handle=offlineHandle;
        final String root=appPrivatePath();
        if (root==null || !"settings".equals(offlineRoute) || !privateUiAllowed(handle)) return;
        final PrivacyMenuChoice[] choices=PrivacyMenuChoice.available(this);
        final CharSequence[] labels=new CharSequence[choices.length];
        for (int i=0;i<choices.length;i++) labels[i]=choices[i].label;
        AlertDialog dialog=new AlertDialog.Builder(this)
                .setTitle("Local account privacy")
                .setItems(labels,(current,index) -> {
                    if (index<0 || index>=choices.length || !privateUiAllowed(handle)) return;
                    PrivacyMenuChoice choice=choices[index];
                    if (choice==PrivacyMenuChoice.SIGN_OUT || choice==PrivacyMenuChoice.RESET) {
                        deferredAccountAction=choice==PrivacyMenuChoice.RESET ? 2 : 1;
                        deferredAccountHandle=handle;
                        reevaluateSecureFocus();
                        return;
                    }
                    final boolean requireStrong=choice==PrivacyMenuChoice.STRONG_ON;
                    if (requireStrong && !PrivacyMenuChoice.canOfferStrong(this)) {
                        notifyPrivate("A strong biometric is not available. Your app PIN remains required.");
                        return;
                    }
                    pinPrompt.showSettings(handle,root,choice.operation,
                            () -> privateUiAllowed(handle) && (!requireStrong || PrivacyMenuChoice.canOfferStrong(this)),
                            done -> {
                                lockOffline(true);
                                notifyPrivate(done ? "PIN preference saved. Unlock again to continue."
                                        : "PIN preference was not confirmed saved.");
                            });
                }).setNegativeButton("Cancel",null).create();
        showOwnedSettingsDialog(dialog);
    }

    private void showInterfaceSounds() {
        final long handle = offlineHandle;
        if (feedback == null || !"settings".equals(offlineRoute) || !hasWindowFocus()
                || privacyDialog != null || !privateUiAllowed(handle) || accountActionActive()) return;
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        int inset = UiChrome.dp(this, 24);
        panel.setPadding(inset, UiChrome.dp(this, 8), inset, UiChrome.dp(this, 8));
        android.widget.Switch toggle = new android.widget.Switch(this);
        toggle.setText("Play interface sounds");
        toggle.setMinHeight(UiChrome.dp(this, 48));
        toggle.setChecked(feedback.enabled());
        toggle.setSaveEnabled(false);
        toggle.setSoundEffectsEnabled(false);
        panel.addView(toggle);
        TextView description = new TextView(this);
        description.setText("Optional feedback for app controls. Quiet mode, Do Not Disturb, system touch sounds and screen reader settings still take priority. No sounds are added to CUIMS.");
        UiChrome.text(description, UiChrome.dialogDark(this), false);
        panel.addView(description);
        android.widget.ScrollView body = new android.widget.ScrollView(this);
        body.addView(panel);
        AlertDialog dialog = new AlertDialog.Builder(this).setTitle("Interface sounds")
                .setView(body).setNegativeButton("Cancel", null).setPositiveButton("Apply", (d, which) -> {
                    if (!privateUiAllowed(handle) || !"settings".equals(offlineRoute)) return;
                    boolean wanted = toggle.isChecked();
                    if (feedback.setEnabled(wanted)) {
                        notifyPrivate(wanted ? "Interface sounds enabled when your device allows." : "Interface sounds off.");
                    } else {
                        notifyPrivate("Interface sound setting could not be changed.");
                    }
                }).create();
        showOwnedSettingsDialog(dialog);
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setSoundEffectsEnabled(false);
        dialog.getButton(AlertDialog.BUTTON_NEGATIVE).setSoundEffectsEnabled(false);
    }

    private void showOwnedSettingsDialog(AlertDialog dialog) {
        privacyDialog=dialog;
        dialog.setOnDismissListener(window -> {
            if (privacyDialog==dialog) privacyDialog=null;
            reevaluateSecureFocus();
        });
        if (dialog.getWindow()!=null) dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        dialog.show();
        if (dialog.getWindow()!=null) {
            dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
            dialog.getWindow().getDecorView().getViewTreeObserver().addOnWindowFocusChangeListener(
                    focused -> reevaluateSecureFocus());
        }
    }

    private void notifyPrivate(String text) {
        if (!isDestroyed() && !isFinishing())
            android.widget.Toast.makeText(this,text,android.widget.Toast.LENGTH_SHORT).show();
    }

    private void copyLocalSyncStatus() {
        final long handle=offlineHandle;
        final long generation=offlineRenderGeneration;
        final String root=appPrivatePath();
        if (root==null || !privateUiAllowed(handle)
                || !("settings".equals(offlineRoute) || "sync".equals(offlineRoute)
                        || "autosync".equals(offlineRoute))) return;
        protectedFocusHandle=handle;
        reviewWorker.execute(() -> {
            String safe=privateWorkerAllowed(handle) ? nativeCopyableSyncStatus(handle,root) : null;
            ui.post(() -> {
                if (!privateUiAllowed(handle) || !hasWindowFocus() || generation!=offlineRenderGeneration) return;
                if (safe==null || safe.isEmpty() || safe.length()>8_192) {
                    notifyPrivate("No confirmed local sync status is available.");
                    return;
                }
                android.content.ClipboardManager clip=getSystemService(android.content.ClipboardManager.class);
                if (clip==null) return;
                android.content.ClipData item=android.content.ClipData.newPlainText("Local CU sync status",safe);
                android.os.PersistableBundle safePreview=new android.os.PersistableBundle();
                safePreview.putBoolean("android.content.extra.IS_SENSITIVE",true);
                item.getDescription().setExtras(safePreview);
                try {
                    clip.setPrimaryClip(item);
                    notifyPrivate("Redacted local sync status copied.");
                } catch (RuntimeException unavailable) {
                    notifyPrivate("The local sync status could not be copied.");
                }
            });
        });
    }

    private EditorController editor() {
        if (editor==null) editor=new EditorController(new EditorController.Host() {
            @Override public Activity activity() { return MainActivity.this; }
            @Override public long currentHandle() { return offlineHandle; }
            @Override public String trustedPrivateRoot() { return appPrivatePath(); }
            @Override public boolean visible(long handle) { return "settings".equals(offlineRoute) && privateUiAllowed(handle); }
            @Override public boolean workerAllowed(long handle) { return privateWorkerAllowed(handle); }
            @Override public void reevaluateOwnedWindow() { reevaluateSecureFocus(); }
            @Override public void actionCue() {
                if (feedback != null && editor != null && editor.ownsFocusedDialog()
                        && privateUiAllowed(offlineHandle)) feedback.play(true);
            }
            @Override public void refreshPrivatePage() {
                editorRefreshPending=true;
                reevaluateSecureFocus();
            }
            @Override public void status(String text) {
                android.widget.Toast.makeText(MainActivity.this,text,android.widget.Toast.LENGTH_SHORT).show();
            }
        },reviewWorker);
        return editor;
    }

    private void reevaluateSecureFocus() {
        // A deferred check admits only the currently showing, focused and secure
        // native sheet. Never treat a generic focus loss as our own window.
        protectedFocusHandle=0;
        ui.post(() -> {
            if (!resumed || isDestroyed() || isFinishing()) return;
            if (accountActions!=null) accountActions.focusChanged();
            if (hasWindowFocus()) {
                maybePublishVerified();
                if (documents!=null) documents.onForeground();
                if (privateUiAllowed(offlineHandle) || pickerForeground(offlineHandle)) {
                    protectedFocusHandle=offlineHandle;
                    if (deferredAccountAction!=0 && deferredAccountHandle==offlineHandle) {
                        int pending=deferredAccountAction;
                        deferredAccountAction=0;
                        deferredAccountHandle=0;
                        accountActions().begin(pending==2);
                    }
                    if (editorRefreshPending) {
                        editorRefreshPending=false;
                        renderOffline(offlineRoute,false);
                    }
                }
                return;
            }
            final long now=SystemClock.elapsedRealtime();
            if (offlineAttempt!=null && offlineGate.promptPending(offlineAttempt,now)) return;
            if (offlineAttempt!=null && offlineGate.appPinPending(offlineAttempt,now)
                    && pinPrompt.ownsFocusedDialog()) return;
            if (privateUiAllowed(offlineHandle) || pickerForeground(offlineHandle)) {
                protectedFocusHandle=offlineHandle;
                return;
            }
            if (offlineAttempt!=null || offlineView!=null) lockOffline(true);
        });
    }

    private void renderOffline(String next, boolean remember) {
        renderOffline(next, remember, 0,false,false);
    }

    private static boolean timeSensitive(String route) {
        return "home".equals(route) || "timetable".equals(route) || route.startsWith("timetable-") || "datesheet".equals(route);
    }

    private void renderOffline(final String next,final boolean remember,final int clockRetries,
                               final boolean revealUid,final boolean tabFeedback) {
        if (revealUid && (!"idcard".equals(next) || !"idcard".equals(offlineRoute))) return;
        if (uidRevealed && !revealUid) {
            // Destroy the old personal DOM before any asynchronous render.
            destroyView(offlineView);
            offlineView=null;
            uidRevealed=false;
        }
        final OfflineUnlockGate.Ticket attempt = offlineGate.openTicket(SystemClock.elapsedRealtime());
        final long handle = offlineHandle;
        final String root = appPrivatePath();
        if (attempt == null || handle <= 0 || root == null || !foregroundForPrivate()
                || !OriginPolicy.isPrivateAccountRoute(next)) {
            lockOffline(true);
            return;
        }
        final long rendering = ++offlineRenderGeneration;
        reviewWorker.execute(new Runnable() {
            @Override public void run() {
                if (!offlineGate.visible(attempt, SystemClock.elapsedRealtime())) return;
                final DeviceAdmission.Verdict verdict = DeviceAdmission.checkPrivate(admission);
                final LocalCivilClock acquired = clockRetries < 2 && verdict == DeviceAdmission.Verdict.ALLOW
                        ? LocalCivilClock.now() : null;
                final String html;
                if (verdict != DeviceAdmission.Verdict.ALLOW) html = null;
                else if (revealUid) html=nativeRevealedIdCard(handle,root,
                        acquired==null ? 0 : acquired.isoDay,acquired==null ? -1 : acquired.minuteOfDay);
                else if ("datesheet".equals(next) && acquired!=null && acquired.epochDay!=null)
                    html=DateSheetClock.documentAt(handle,root,acquired.isoDay,acquired.minuteOfDay,acquired.epochDay.longValue());
                else if (acquired == null) html = nativeOfflineHtml(handle, next, root);
                else html = nativeOfflineHtmlAt(handle, next, root, acquired.isoDay, acquired.minuteOfDay);
                final long remaining = html == null ? 0 : nativeOfflineLeaseRemainingMillis(handle);
                final long measuredAt = SystemClock.elapsedRealtime();
                ui.post(new Runnable() {
                    @Override public void run() {
                        if (attempt != offlineAttempt || handle != offlineHandle || rendering != offlineRenderGeneration) return;
                        long now = SystemClock.elapsedRealtime();
                        long delay = offlineGate.confine(attempt, now, measuredAt, remaining);
                        if (!foregroundForPrivate() || checkCurrentScreen(verdict) != DeviceAdmission.Verdict.ALLOW
                                || html == null || html.isEmpty() || html.length() > MAX_OFFLINE_HTML_UNITS || delay <= 0) {
                            lockOffline(true);
                            showOfflineUnavailable("The private offline view is locked or unavailable.");
                            return;
                        }
                        final LocalCivilClock delivery = timeSensitive(next) ? LocalCivilClock.now() : null;
                        if (timeSensitive(next) && acquired != null && !acquired.sameMinute(delivery)) {
                            // Don't paint a stale Today/upcoming label across a civil minute boundary.
                            if (offlineView != null) offlineView.setVisibility(View.INVISIBLE);
                            renderOffline(next, remember, clockRetries + 1,false,tabFeedback);
                            return;
                        }
                        if (remember && offlineRoute != null && !offlineRoute.equals(next)) {
                            offlineHistory.addLast(offlineRoute);
                            if (offlineHistory.size() > HISTORY_LIMIT) offlineHistory.removeFirst();
                        }
                        offlineRoute=next;
                        uidRevealed=revealUid;
                        presentOfflineHtml(html);
                        protectedFocusHandle=handle;
                        if (tabFeedback) {
                            final WebView rendered=offlineView;
                            ui.post(() -> {
                                if (rendered!=null && rendered==offlineView && rendering==offlineRenderGeneration
                                        && next.equals(offlineRoute) && hasWindowFocus() && privateUiAllowed(handle)
                                        && rendered.isHapticFeedbackEnabled())
                                    rendered.performHapticFeedback(android.view.HapticFeedbackConstants.VIRTUAL_KEY);
                            });
                        }
                        if (delivery != null && delivery.untilMinuteTick < delay) {
                            ui.postDelayed(new Runnable() {
                                @Override public void run() {
                                    if (attempt != offlineAttempt || rendering != offlineRenderGeneration
                                            || !next.equals(offlineRoute) || offlineView == null) return;
                                    if (!offlineGate.visible(attempt, SystemClock.elapsedRealtime())) {
                                        lockOffline(true);
                                        return;
                                    }
                                    offlineView.setVisibility(View.INVISIBLE);
                                    renderOffline(next, false);
                                }
                            }, delivery.untilMinuteTick);
                        }
                        ui.postDelayed(new Runnable() {
                            @Override public void run() {
                                if (attempt == offlineAttempt && offlineGate.openTicket(SystemClock.elapsedRealtime()) == null) {
                                    lockOffline(true);
                                }
                            }
                        }, delay);
                    }
                });
            }
        });
    }

    private void presentOfflineHtml(String html) {
        destroyView(offlineView);
        // The native chrome follows only the renderer's top-level theme, not a student field.
        boolean dark = !html.startsWith("<!doctype html><html lang=\"en\" data-theme=\"light\">");
        offlineView = new WebView(this);
        setupWebView(offlineView, false);
        offlineView.setBackgroundColor(dark ? Color.BLACK : 0xfff6f1e7);
        offlineView.setSaveEnabled(false);
        offlineView.setSaveFromParentEnabled(false);
        if (uidRevealed) {
            offlineView.setLongClickable(false);
            offlineView.setOnLongClickListener(view -> true);
        }
        offlineView.setWebViewClient(new WebViewClient() {
            @Override public WebResourceResponse shouldInterceptRequest(WebView view,WebResourceRequest request) {
                return localPackagedFont(request);
            }
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                if (view != offlineView || !hasWindowFocus() || !request.isForMainFrame()
                        || !request.hasGesture() || request.isRedirect() || !"GET".equals(request.getMethod())) return true;
                if (!privateUiAllowed(offlineHandle)) return true;
                final String destination=request.getUrl().toString();
                if ((OriginPolicy.APP_BASE+"screen/interface-sounds").equals(destination)) {
                    if ("settings".equals(offlineRoute) && !request.isRedirect()) showInterfaceSounds();
                    return true;
                }
                if ((OriginPolicy.APP_BASE+"screen/clear-academic-records").equals(destination)) {
                    if ("settings".equals(offlineRoute) && !accountActionActive()) {
                        localCue(view, request, true);
                        protectedFocusHandle=offlineHandle;
                        academicClear().open(offlineHandle);
                    }
                    return true;
                }
                if ((OriginPolicy.APP_BASE+"screen/copy-sync-status").equals(destination)) {
                    if ("settings".equals(offlineRoute) || "sync".equals(offlineRoute) || "autosync".equals(offlineRoute))
                        localCue(view, request, true);
                    copyLocalSyncStatus();
                    return true;
                }
                final String command=EditorRoutes.command(destination);
                if ("export-backup".equals(command) && "settings".equals(offlineRoute)) {
                    if (!accountActionActive()) {
                        localCue(view, request, true);
                        documentReturnRoute=offlineRoute;
                        if (!documents().startExport()) {
                            documentReturnRoute=null;
                            notifyPrivate("The encrypted backup export was unavailable.");
                        }
                    }
                    return true;
                }
                if ("manage-privacy".equals(command) && "settings".equals(offlineRoute)) {
                    localCue(view, request, true);
                    showPrivacySettings();
                    return true;
                }
                if (EditorRoutes.isDisplayPreferences(command) && "settings".equals(offlineRoute)) {
                    if (!accountActionActive()) {
                        protectedFocusHandle=offlineHandle;
                        if (editor().start(command)) localCue(view, request, true);
                    }
                    return true;
                }
                if ("reveal-uid".equals(command) && "idcard".equals(offlineRoute) && !uidRevealed) {
                    renderOffline("idcard",false,0,true,false);
                    return true;
                }
                if ("hide-uid".equals(command) && "idcard".equals(offlineRoute) && uidRevealed) {
                    renderOffline("idcard",false);
                    return true;
                }
                if ("sync".equals(offlineRoute) || "autosync".equals(offlineRoute)) {
                    String official=OriginPolicy.localAction(destination);
                    if ("portal:students".equals(official)) { openPortal(OriginPolicy.STUDENTS_ENTRY); return true; }
                }
                String route = OriginPolicy.privateAccountRoute(destination);
                if (route!=null) {
                    if (!route.equals(offlineRoute)) localCue(view, request, false);
                    renderOffline(route,true,0,false,PrimaryTabs.changed(offlineRoute,route));
                }
                return true;
            }
        });
        LinearLayout shell = new LinearLayout(this);
        shell.setOrientation(LinearLayout.VERTICAL);
        LinearLayout bar = new LinearLayout(this);
        bar.setGravity(android.view.Gravity.CENTER_VERTICAL);
        bar.setPadding(UiChrome.dp(this, 14), UiChrome.dp(this, 4), UiChrome.dp(this, 10), UiChrome.dp(this, 4));
        bar.setBackgroundColor(dark ? Color.BLACK : 0xfff6f1e7);
        TextView context = new TextView(this);
        context.setText("Offline workspace");
        UiChrome.text(context, dark, false);
        bar.addView(context, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        Button lock = new Button(this);
        lock.setText("Lock");
        lock.setContentDescription("Lock offline account");
        UiChrome.button(lock, dark, false);
        lock.setMinWidth(UiChrome.dp(this, 60));
        lock.setSoundEffectsEnabled(false);
        lock.setOnClickListener(view -> {
            if (feedback != null && resumed && hasWindowFocus() && portal == null) feedback.play(true);
            lockOffline(true);
        });
        bar.addView(lock, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        shell.addView(bar, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        shell.addView(offlineView, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        present(shell);
        offlineView.loadDataWithBaseURL(OriginPolicy.APP_BASE, html, "text/html", "UTF-8", null);
    }

    private boolean registerOfflineHandle(long handle) {
        synchronized (offlineHandlesLock) {
            return !offlineHostRetired && liveOfflineHandles.add(handle);
        }
    }

    private static void closeOfflineHandleNow(long handle) {
        try {
            nativeLockOffline(handle);
        } finally {
            nativeEndOfflineSession(handle);
        }
    }

    private void queueOfflineEnd(final long handle) {
        if (handle <= 0) return;
        synchronized (offlineHandlesLock) {
            if (!liveOfflineHandles.remove(handle)) return;
        }
        enqueueNativeCleanup(new Runnable() {
            @Override public void run() { closeOfflineHandleNow(handle); }
        });
    }

    private void retireOfflineHost() {
        final Long[] orphans;
        synchronized (offlineHandlesLock) {
            offlineHostRetired = true;
            orphans = liveOfflineHandles.toArray(new Long[0]);
            liveOfflineHandles.clear();
        }
        for (final long handle : orphans) {
            enqueueNativeCleanup(new Runnable() {
                @Override public void run() { closeOfflineHandleNow(handle); }
            });
        }
    }

    private void lockOffline(boolean restorePublic) {
        if (portal!=null && portalPermit!=null) {
            closePortal(portal,null);
            return;
        }
        if (accountActions!=null) accountActions.privateLeaseRevoked();
        portalUnlock=null;
        verifiedMeasure=verifiedRemaining=0;
        protectedFocusHandle=0;
        uidRevealed=false;
        editorRefreshPending=false;
        deferredAccountAction=0;
        deferredAccountHandle=0;
        if (privacyDialog!=null) {
            AlertDialog last=privacyDialog;
            privacyDialog=null;
            last.setOnDismissListener(null);
            last.dismiss();
        }
        if (editor!=null) editor.close();
        if (academicClear!=null) academicClear.invalidate();
        pinPrompt.cancel();
        final long handle = offlineHandle;
        final DocumentProof picker=documentProof;
        documentProof=null;
        documentHandle=0;
        offlineHandle = 0;
        offlineAttempt = null;
        checkingOfflineApproval = false;
        offlineRenderGeneration++;
        offlineGate.lock();
        offlineVerifier.cancel();
        boolean hadPrivate = offlineView != null || offlineRoute != null;
        destroyView(offlineView);
        offlineView = null;
        offlineRoute = null;
        offlineHistory.clear();
        queueOfflineEnd(handle);
        if (documents!=null) documents.revokePrivateView();
        if (picker!=null) picker.reply.result(0);
        if (restorePublic && hadPrivate && portal == null && local != null && !isDestroyed() && !isFinishing()) {
            present(local);
        }
    }

    private DeviceAdmission.Verdict checkCurrentScreen(DeviceAdmission.Verdict initial) {
        return initial == DeviceAdmission.Verdict.ALLOW ? DeviceAdmission.checkScreen(admission) : initial;
    }

    private static String admissionMessage(DeviceAdmission.Verdict verdict) {
        if (verdict == DeviceAdmission.Verdict.LOCKED) return "Private CUIMS features need an unlocked device.";
        if (verdict == DeviceAdmission.Verdict.INSECURE) return "This device is not eligible for private CUIMS features.";
        return "The device state could not be checked. Private CUIMS features were not opened.";
    }

    private void showAdmissionDenied(DeviceAdmission.Verdict verdict) {
        new AlertDialog.Builder(this)
                .setTitle("Private CUIMS unavailable")
                .setMessage(admissionMessage(verdict))
                .setPositiveButton(android.R.string.ok, null)
                .show();
    }

    private void showOfficialPortal(String officialEntry) {
        portal = new WebView(this);
        setupWebView(portal, true);
        // No JS interface or credential access. Only fixed packaged capture
        // code is evaluated on a committed official document for this explicit
        // user-opened Login or Sync visit, or on an explicit review tap.
        portal.setSaveEnabled(false);
        portal.setWebChromeClient(new LeastPrivilegeChromeClient());
        portal.setWebViewClient(new OfficialPortalClient());
        reviewScript = readCaptureScript("cuims_attendance_capture.js");
        portalSections.attach(portal, readCaptureScript("cuims_visible_section.js"));
        attendanceSession=nativeNewAttendanceSession();
        reviewGate.open(portal,attendanceSession,resumed);
        present(portalLayout());
        updateReviewControls("Sign in on CUIMS yourself. After verification, CUIMS sync saves supported records on this device.");
        portal.loadUrl(officialEntry);
    }

    private View portalLayout() {
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        boolean dark = UiChrome.dialogDark(this);
        LinearLayout controls = new LinearLayout(this);
        controls.setOrientation(LinearLayout.VERTICAL);
        controls.setPadding(UiChrome.dp(this, 8), UiChrome.dp(this, 8), UiChrome.dp(this, 8), UiChrome.dp(this, 6));
        controls.setBackgroundColor(UiChrome.surface(dark));
        TextView caption = new TextView(this);
        caption.setText("CUIMS · Secure sign-in");
        UiChrome.text(caption, dark, true);
        caption.setPadding(UiChrome.dp(this, 4), 0, UiChrome.dp(this, 4), 0);
        controls.addView(caption);
        reviewStatus = new TextView(this);
        UiChrome.text(reviewStatus, dark, false);
        reviewStatus.setPadding(UiChrome.dp(this, 4), 0, UiChrome.dp(this, 4), UiChrome.dp(this, 6));
        reviewStatus.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        controls.addView(reviewStatus, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        reviewButton = toolbarButton(actions, "Review attendance", "Review visible attendance", false, new View.OnClickListener() {
            @Override public void onClick(View view) { reviewAttendance(); }
        });
        confirmButton = toolbarButton(actions, "Save locally", "Save reviewed rows on this device", true, new View.OnClickListener() {
            @Override public void onClick(View view) { confirmAttendance(); }
        });
        cancelButton = toolbarButton(actions, "Close review", "Close attendance review and return", false, new View.OnClickListener() {
            @Override public void onClick(View view) { cancelAttendance(); }
        });
        // Keep the legacy review implementation for compatibility, but this
        // login surface exposes no manual entry/review/save workflow.
        actions.setVisibility(View.GONE);
        controls.addView(actions, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        View sectionControls = portalSections.controls();
        sectionControls.setVisibility(View.GONE);
        controls.addView(sectionControls, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        LinearLayout exit = new LinearLayout(this);
        toolbarButton(exit, "Back to app", "Close CUIMS and return to the app", false,
                view -> closePortal(portal, null));
        controls.addView(exit);
        android.widget.ScrollView chrome = new android.widget.ScrollView(this) {
            @Override protected void onMeasure(int width, int height) {
                int available = View.MeasureSpec.getSize(height);
                if (View.MeasureSpec.getMode(height) != View.MeasureSpec.UNSPECIFIED && available > 0) {
                    // Leave space for the official document and review, even at large text sizes or with the IME.
                    height = View.MeasureSpec.makeMeasureSpec(available / 2, View.MeasureSpec.AT_MOST);
                }
                super.onMeasure(width, height);
            }
        };
        chrome.addView(controls);
        page.addView(chrome, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        portalBody = new FrameLayout(this);
        portalBody.addView(portal, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        syncCover = new LinearLayout(this);
        syncCover.setOrientation(LinearLayout.VERTICAL);
        syncCover.setGravity(android.view.Gravity.CENTER);
        syncCover.setPadding(UiChrome.dp(this,24), UiChrome.dp(this,24), UiChrome.dp(this,24), UiChrome.dp(this,24));
        syncCover.setBackgroundColor(UiChrome.surface(dark));
        syncCover.setClickable(true);
        syncCover.setFocusable(true);
        syncTitle = new TextView(this);
        UiChrome.text(syncTitle, dark, true);
        syncTitle.setGravity(android.view.Gravity.CENTER);
        syncCover.addView(syncTitle);
        syncSpinner = new android.widget.ProgressBar(this);
        syncSpinner.setIndeterminate(true); // No guessed percentage or fabricated progress.
        syncCover.addView(syncSpinner);
        syncMessage = new TextView(this);
        UiChrome.text(syncMessage, dark, false);
        syncMessage.setGravity(android.view.Gravity.CENTER);
        syncMessage.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        syncMessage.setPadding(0, UiChrome.dp(this,16), 0, UiChrome.dp(this,16));
        syncCover.addView(syncMessage);
        syncRetry = new Button(this);
        syncRetry.setText("Retry sync");
        syncRetry.setSoundEffectsEnabled(false);
        UiChrome.button(syncRetry, dark, true);
        syncRetry.setOnClickListener(view -> portalSections.syncFromButton());
        syncCover.addView(syncRetry);
        syncCover.setVisibility(View.GONE);
        portalBody.addView(syncCover, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        page.addView(portalBody, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        return page;
    }

    private void showSyncPresentation(PortalSections.Presentation state, String message) {
        if (syncCover == null || portal == null) return;
        boolean signIn = state == PortalSections.Presentation.SIGN_IN;
        syncCover.setVisibility(signIn ? View.GONE : View.VISIBLE);
        // Only a native cover hides authenticated content from touch/a11y.
        // WebView itself stays active to finish its official read-only load.
        portal.setImportantForAccessibility(signIn ? View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
                : View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        if (!signIn) syncCover.bringToFront();
        boolean blocked = state == PortalSections.Presentation.BLOCKED;
        syncSpinner.setVisibility(blocked ? View.GONE : View.VISIBLE);
        syncRetry.setVisibility(blocked ? View.VISIBLE : View.GONE);
        syncTitle.setText(blocked ? "Sync could not finish"
                : state == PortalSections.Presentation.SAVING ? "Saving your CUIMS records"
                : state == PortalSections.Presentation.CONFIRMING ? "Confirming your account"
                : state == PortalSections.Presentation.COLLECTING ? "Syncing CUIMS records" : "Connecting to CUIMS");
        if (message != null) {
            syncMessage.setText(message);
            if (reviewStatus != null) reviewStatus.setText(message);
        }
    }

    private Button toolbarButton(LinearLayout group, String title, String description,
                                 boolean emphasis, View.OnClickListener listener) {
        Button button = new Button(this);
        button.setText(title);
        button.setContentDescription(description);
        UiChrome.button(button, UiChrome.dialogDark(this), emphasis);
        button.setSoundEffectsEnabled(false); // Never add cues around the official sign-in pane.
        button.setOnClickListener(listener);
        group.addView(button, UiChrome.actionSlot(group));
        return button;
    }

    private void updateReviewControls(String status) {
        if (portal == null || reviewButton == null) return;
        String location = portal.getUrl();
        reviewButton.setEnabled(reviewScript != null && reviewGate.canReview(portal, location));
        boolean reviewed = !sectionOverlay && reviewGate.canConfirm(portal, location) && reviewView != null;
        confirmButton.setVisibility(reviewed ? View.VISIBLE : View.GONE);
        confirmButton.setEnabled(reviewed);
        cancelButton.setVisibility(reviewGate.hasPending() || (reviewView != null && !sectionOverlay)
                ? View.VISIBLE : View.GONE);
        if (status != null) reviewStatus.setText(status);
    }

    private String readCaptureScript(String packagedName) {
        try (InputStream in = getAssets().open(packagedName)) {
            return readPackagedCapture(in);
        } catch (IOException unavailable) {
            return null;
        }
    }

    // Only called with an APK AssetManager stream. Kept separate so the exact
    // inclusive byte limit and fail-closed oversized result are regression tested.
    private static String readPackagedCapture(InputStream in) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        byte[] chunk = new byte[4096];
        for (int count; (count = in.read(chunk)) != -1; ) {
            if (bytes.size() + count > MAX_SCRIPT_BYTES) return null;
            bytes.write(chunk, 0, count);
        }
        return bytes.size() == 0 ? null : new String(bytes.toByteArray(), StandardCharsets.UTF_8);
    }

    private static boolean haveCapture(String wire) {
        return wire != null && wire.length() >= 2 && wire.length() <= MAX_CAPTURE_UNITS
                && wire.charAt(0) == '"' && wire.charAt(wire.length() - 1) == '"';
    }

    private boolean activePane(WebView expected) {
        final PortalPaneLease permit=portalPermit;
        return expected!=null && expected==portal && resumed && hasWindowFocus() && !isFinishing()
                && !isDestroyed() && permit!=null && permit.remaining(SystemClock.elapsedRealtime())>0
                && DeviceAdmission.checkScreen(admission)==DeviceAdmission.Verdict.ALLOW;
    }

    private void denyAttendance(WebView expected, DeviceAdmission.Verdict verdict) {
        if (!activePane(expected)) return;
        cancelAttendanceWithStatus(admissionMessage(verdict));
        if (verdict == DeviceAdmission.Verdict.INSECURE) {
            closePortal(expected, null);
            showAdmissionDenied(verdict);
        }
    }

    private boolean captureCurrent(WebView expected, AttendanceReviewGate.Ticket ticket, boolean save) {
        if (!activePane(expected)) return false;
        return save ? reviewGate.confirming(ticket, expected, expected.getUrl())
                : reviewGate.reading(ticket, expected, expected.getUrl());
    }

    private void authorizedCapture(final WebView expected, final AttendanceReviewGate.Ticket ticket,
                                   final boolean save, final ValueCallback<String> callback) {
        reviewWorker.execute(new Runnable() {
            @Override public void run() {
                final DeviceAdmission.Verdict checked = DeviceAdmission.checkPrivate(admission);
                ui.post(new Runnable() {
                    @Override public void run() {
                        if (!captureCurrent(expected, ticket, save) || reviewScript == null) return;
                        DeviceAdmission.Verdict verdict = checkCurrentScreen(checked);
                        if (verdict != DeviceAdmission.Verdict.ALLOW) {
                            denyAttendance(expected, verdict);
                            return;
                        }
                        expected.evaluateJavascript(reviewScript, callback);
                    }
                });
            }
        });
    }

    private void reviewAttendance() {
        final WebView expected = portal;
        if (!activePane(expected) || reviewScript == null) return;
        portalSections.stopForOtherReview();
        final AttendanceReviewGate.Ticket ticket = reviewGate.beginReview(expected, expected.getUrl());
        if (ticket == null) return;
        clearReviewView();
        updateReviewControls("Reading the visible official page for review. Nothing is saved by Review.");
        authorizedCapture(expected, ticket, false, new ValueCallback<String>() {
            @Override public void onReceiveValue(final String wire) {
                if (!activePane(expected) || !reviewGate.reading(ticket, expected, expected.getUrl())) return;
                if (!haveCapture(wire)) {
                    cancelAttendanceWithStatus("No supported attendance snapshot was available on this page.");
                    return;
                }
                reviewWorker.execute(new Runnable() {
                    @Override public void run() {
                        final DeviceAdmission.Verdict now = DeviceAdmission.checkScreen(admission);
                        if (now != DeviceAdmission.Verdict.ALLOW) {
                            ui.post(new Runnable() {
                                @Override public void run() {
                                    if (captureCurrent(expected, ticket, false)) denyAttendance(expected, now);
                                }
                            });
                            return;
                        }
                        final String html = reviewGate.preview(ticket, wire);
                        ui.post(new Runnable() {
                            @Override public void run() {
                                if (!activePane(expected) || !reviewGate.sameDocument(ticket, expected, expected.getUrl())) return;
                                if (html != null && reviewGate.showPreview(ticket, expected, expected.getUrl())) {
                                    showReviewHtml(html);
                                    updateReviewControls("Review the selected rows. Save is a separate action.");
                                } else {
                                    updateReviewControls("Review unavailable. Open visible attendance for the verified local account.");
                                }
                            }
                        });
                    }
                });
            }
        });
    }

    private void confirmAttendance() {
        final WebView expected = portal;
        final PortalPaneLease grant=portalPermit;
        if (!activePane(expected) || reviewView == null || reviewScript == null) return;
        final AttendanceReviewGate.Ticket ticket = reviewGate.beginConfirm(expected, expected.getUrl());
        if (ticket == null) return;
        updateReviewControls("Rechecking the page. Closing this panel does not undo a Save already accepted.");
        authorizedCapture(expected, ticket, true, new ValueCallback<String>() {
            @Override public void onReceiveValue(final String freshWire) {
                if (!activePane(expected) || !reviewGate.confirming(ticket, expected, expected.getUrl())) return;
                if (!haveCapture(freshWire)) {
                    cancelAttendanceWithStatus("The current page could not be checked. Start a new review.");
                    return;
                }
                File directory = getNoBackupFilesDir();
                if (directory == null) {
                    cancelAttendanceWithStatus("The app-private store is unavailable.");
                    return;
                }
                final String noBackupDirectory = directory.getAbsolutePath();
                reviewWorker.execute(new Runnable() {
                    @Override public void run() {
                        final DeviceAdmission.Verdict now = DeviceAdmission.checkPrivate(admission);
                        if (now != DeviceAdmission.Verdict.ALLOW) {
                            ui.post(new Runnable() {
                                @Override public void run() {
                                    if (captureCurrent(expected, ticket, true)) denyAttendance(expected, now);
                                }
                            });
                            return;
                        }
                        final String html = reviewGate.confirm(ticket, freshWire, noBackupDirectory);
                        ui.post(new Runnable() {
                            @Override public void run() {
                                if (closeAfterFirstSave(expected,grant)) return;
                                if (!activePane(expected) || !reviewGate.showResult(ticket, expected, expected.getUrl())) return;
                                if (html != null) {
                                    showReviewHtml(html);
                                    updateReviewControls("See the save result below.");
                                } else {
                                    clearReviewView();
                                    updateReviewControls("Save outcome could not be confirmed. No automatic retry was attempted.");
                                }
                            }
                        });
                    }
                });
            }
        });
    }

    private void showReviewHtml(String html) {
        clearReviewView();
        reviewView = new WebView(this);
        setupWebView(reviewView, false);
        reviewView.setSaveEnabled(false);
        reviewView.setBackgroundColor(UiChrome.dialogDark(this) ? Color.BLACK : 0xfff6f1e7);
        reviewView.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                return true;
            }
        });
        // Leave the exact official document intact below the offline review so
        // explicit Save can re-capture it. It isn't touchable through the panel.
        portal.clearFocus();
        portal.setEnabled(false);
        portal.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        reviewView.setFocusableInTouchMode(true);
        portalBody.addView(reviewView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        reviewView.requestFocus();
        reviewView.loadDataWithBaseURL(OriginPolicy.APP_BASE, html, "text/html", "UTF-8", null);
    }

    private void clearReviewView() {
        if (reviewView != null) destroyView(reviewView);
        reviewView = null;
        sectionOverlay = false;
        if (portal != null) {
            portal.setEnabled(true);
            boolean covered = syncCover != null && syncCover.getVisibility() == View.VISIBLE;
            portal.setImportantForAccessibility(covered ? View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
                    : View.IMPORTANT_FOR_ACCESSIBILITY_AUTO);
        }
    }

    private void cancelAttendance() {
        cancelAttendanceWithStatus(reviewGate.isWriting()
                ? "Panel closed. Closing it does not undo a Save already accepted."
                : "Review closed. Select Review to read the current page again.");
    }

    private void cancelAttendanceWithStatus(String status) {
        reviewGate.cancel();
        clearReviewView();
        updateReviewControls(status);
    }

    private void officialNavigation(WebView expected, String url) {
        if (portal != expected) return;
        reviewGate.started(expected, url);
        portalSections.navigationStarted(expected, url);
        clearReviewView();
        updateReviewControls(null);
    }

    private static final class LeastPrivilegeChromeClient extends WebChromeClient {
        @Override
        public void onPermissionRequest(PermissionRequest request) {
            request.deny();
        }

        @Override
        public void onGeolocationPermissionsShowPrompt(String origin, GeolocationPermissions.Callback callback) {
            callback.invoke(origin, false, false);
        }

        @Override
        public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback, FileChooserParams params) {
            callback.onReceiveValue(null);
            return true;
        }
    }

    private void closePortal(WebView expected, String status) {
        if (expected != portal || expected == null) return;
        PortalPaneLease permit=portalPermit;
        portalPermit=null;
        attendanceSession=0;
        if (permit!=null) permit.revoke();
        reviewGate.close();
        portalSections.close();
        clearReviewView();
        portal = null;
        portalBody = null;
        syncCover = null;
        syncTitle = syncMessage = null;
        syncSpinner = null;
        syncRetry = null;
        reviewButton = confirmButton = cancelButton = null;
        reviewStatus = null;
        reviewScript = null;
        destroyView(expected);
        lockOffline(false);
        if (local!=null && !isFinishing() && !isDestroyed()) {
            present(local);
            if (status!=null) show(status,true);
        }
    }

    private void portalError(WebView expected, String status) {
        // Queue disposal after the callback returns, even if already on the UI
        // thread. A stale callback cannot close a newly opened portal.
        ui.post(new Runnable() {
            @Override
            public void run() {
                closePortal(expected, status);
            }
        });
    }

    private void present(View content) {
        if (content.getParent() instanceof ViewGroup) ((ViewGroup) content.getParent()).removeView(content);
        FrameLayout insetsHost = new FrameLayout(this);
        insetsHost.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                if (android.os.Build.VERSION.SDK_INT >= 30) {
                    android.graphics.Insets safe = insets.getInsets(
                            WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                    view.setPadding(safe.left, safe.top, safe.right, safe.bottom);
                } else {
                    applyLegacyInsets(view, insets);
                }
                return insets;
            }
        });
        insetsHost.addView(content, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        setContentView(insetsHost);
        insetsHost.requestApplyInsets();
    }

    @SuppressWarnings("deprecation")
    private static void applyLegacyInsets(android.view.View view, WindowInsets insets) {
        view.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
    }

    private final class OfficialPortalClient extends WebViewClient {
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            if (!request.isForMainFrame()) return false;
            String url = request.getUrl().toString();
            officialNavigation(view, url);
            if (OriginPolicy.portalPage(url)) return false;
            portalError(view, "portal-blocked");
            return true;
        }

        @Override
        public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            if (request.isForMainFrame() && !OriginPolicy.portalPage(request.getUrl().toString())) {
                portalError(view, "portal-blocked");
                return blocked();
            }
            return null;
        }

        @Override
        public void onPageStarted(WebView view, String url, android.graphics.Bitmap icon) {
            // WebView callback visibility differs for redirects and POST. Never
            // add a JavaScript interface; keep explicit capture scoped to the
            // current committed official top-level document.
            officialNavigation(view, url);
            if (!OriginPolicy.portalPage(url)) {
                view.stopLoading();
                portalError(view, "portal-blocked");
            }
        }

        @Override
        public void onPageCommitVisible(WebView view, String url) {
            if (portal != view || !url.equals(view.getUrl())) return;
            reviewGate.visible(view, url);
            portalSections.visible(view, url);
            updateReviewControls(null);
        }

        @Override
        public void onPageFinished(WebView view, String url) {
            if (portal == view) portalSections.finished(view, url);
        }

        @Override
        public void doUpdateVisitedHistory(WebView view, String url, boolean reload) {
            if (portal == view) portalSections.historyMoved(view, url, reload);
            if (portal == view && reviewGate.historyMoved(view, url, reload)) {
                clearReviewView();
                updateReviewControls(null);
            }
        }

        @Override
        public void onReceivedSslError(WebView view, SslErrorHandler handler, SslError error) {
            handler.cancel();
            portalError(view, "portal-blocked");
        }

        @Override
        public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
            if (request.isForMainFrame()) portalError(view, "portal-unavailable");
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent ignored) {
        if (documents!=null && documents.onActivityResult(requestCode,resultCode,ignored)) return;
        if (accountActions!=null && accountActions.receiveOsResult(requestCode,resultCode)) return;
        if (offlineVerifier.receiveCredentialResult(requestCode, resultCode)) return;
        super.onActivityResult(requestCode, resultCode, ignored);
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) resolveColdStart(); else suspendColdStart();
        if (!hasFocus) {
            if (feedback != null) feedback.quiet();
            protectedFocusHandle=0;
            if (accountActions!=null) accountActions.rawFocusLost();
            accessEpoch++;
            launchingPortal=false;
            if (portal!=null) closePortal(portal,null);
            portalSections.pause();
            reevaluateSecureFocus();
            return;
        }
        portalSections.resume();
        maybeAcceptOffline();
        maybePublishVerified();
        reevaluateSecureFocus();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (accountActionActive()) { accountActions.cancelPending(); return; }
        if (offlineView!=null || offlineRoute!=null) {
            if (offlineHistory.isEmpty()) lockOffline(true);
            else renderOffline(offlineHistory.removeLast(), false);
            return;
        }
        // Returning portal panes hold an offline authorization ticket as well.
        // In both first-login and returning panes, Back cancels the visible
        // review first; it does not implicitly abandon the current portal.
        if (portal != null) {
            if (portalSections.hasActiveReview()) portalSections.stopForOtherReview();
            else if (reviewGate.hasPending() || reviewView != null) cancelAttendance();
            else closePortal(portal, null);
            return;
        }
        if (offlineAttempt != null) {
            lockOffline(false);
            return;
        }
        if (local != null && !history.isEmpty()) {
            show(history.removeLast(), false);
            return;
        }
        super.onBackPressed();
    }

    private static void destroyView(WebView view) {
        if (view == null) return;
        if (view.getParent() instanceof ViewGroup) ((ViewGroup) view.getParent()).removeView(view);
        view.stopLoading();
        view.destroy();
    }

    @Override
    protected void onPause() {
        resumed = false;
        if (feedback != null) feedback.pause();
        suspendColdStart();
        if (documents!=null) documents.onPause();
        if (accountActions!=null) accountActions.onPause();
        accessEpoch++;
        launchingPortal = false;
        if (portal!=null) closePortal(portal,null);
        boolean ownPrompt = offlineGate.pauseForOwnPrompt(offlineAttempt, SystemClock.elapsedRealtime());
        if (!ownPrompt || offlineView != null) lockOffline(true);
        reviewGate.foreground(false);
        portalSections.pause();
        clearReviewView();
        updateReviewControls("The app was backgrounded. Review the current page again.");
        if (portal != null) portal.onPause();
        if (local != null) local.onPause();
        super.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        resumed = true;
        if (feedback != null) feedback.resume();
        resolveColdStart();
        if (documents!=null) documents.onForeground();
        if (accountActions!=null) accountActions.onForeground();
        reviewGate.foreground(true);
        if (portal != null) portal.onResume();
        if (local != null) local.onResume();
        portalSections.resume();
        updateReviewControls(null);
        maybeAcceptOffline();
        maybePublishVerified();
    }

    @Override
    protected void onDestroy() {
        resumed = false;
        if (feedback != null) feedback.pause();
        if (documents!=null) documents.onDestroy();
        if (accountActions!=null) accountActions.cancelPending();
        accessEpoch++;
        launchingPortal = false;
        PortalPaneLease permit=portalPermit;
        portalPermit=null;
        attendanceSession=0;
        if (permit!=null) permit.revoke();
        reviewGate.close();
        portalSections.destroy();
        lockOffline(false);
        retireOfflineHost();
        reviewWorker.shutdown(); // Drain the queued native session closes; stale work is disarmed.
        clearReviewView();
        destroyView(portal);
        destroyView(local);
        portal = null;
        local = null;
        super.onDestroy();
    }
}
