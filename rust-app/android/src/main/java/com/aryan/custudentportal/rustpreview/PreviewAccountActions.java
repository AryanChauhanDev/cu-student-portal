package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Handler;
import android.os.SystemClock;
import android.view.Window;
import android.view.WindowManager;
import java.lang.reflect.Method;

/** Android UI and documented WebView cleanup only. Destructive scope and receipts are Rust-owned. */
final class PreviewAccountActions {
    interface Host {
        Activity activity();
        boolean foreground();
        boolean privateCurrent(long handle);
        boolean privateWorkerAllowed(long handle);
        boolean currentDeviceUnlocked();
        long handle();
        String privateRoot();
        void lockAndCloseViews();
        void reevaluateFocus();
        void runWorker(Runnable task);
        void status(String text);
        default void refreshLocalRegistration() {}
        long prepare(long handle,String path);
        String describe(long ticket);
        boolean first(long ticket);
        long finalConfirmation(long ticket);
        void cancel(long ticket);
        String finish(long ticket,long nonce,String path);
    }
    private enum Phase { PREPARE,FIRST,RECHECK_FIRST,FINAL,RECHECK_FINAL,OS,VERIFIED,CLEANUP,FINISH }
    private static final long FLOW_MILLIS=120_000;
    private static final class Job {
        final boolean reset;
        final long until;
        final Method clearApi;
        final PortalPaneLease.Maintenance maintenance;
        final String path;
        volatile Phase phase=Phase.PREPARE;
        volatile boolean canFinish;
        boolean clearStarted,clearCompleted;
        long ticket,nonce,verifiedUntil;
        Job(boolean reset,Method clearApi,PortalPaneLease.Maintenance maintenance,String path) {
            this.reset=reset; this.clearApi=clearApi; this.maintenance=maintenance; this.path=path;
            this.until=SystemClock.elapsedRealtime()+FLOW_MILLIS;
        }
    }

    private final Host host;
    private final Handler ui;
    private final AndroidDeviceVerifier verifier=new AndroidDeviceVerifier();
    private volatile Job active;
    private AlertDialog dialog;
    PreviewAccountActions(Host host,Handler ui) { this.host=host; this.ui=ui; }

    boolean active() { return active!=null; }
    boolean ownsFocusedDialog() {
        if (dialog==null || !dialog.isShowing() || dialog.getWindow()==null) return false;
        final Window window=dialog.getWindow();
        return (window.getAttributes().flags & WindowManager.LayoutParams.FLAG_SECURE)!=0
                && window.getDecorView().hasWindowFocus();
    }
    boolean ownsSystemVerification() {
        Job j=active;
        return j!=null && live(j) && (j.phase==Phase.OS || j.phase==Phase.VERIFIED && SystemClock.elapsedRealtime()<j.verifiedUntil);
    }
    boolean receiveOsResult(int request,int result) {
        return verifier.receiveCredentialResult(request,result);
    }
    private boolean live(Job j) { return active==j && SystemClock.elapsedRealtime()<j.until; }

    void begin(boolean reset) {
        final long handle=host.handle();
        final String path=host.privateRoot();
        if (active!=null || path==null || !host.foreground() || !host.privateCurrent(handle)) return;
        final Method clearApi=PreviewBrowserData.supportedCleanup();
        if (clearApi==null) {
            host.status("This build or WebView cannot confirm full browser clearing. Your local records were not removed.");
            return;
        }
        final PortalPaneLease.Maintenance maintenance=PortalPaneLease.reserveMaintenance();
        if (maintenance==null) { host.status("Another portal session is active."); return; }
        final Job j=new Job(reset,clearApi,maintenance,path);
        active=j;
        ui.postDelayed(() -> {
            if (j==active && !live(j)) cancelWith(j,"The account action expired. No successful reset is recorded.");
        },FLOW_MILLIS);
        if (!reset) {
            j.phase=Phase.FIRST;
            show(j,"Sign out of this preview?","Clears this preview's portal cookies, cache and site storage. Saved academic records, the local app PIN and backups are kept.",
                    "Sign out",() -> {
                        if (!live(j) || !host.privateCurrent(handle)) { cancelWith(j,null); return; }
                        j.phase=Phase.CLEANUP;
                        host.lockAndCloseViews();
                        beginClear(j);
                    });
            return;
        }
        host.runWorker(() -> {
            long ticket=live(j) && host.privateWorkerAllowed(handle)
                    ? host.prepare(handle,path) : 0;
            String description=ticket>0 ? host.describe(ticket) : null;
            ui.post(() -> {
                if (!live(j) || !host.privateCurrent(handle) || ticket<=0 || description==null
                        || description.isEmpty() || description.length()>1800) {
                    if (ticket>0) host.cancel(ticket);
                    cancelWith(j,"A scoped reset could not be prepared.");
                    return;
                }
                j.ticket=ticket;
                j.phase=Phase.FIRST;
                show(j,"Review the preview reset",description,"Review final confirmation",
                        () -> first(j,handle));
            });
        });
    }

    private void first(Job j,long handle) {
        if (!live(j) || j.phase!=Phase.FIRST || !host.privateCurrent(handle)) { cancelWith(j,null); return; }
        j.phase=Phase.RECHECK_FIRST;
        host.runWorker(() -> {
            boolean approved=live(j) && host.privateWorkerAllowed(handle) && host.first(j.ticket);
            ui.post(() -> {
                if (!live(j) || !approved || !host.privateCurrent(handle)) { cancelWith(j,null); return; }
                j.phase=Phase.FINAL;
                show(j,"Permanently reset this preview account?",
                        "This removes the saved preview account and its device-only records. CUIMS records, exported backup files and the separate legacy CU app are not affected.",
                        "Reset this preview account",() -> finalConfirmation(j,handle));
            });
        });
    }

    private void finalConfirmation(Job j,long handle) {
        if (!live(j) || j.phase!=Phase.FINAL || !host.privateCurrent(handle)) { cancelWith(j,null); return; }
        j.phase=Phase.RECHECK_FINAL;
        host.runWorker(() -> {
            long nonce=live(j) && host.privateWorkerAllowed(handle) ? host.finalConfirmation(j.ticket) : 0;
            ui.post(() -> {
                if (!live(j) || nonce<=0 || !host.privateCurrent(handle)) { cancelWith(j,null); return; }
                j.nonce=nonce;
                j.phase=Phase.OS;
                host.lockAndCloseViews();
                if (!verifier.start(host.activity(),new AndroidDeviceVerifier.Listener() {
                    @Override public void verified(OfflineUnlockGate.Proof ignoredType) {
                        if (!live(j) || j.phase!=Phase.OS) return;
                        j.verifiedUntil=SystemClock.elapsedRealtime()+5_000;
                        j.phase=Phase.VERIFIED;
                        ui.postDelayed(() -> {
                            if (active==j && j.phase==Phase.VERIFIED
                                    && SystemClock.elapsedRealtime()>=j.verifiedUntil) cancelWith(j,null);
                        },5_000);
                        onForeground();
                    }
                    @Override public void closed() { cancelWith(j,null); }
                },"Confirm preview account reset","Verify this device again before clearing only this preview.")) {
                    cancelWith(j,"Fresh device verification was unavailable. No reset was confirmed.");
                }
            });
        });
    }

    private void show(Job j,String title,String message,String accept,Runnable positive) {
        if (!live(j)) return;
        dismiss();
        AlertDialog next=new AlertDialog.Builder(host.activity()).setTitle(title).setMessage(message)
                .setNegativeButton("Cancel",null).setPositiveButton(accept,null).create();
        dialog=next;
        next.setOnDismissListener(ignored -> {
            if (dialog==next) { dialog=null; cancelWith(j,null); }
            host.reevaluateFocus();
        });
        if (next.getWindow()!=null) next.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        next.show();
        if (next.getWindow()!=null) {
            next.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
            next.getWindow().getDecorView().getViewTreeObserver().addOnWindowFocusChangeListener(
                    focus -> host.reevaluateFocus());
        }
        next.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(view -> {
            if (!live(j) || dialog!=next || !ownsFocusedDialog()) return;
            next.getButton(AlertDialog.BUTTON_POSITIVE).setEnabled(false);
            // Retain the owned focused sheet and revoke its only positive button
            // until the worker completes; no transient non-Activity prompt bypass.
            positive.run();
        });
    }

    private void dismiss() {
        final AlertDialog previous=dialog;
        dialog=null;
        if (previous!=null) { previous.setOnDismissListener(null); previous.dismiss(); }
    }

    void onForeground() {
        Job j=active;
        if (j!=null && live(j) && j.phase==Phase.VERIFIED && host.foreground()
                && SystemClock.elapsedRealtime()<j.verifiedUntil) beginClear(j);
    }

    private void beginClear(Job j) {
        dismiss();
        j.phase=Phase.CLEANUP;
        // The owning dialog may finish before normal Activity focus returns.
        ui.post(() -> maybeStartClear(j));
    }

    void focusChanged() {
        final Job j=active;
        if (j==null) return;
        if (host.foreground()) {
            onForeground();
            if (j.phase==Phase.CLEANUP) maybeStartClear(j);
        } else if (!ownsFocusedDialog() && !ownsSystemVerification()) {
            // A transient owned dialog dismissal is reconciled by the next
            // focus callback. It does not admit or run any browser/native write.
            if (j.phase!=Phase.CLEANUP || j.clearStarted) cancelWith(j,null);
        }
    }

    private void maybeStartClear(Job j) {
        if (!live(j) || j.phase!=Phase.CLEANUP || j.clearStarted || !host.foreground()) return;
        if (!host.currentDeviceUnlocked()) { cancelWith(j,null); return; }
        j.clearStarted=true;
        boolean requested=PreviewBrowserData.delete(j.clearApi,() -> ui.post(() -> {
            if (j.clearCompleted) return;
            j.clearCompleted=true;
            if (!live(j) || !host.foreground() || !host.currentDeviceUnlocked()) {
                j.maintenance.release();
                cancelWith(j,"Browser cleanup completed. The local account reset was not confirmed.");
                return;
            }
            if (!j.reset) {
                cancelWith(j,"Signed out of this preview's browser. Local academic records were kept.");
                return;
            }
            j.phase=Phase.FINISH;
            j.canFinish=true;
            host.runWorker(() -> {
                final String receipt=live(j) && j.canFinish && host.currentDeviceUnlocked()
                        ? host.finish(j.ticket,j.nonce,j.path) : null;
                ui.post(() -> {
                    if (!live(j)) return;
                    cancelWith(j,receipt==null || receipt.isEmpty() || receipt.length()>300
                            ? "The local account reset was not confirmed." : receipt);
                    // Re-read registration; a gone account must not strand the
                    // person on the previously rendered local-unlock page.
                    host.refreshLocalRegistration();
                });
            });
        }));
        if (!requested) {
            // Exception can be delivered after the provider accepted the operation.
            // Keep official browsing fenced for this process rather than race it.
            cancelWith(j,"The browser did not confirm clearing. The local account was not reset.");
        }
    }

    void rawFocusLost() {
        Job j=active;
        if (j!=null && (j.phase==Phase.FINISH || j.phase==Phase.CLEANUP && j.clearStarted)) cancelWith(j,null);
    }

    void onPause() {
        Job j=active;
        if (j!=null && !ownsSystemVerification()) cancelWith(j,null);
    }
    void privateLeaseRevoked() {
        Job j=active;
        if (j!=null && j.phase!=Phase.OS && j.phase!=Phase.VERIFIED
                && j.phase!=Phase.CLEANUP && j.phase!=Phase.FINISH) cancelWith(j,null);
    }
    void cancelPending() { Job j=active; if (j!=null) cancelWith(j,null); }

    private void cancelWith(Job j,String text) {
        if (active!=j) return;
        j.canFinish=false;
        active=null;
        verifier.cancel();
        dismiss();
        if (j.ticket>0) host.cancel(j.ticket);
        if (!j.clearStarted || j.clearCompleted) j.maintenance.release();
        if (text!=null) host.status(text);
    }
}
