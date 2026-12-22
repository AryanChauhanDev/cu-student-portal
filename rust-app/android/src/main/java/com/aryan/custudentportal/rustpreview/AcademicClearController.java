package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Handler;
import android.view.Window;
import android.view.WindowManager;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;

/** Explicit reset of this account's cached academics, with no browser/profile operation. */
final class AcademicClearController {
    interface Host {
        Activity activity();
        boolean visible(long handle);
        boolean workerAllowed(long handle);
        String privateRoot();
        void reevaluateOwnedWindow();
        void refreshSettings();
        void status(String safeText);
        long[] prepare(long handle,String root);
        long[] confirm(long handle,String root,long ticket);
        void cancel(long handle,long ticket);
    }

    private static final String[] GROUPS={
        "Subjects","Timetable slots","Dated attendance","Assessments",
        "Semester results","Academic module items","Sync receipts"
    };
    private static final String PRESERVED="Your local account registration, profile, PIN, portrait, official portal sign-in and exported backup files stay. This does not change CUIMS.";
    private final Host host;
    private final Handler ui;
    private final Executor worker;
    private AlertDialog dialog;
    private volatile long generation;
    private long handle,ticket;
    private boolean busy;

    AcademicClearController(Host host,Handler ui,Executor worker) {
        this.host=host;this.ui=ui;this.worker=worker;
    }

    boolean ownsFocusedDialog() {
        final AlertDialog active=dialog;
        if (active==null || !active.isShowing()) return false;
        final Window w=active.getWindow();
        return w!=null && (w.getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)!=0
                && w.getDecorView().isShown() && w.getDecorView().hasWindowFocus();
    }

    boolean open(long current) {
        final String root=host.privateRoot();
        if (current<=0 || root==null || !host.visible(current) || dialog!=null || busy) return false;
        final long request=++generation;
        handle=current;busy=true;
        submit(() -> {
            final long[] plan=generation==request && host.workerAllowed(current) ? host.prepare(current,root) : null;
            ui.post(() -> {
                final long issued=plan!=null && plan.length>0 ? plan[0] : 0;
                if (!current(request,current) || !validCounts(plan,1) || issued<=0) {
                    if (issued>0) submit(() -> host.cancel(current,issued));
                    if (generation==request) {
                        invalidate();
                        host.status("No current local academic clear could be prepared.");
                    }
                    return;
                }
                busy=false;ticket=issued;
                show(request,current,root,plan);
            });
        });
        return true;
    }

    private void show(long request,long h,String root,long[] plan) {
        final AlertDialog sheet=new AlertDialog.Builder(host.activity())
                .setTitle("Review local academic records to clear")
                .setMessage(PRESERVED+"\n\n"+counts(plan,1))
                .setNegativeButton("Keep my records",null)
                .setPositiveButton("Clear these local records",null).create();
        dialog=sheet;
        sheet.setOnDismissListener(ignored -> {
            if (dialog==sheet) invalidate();
            host.reevaluateOwnedWindow();
        });
        if (sheet.getWindow()!=null) sheet.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        sheet.show();
        if (sheet.getWindow()!=null) {
            sheet.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
            sheet.getWindow().getDecorView().getViewTreeObserver().addOnWindowFocusChangeListener(
                    focused -> host.reevaluateOwnedWindow());
        }
        sheet.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(view -> {
            if (busy || sheet!=dialog || !ownsFocusedDialog() || !current(request,h) || ticket<=0) return;
            final long exactTicket=ticket;
            busy=true;
            sheet.getButton(AlertDialog.BUTTON_POSITIVE).setEnabled(false);
            sheet.getButton(AlertDialog.BUTTON_NEGATIVE).setText("Close");
            sheet.setMessage("Checking the same preview and account lease. Closing this window does not undo a clear already accepted.");
            submit(() -> {
                final long[] receipt=generation==request && host.workerAllowed(h)
                        ? host.confirm(h,root,exactTicket) : null;
                ui.post(() -> {
                    if (dialog!=sheet || !ownsFocusedDialog() || !current(request,h)) return;
                    if (validCounts(receipt,0)) {
                        ticket=0;
                        sheet.setTitle("Local academic clear receipt");
                        sheet.setMessage(counts(receipt,0)+"\n\n"+PRESERVED);
                        host.refreshSettings();
                    } else {
                        sheet.setMessage("Clearing local records was not confirmed. Nothing will be retried automatically.");
                    }
                });
            });
        });
    }

    void invalidate() {
        ++generation;
        final long oldHandle=handle,oldTicket=ticket;
        ticket=0;handle=0;busy=false;
        if (dialog!=null) {
            final AlertDialog prev=dialog;dialog=null;
            prev.setOnDismissListener(null);
            prev.dismiss();
        }
        if (oldHandle>0 && oldTicket>0) submit(() -> host.cancel(oldHandle,oldTicket));
    }

    private boolean current(long request,long h) {
        return generation==request && h>0 && h==handle && host.visible(h);
    }

    private static boolean validCounts(long[] values,int offset) {
        if (values==null || values.length!=GROUPS.length+offset) return false;
        for (int i=offset;i<values.length;i++) if (values[i]<0) return false;
        return true;
    }
    private static String counts(long[] values,int offset) {
        final StringBuilder status=new StringBuilder();
        for (int i=0;i<GROUPS.length;i++) {
            if (i>0) status.append('\n');
            status.append(GROUPS[i]).append(": ").append(values[i+offset]);
        }
        return status.toString();
    }

    private void submit(Runnable run) {
        try { worker.execute(run); }
        catch (RejectedExecutionException stopping) { /* The host already revoked the current Activity. */ }
    }
}
