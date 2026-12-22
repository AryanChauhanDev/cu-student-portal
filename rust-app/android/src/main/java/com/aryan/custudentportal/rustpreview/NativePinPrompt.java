package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.Arrays;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;

/** A native-only, private local app-PIN prompt. Never registered on a WebView. */
final class NativePinPrompt {
    interface Validity { boolean isCurrentOnUi(); }
    interface Result { void ready(boolean completed); }

    enum Operation {
        ENROLL(1,"Set an app PIN","Add a local app PIN before opening private academic records."),
        CHANGE(2,"Change the app PIN","Enter the current PIN and confirm a replacement."),
        DISARM(3,"Turn off app PIN","Confirm with the current PIN. Future openings will use the device credential only."),
        BIOMETRIC_ON(4,"Allow strong biometric alternative","Only a separately verified strong biometric can replace the app PIN."),
        BIOMETRIC_OFF(5,"Turn off biometric alternative","The app PIN will remain required.");
        final int kind;
        final String title, detail;
        Operation(int kind, String title, String detail) { this.kind=kind; this.title=title; this.detail=detail; }
    }

    private static native int nativePortalAccess(long handle, String noBackupRoot);
    private static native int nativeStage(long handle, long token, String noBackupRoot);
    private static native long nativeStageRemainingMillis(long handle, long token, String noBackupRoot);
    private static native int nativeFinishUnlock(long handle, long token, String noBackupRoot, int action,
                                                   byte[] first, byte[] repeat);
    private static native long nativeRequestSetting(long handle, int operation, String noBackupRoot);
    private static native int nativeApplySetting(long handle, long token, String noBackupRoot,
                                                  byte[] current, byte[] proposed, byte[] repeat);

    enum PortalAccess { UNAVAILABLE, UNBOUND_FIRST_LOGIN, BOUND_NEEDS_UNLOCK, BOUND_VERIFIED }
    // Worker only; root comes directly from application getNoBackupFilesDir().
    static PortalAccess portalAccess(long handle, String root) {
        if (root == null) return PortalAccess.UNAVAILABLE;
        switch (nativePortalAccess(handle,root)) {
            case 1: return PortalAccess.UNBOUND_FIRST_LOGIN;
            case 2: return PortalAccess.BOUND_NEEDS_UNLOCK;
            case 3: return PortalAccess.BOUND_VERIFIED;
            default: return PortalAccess.UNAVAILABLE;
        }
    }

    private static final int READY=1, SETUP=2, LOCKED_OUT=3, REQUIRED=100, WRONG=200;
    private static final long MAX_STAGE=60_000L;
    private static final byte[] EMPTY = new byte[0];
    private final Activity activity;
    private final Executor worker;
    private final Runnable onFocusRecheck;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private Runnable timeout;
    private DialogFields view;
    private volatile long generation;

    static final class Stage {
        final long handle, challenge, deadline;
        final String root;
        final int code;
        private Stage(long handle, long token, long deadline, String root, int code) {
            this.handle=handle; this.challenge=token; this.deadline=deadline; this.root=root; this.code=code;
        }
        boolean showsPinUi() { return code == SETUP || code >= REQUIRED && code < WRONG; }
        boolean lockedOut() { return code == LOCKED_OUT; }
        long remainingMillis() { return Math.max(0L, deadline - SystemClock.elapsedRealtime()); }
    }

    NativePinPrompt(Activity activity, Executor worker) { this(activity,worker,()->{}); }

    NativePinPrompt(Activity activity, Executor worker,Runnable onFocusRecheck) {
        this.activity=activity; this.worker=worker; this.onFocusRecheck=onFocusRecheck;
    }

    boolean ownsFocusedDialog() {
        DialogFields current=view;
        if (current==null || !current.dialog.isShowing() || current.dialog.getWindow()==null) return false;
        android.view.Window window=current.dialog.getWindow();
        return (window.getAttributes().flags & WindowManager.LayoutParams.FLAG_SECURE)!=0
                && window.getDecorView().hasWindowFocus();
    }

    /** Call off the UI thread after valid OS success was passed to Rust. */
    static Stage inspectUnlock(long handle, long challenge, String root) {
        if (handle <= 0 || challenge <= 0 || root == null) return null;
        int code = nativeStage(handle, challenge, root);
        long measuredAt = SystemClock.elapsedRealtime();
        long remain = Math.min(MAX_STAGE, nativeStageRemainingMillis(handle, challenge, root));
        return remain > 0L && (code == SETUP || code == LOCKED_OUT || code >= REQUIRED && code < WRONG)
            ? new Stage(handle, challenge, measuredAt + remain, root, code) : null;
    }

    private boolean valid(long active, Validity permission) {
        return generation == active && !activity.isDestroyed() && !activity.isFinishing()
            && permission.isCurrentOnUi();
    }
    private boolean actualRoot(String root) {
        java.io.File directory = activity.getNoBackupFilesDir();
        return directory != null && root != null && root.equals(directory.getAbsolutePath());
    }

    /** Call on the UI thread on lock, Activity loss, or when replacing a prompt. */
    void cancel() {
        generation++;
        if (timeout != null) { ui.removeCallbacks(timeout); timeout=null; }
        dismiss();
    }
    private void dismiss() {
        if (view != null) {
            DialogFields current=view;
            view=null;
            current.clean();
            current.dialog.setOnDismissListener(null);
            current.dialog.dismiss();
        }
    }
    private void finish(long active, Validity valid, Result done, boolean success) {
        if (generation != active) return;
        boolean mayReply = valid(active,valid);
        cancel();
        if (mayReply) done.ready(success);
    }

    /** Show only a genuine pending PIN stage delivered from inspectUnlock. */
    void showUnlock(Stage stage, Validity validity, Result completion) {
        cancel();
        long active=generation;
        if (stage == null || !stage.showsPinUi() || !actualRoot(stage.root)
                || stage.remainingMillis() <= 0L || !valid(active,validity)) {
            finish(active,validity,completion,false); return;
        }
        timeout=() -> finish(active,validity,completion,false);
        ui.postDelayed(timeout, stage.remainingMillis());
        showUnlockUi(stage, active, validity, completion, -1);
    }
    private void showUnlockUi(Stage stage,long active,Validity validity,Result completion,int updatedRemaining) {
        if (!valid(active,validity) || stage.remainingMillis() <= 0L) {
            finish(active,validity,completion,false); return;
        }
        boolean setup=stage.code == SETUP;
        int length=setup ? 0 : stage.code%10;
        int remaining=updatedRemaining < 0 ? (stage.code-REQUIRED)/10 : updatedRemaining;
        String details=setup ? "Add a 4–6 digit local PIN, or explicitly keep device verification only."
            : "Enter your local app PIN. Attempts remaining: " + remaining + ".";
        DialogFields pane = make(setup ? "Set app PIN" : "Unlock private records", details,
            setup ? new String[]{"New PIN","Repeat PIN"} : new String[]{"App PIN"}, setup,
            () -> finish(active,validity,completion,false));
        pane.dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(button -> {
            if (view != pane) return;
            byte[] first=input(pane.fields[0],length);
            byte[] repeat=setup ? input(pane.fields[1],0) : EMPTY;
            if (first == null || repeat == null || setup && !Arrays.equals(first, repeat)) {
                clear(first,repeat);
                pane.error.setText(setup ? "Enter matching PINs of 4–6 digits." : "Enter the required number of digits.");
                return;
            }
            dispatchUnlock(stage,active,validity,completion,setup ? 2 : 3,first,repeat);
        });
        if (setup) pane.dialog.getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener(button -> {
            if (view == pane) dispatchUnlock(stage,active,validity,completion,1,EMPTY,EMPTY);
        });
    }
    private void dispatchUnlock(Stage stage, long active, Validity valid, Result done,
                                int action, byte[] first, byte[] repeat) {
        if (!valid(active,valid) || stage.remainingMillis() <= 0L) {
            clear(first,repeat);
            finish(active,valid,done,false); return;
        }
        dismiss();
        try {
            worker.execute(() -> {
                int result=0;
                try {
                    if (generation == active && stage.remainingMillis() > 0L) {
                        result=nativeFinishUnlock(stage.handle, stage.challenge, stage.root, action, first, repeat);
                    }
                } finally { clear(first,repeat); }
                final int receipt=result;
                ui.post(() -> {
                    if (receipt > WRONG && receipt < WRONG+5 && action == 3 && valid(active,valid)) {
                        showUnlockUi(stage,active,valid,done,receipt-WRONG);
                    } else {
                        finish(active,valid,done,receipt == READY);
                    }
                });
            });
        } catch (RejectedExecutionException ignored) {
            clear(first,repeat);
            finish(active,valid,done,false);
        }
    }

    /** Request a one-use native settings operation under an already live lease. */
    void showSettings(long handle,String root,Operation operation,Validity validity,Result completion) {
        cancel();
        long active=generation;
        if (operation == null || !actualRoot(root) || !valid(active,validity)) {
            finish(active,validity,completion,false); return;
        }
        try {
            worker.execute(() -> {
                long token = generation == active ? nativeRequestSetting(handle,operation.kind,root) : 0;
                ui.post(() -> {
                    if (token <= 0 || !valid(active,validity)) { finish(active,validity,completion,false); return; }
                    showSettingsUi(handle,root,operation,token,active,validity,completion);
                });
            });
        } catch (RejectedExecutionException ignored) { finish(active,validity,completion,false); }
    }
    private void showSettingsUi(long handle,String root,Operation operation,long token,long active,
                                Validity validity,Result completion) {
        boolean enroll=operation == Operation.ENROLL;
        boolean editing=operation == Operation.CHANGE || enroll;
        String[] labels = enroll ? new String[]{"New PIN","Repeat PIN"}
            : editing ? new String[]{"Current PIN","New PIN","Repeat PIN"} : new String[]{"Current PIN"};
        DialogFields pane=make(operation.title,operation.detail,labels,false,
            () -> finish(active,validity,completion,false));
        pane.dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(button -> {
            if (view != pane) return;
            byte[] current=enroll ? EMPTY : input(pane.fields[0],0);
            byte[] proposed=editing ? input(pane.fields[enroll ? 0 : 1],0) : EMPTY;
            byte[] repeated=editing ? input(pane.fields[enroll ? 1 : 2],0) : EMPTY;
            if (current == null || proposed == null || repeated == null || editing && !Arrays.equals(proposed,repeated)) {
                clear(current,proposed,repeated);
                pane.error.setText("Use 4–6 digits and matching new PINs."); return;
            }
            if (!valid(active,validity)) {
                clear(current,proposed,repeated); finish(active,validity,completion,false); return;
            }
            dismiss();
            try {
                worker.execute(() -> {
                    int result=0;
                    try {
                        if (generation == active) {
                            result=nativeApplySetting(handle,token,root,current,proposed,repeated);
                        }
                    } finally { clear(current,proposed,repeated); }
                    final int receipt=result;
                    ui.post(() -> finish(active,validity,completion,receipt == READY));
                });
            } catch (RejectedExecutionException ignored) {
                clear(current,proposed,repeated); finish(active,validity,completion,false);
            }
        });
    }

    private DialogFields make(String title,String details,String[] labels,boolean skip,Runnable onCancel) {
        dismiss();
        LinearLayout content=new LinearLayout(activity);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad=UiChrome.dp(activity,24);
        content.setPadding(pad,UiChrome.dp(activity,8),pad,UiChrome.dp(activity,12));
        boolean dark=UiChrome.dialogDark(activity);
        content.addView(UiChrome.scopeNote(activity,dark,"On-device lock",details));
        EditText[] fields=new EditText[labels.length];
        for (int i=0;i<labels.length;i++) {
            EditText field=new EditText(activity);
            field.setId(View.generateViewId());
            TextView label=UiChrome.fieldLabel(activity,dark,labels[i]);
            label.setLabelFor(field.getId());
            content.addView(label);
            field.setHint("4–6 digits"); field.setSingleLine(true);
            UiChrome.input(field,dark);
            field.setSoundEffectsEnabled(false);
            field.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
            field.setImeOptions(EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING | EditorInfo.IME_ACTION_DONE);
            field.setFilters(new InputFilter[]{new InputFilter.LengthFilter(6)});
            field.setSaveEnabled(false); field.setSaveFromParentEnabled(false);
            field.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
            field.setImportantForContentCapture(View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS);
            content.addView(field); fields[i]=field;
        }
        TextView error=new TextView(activity);
        error.setTextColor(UiChrome.dialogDark(activity) ? 0xffffa5b5 : 0xff9c1833);
        error.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        error.setPadding(0,UiChrome.dp(activity,6),0,0);
        content.addView(error);
        android.widget.ScrollView scroll=new android.widget.ScrollView(activity);
        scroll.setSaveEnabled(false);
        scroll.setSaveFromParentEnabled(false);
        scroll.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        scroll.setImportantForContentCapture(View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS);
        scroll.addView(content);
        AlertDialog.Builder b=new AlertDialog.Builder(activity).setTitle(title).setView(scroll)
            .setPositiveButton("Continue",null).setNegativeButton("Cancel",null);
        if (skip) b.setNeutralButton("Keep device verification only",null);
        AlertDialog dialog=b.create();
        DialogFields current=new DialogFields(dialog,fields,error);
        dialog.setOnDismissListener(d -> {
            if (view == current) { view=null; current.clean(); onCancel.run(); }
        });
        view=current;
        if(dialog.getWindow()!=null) dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        dialog.show();
        for(int action:new int[]{AlertDialog.BUTTON_POSITIVE,AlertDialog.BUTTON_NEGATIVE,AlertDialog.BUTTON_NEUTRAL}){
            android.widget.Button button=dialog.getButton(action);
            if(button!=null){button.setAllCaps(false);button.setMinHeight(UiChrome.dp(activity,48));button.setSoundEffectsEnabled(false);}
        }
        if(dialog.getWindow()!=null) {
            dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
            dialog.getWindow().getDecorView().getViewTreeObserver().addOnWindowFocusChangeListener(
                    focus -> onFocusRecheck.run());
        }
        return current;
    }
    private static byte[] input(EditText field,int exact) {
        Editable value=field.getText();
        int length=value.length();
        if (length < 4 || length > 6 || exact > 0 && exact != length) return null;
        byte[] bytes=new byte[length];
        for(int i=0;i<length;i++) {
            char ch=value.charAt(i);
            if(ch<'0'||ch>'9') { clear(bytes); return null; }
            bytes[i]=(byte)ch;
        }
        return bytes;
    }
    private static void clear(byte[]... inputs) {
        for(byte[] input:inputs) if(input!=null) Arrays.fill(input,(byte)0);
    }
    private static final class DialogFields {
        final AlertDialog dialog;
        final EditText[] fields;
        final TextView error;
        DialogFields(AlertDialog dialog,EditText[] fields,TextView error) {
            this.dialog=dialog;this.fields=fields;this.error=error;
        }
        void clean() {
            for(EditText field: fields) {
                Editable text=field.getText();
                int n=text.length();
                if (n>0) text.replace(0,n,"000000",0,Math.min(n,6));
                text.clear();
            }
        }
    }
}
