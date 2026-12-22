package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.os.Handler;
import android.os.Looper;
import android.text.InputFilter;
import android.text.InputType;
import android.view.View;
import android.view.ViewTreeObserver;
import android.view.Window;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.RadioButton;
import android.widget.RadioGroup;
import android.widget.TextView;
import org.json.JSONArray;
import org.json.JSONObject;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;

/** One secure, host-owned native dialog. Clipboard access and WebView scripting
 * are deliberately absent; Android's user-initiated text editing supplies input. */
final class PasteController {
    interface Host {
        Activity activity();
        long currentHandle();
        String trustedPrivateRoot();
        boolean visible(long handle);
        boolean workerAllowed(long handle);
        void reevaluateOwnedWindow();
        void refreshPrivatePage();
        void status(String safeText);
    }
    private static final int MAX_NATIVE_OUT=192*1024;
    private static final String[] SECTION_KEYS={
        "attendance","timetable","marks","syllabus","result","date-sheet",
        "notices","messages","fees","leaves","hostel-mess"
    };
    private static final String[] SECTION_NAMES={
        "Attendance","Timetable","Marks","Syllabus","Results","Date Sheet",
        "Notices","Messages","Fees","Leaves","Hostel & Mess"
    };
    private final Host host;
    private final Executor worker;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private AlertDialog dialog;
    private View decor;
    private ViewTreeObserver.OnWindowFocusChangeListener focusListener;
    private LinearLayout body;
    private EditText text;
    private RadioGroup section;
    private int[] sectionIds;
    private TextView feedback;
    private long generation, handle, ticket;
    private String root;
    private boolean busy;

    PasteController(Host host, Executor worker) { this.host=host; this.worker=worker; }

    static boolean recognizes(String rawUrl) { return PasteRoutes.opens(rawUrl); }

    /** Called only for a top-frame user gesture in the already-unlocked local pane. */
    boolean open() {
        long current=host.currentHandle();
        String privateRoot=host.trustedPrivateRoot();
        Activity activity=host.activity();
        if (current<=0 || privateRoot==null || activity==null || activity.isFinishing()
                || !host.visible(current)) return false;
        invalidate();
        handle=current;
        root=privateRoot;
        body=new LinearLayout(activity);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setSaveEnabled(false);
        body.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        int inset=UiChrome.dp(activity,24);
        body.setPadding(inset,UiChrome.dp(activity,8),inset,UiChrome.dp(activity,14));
        ScrollView scroll=new ScrollView(activity);
        scroll.setSaveEnabled(false);
        scroll.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        scroll.addView(body);

        TextView intro=label(activity,"Paste only an academic table you want to save on this device. Do not paste sign-in details.");
        body.addView(intro);
        TextView sectionLabel=label(activity,"Choose the academic section");
        UiChrome.text(sectionLabel,UiChrome.dialogDark(activity),true);
        sectionLabel.setPadding(0,UiChrome.dp(activity,14),0,0);
        body.addView(sectionLabel);
        section=new RadioGroup(activity);
        section.setSaveEnabled(false);
        section.setContentDescription("Academic section");
        sectionIds=new int[SECTION_NAMES.length];
        for(int at=0;at<SECTION_NAMES.length;at++){
            RadioButton pick=new RadioButton(activity);
            int id=View.generateViewId();
            sectionIds[at]=id;
            pick.setId(id);
            pick.setText(SECTION_NAMES[at]);
            pick.setMinHeight(UiChrome.dp(activity,48));
            pick.setSaveEnabled(false);
            section.addView(pick);
        }
        section.check(sectionIds[0]);
        body.addView(section);
        text=new EditText(activity);
        text.setSaveEnabled(false);
        text.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        text.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_FLAG_MULTI_LINE|InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        text.setImeOptions(EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        text.setMinLines(3);
        text.setMaxLines(7);
        text.setHint("Paste table with column headers");
        text.setFilters(new InputFilter[]{(source,start,end,dest,dstart,dend)->{
            if(PasteRoutes.fitsWholeEdit(dest.length(),dend-dstart,end-start)) return null;
            if(feedback!=null) feedback.setText("That paste is too large. No new text was added.");
            // Returning the old selection refuses the whole replacement.
            // LengthFilter would create a silent partial academic table.
            return dest.subSequence(dstart,dend);
        }});
        body.addView(text);
        feedback=label(activity,"");
        feedback.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        body.addView(feedback);
        AlertDialog opened=new AlertDialog.Builder(activity).setTitle("Paste academic records locally")
                .setView(scroll).setNegativeButton("Cancel",null).setPositiveButton("Review",null).create();
        opened.setCanceledOnTouchOutside(false);
        opened.setOnDismissListener(ignored->{ if(dialog==opened) invalidate(); });
        dialog=opened;
        Window window=opened.getWindow();
        if(window!=null) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        try { opened.show(); }
        catch(WindowManager.BadTokenException unavailable) { invalidate(); return false; }
        window=opened.getWindow();
        if(window==null) { invalidate(); return false; }
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        decor=window.getDecorView();
        focusListener=focused->{ if(dialog==opened) host.reevaluateOwnedWindow(); };
        if(decor.getViewTreeObserver().isAlive()) decor.getViewTreeObserver().addOnWindowFocusChangeListener(focusListener);
        final long shown=generation;
        opened.getButton(DialogInterface.BUTTON_POSITIVE).setOnClickListener(v->review(shown));
        host.reevaluateOwnedWindow();
        return true;
    }

    boolean ownsFocusedDialog() {
        AlertDialog current=dialog;
        Window window=current==null?null:current.getWindow();
        View owned=window==null?null:window.getDecorView();
        return current!=null && current.isShowing() && owned!=null && owned==decor
                && (window.getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)!=0
                && owned.isShown() && owned.hasWindowFocus();
    }

    void invalidate() {
        long priorHandle=handle, priorTicket=ticket;
        ++generation;
        handle=0; ticket=0; root=null; busy=false;
        AlertDialog old=dialog;
        dialog=null;
        if(decor!=null && focusListener!=null && decor.getViewTreeObserver().isAlive())
            decor.getViewTreeObserver().removeOnWindowFocusChangeListener(focusListener);
        decor=null;focusListener=null;
        if(text!=null) text.getText().clear();
        text=null;section=null;sectionIds=null;body=null;feedback=null;
        if(old!=null) { old.setOnDismissListener(null);old.dismiss(); }
        cancel(priorHandle,priorTicket);
        if(old!=null) ui.post(host::reevaluateOwnedWindow);
    }

    private TextView label(Activity activity,String value) {
        TextView view=new TextView(activity);
        view.setSaveEnabled(false);
        view.setTextIsSelectable(false);
        view.setText(value);
        UiChrome.text(view,UiChrome.dialogDark(activity),false);
        return view;
    }
    private boolean live(long screen,long account) {
        return screen==generation && account==handle && dialog!=null && dialog.isShowing()
                && ownsFocusedDialog() && host.visible(account);
    }
    private boolean queue(Runnable operation) {
        try { worker.execute(operation); return true; }
        catch(RejectedExecutionException retired) { return false; }
    }
    private void cancel(long account,long token) {
        if(account>0 && token>0) queue(()->PasteNative.cancel(account,token));
    }

    private void review(long screen) {
        final long account=handle;
        if(busy || !live(screen,account) || text==null || section==null) return;
        int chosen=-1, selected=section.getCheckedRadioButtonId();
        for(int at=0;at<sectionIds.length;at++) if(sectionIds[at]==selected){chosen=at;break;}
        if(chosen<0 || chosen>=SECTION_KEYS.length || text.length()==0) {
            feedback.setText("Choose a section and enter a table first.");
            return;
        }
        final String source=text.getText().toString();
        final String directory=root;
        final String kind=SECTION_KEYS[chosen];
        busy=true;
        dialog.getButton(DialogInterface.BUTTON_POSITIVE).setEnabled(false);
        feedback.setText("Checking the local table…");
        allowInput(false);
        if(!queue(()->{
            String response=host.workerAllowed(account)?PasteNative.review(account,directory,kind,source):null;
            ui.post(()->showReviewed(screen,account,response));
        })) { busy=false;end("Local review is unavailable."); }
    }

    private void allowInput(boolean allow) {
        if(text!=null) text.setEnabled(allow);
        if(section!=null) {
            section.setEnabled(allow);
            for(int i=0;i<section.getChildCount();i++) section.getChildAt(i).setEnabled(allow);
        }
    }

    private static JSONObject safeJson(String raw) {
        if(raw==null || raw.length()>MAX_NATIVE_OUT) return null;
        try { return new JSONObject(raw); }
        catch(Exception ignored){ return null; }
    }
    private void showReviewed(long screen,long account,String response) {
        JSONObject parsed=safeJson(response);
        long offered=parsed==null?0:parsed.optLong("ticket",0);
        if(!live(screen,account)) {
            cancel(account,offered);
            if(screen==generation) invalidate();
            return;
        }
        busy=false;
        String result=parsed==null?"":parsed.optString("status","");
        if(!"review".equals(result) || offered<=0 || !"local-paste".equals(parsed.optString("source",""))) {
            cancel(account,offered);
            if("locked".equals(result) || "stale-review".equals(result)) {
                end(readError(result));
                return;
            }
            dialog.getButton(DialogInterface.BUTTON_POSITIVE).setEnabled(true);
            allowInput(true);
            feedback.setText(readError(result));
            return;
        }
        JSONArray rows=parsed.optJSONArray("rows");
        if(rows==null || rows.length()==0 || rows.length()>200) { cancel(account,offered);end("Local review is unavailable.");return; }
        // Keep the same focused window through both consent steps.
        String displaySection=parsed.optString("section","");
        if(displaySection.length()>64) { cancel(account,offered);end("Local review is unavailable.");return; }
        Activity activity=host.activity();
        LinearLayout candidates=new LinearLayout(activity);
        candidates.setOrientation(LinearLayout.VERTICAL);
        candidates.addView(label(activity,displaySection+" · "+rows.length()+" local candidates"));
        candidates.addView(label(activity,"Pasted locally, not verified by CUIMS. Existing records won’t be replaced."));
        for(int at=0;at<rows.length();at++){
            JSONArray row=rows.optJSONArray(at);
            if(row==null || row.length()!=2){cancel(account,offered);end("Local review is unavailable.");return;}
            String title=row.optString(0,""), detail=row.optString(1,"");
            if(title.isEmpty() || title.length()>512 || detail.length()>1024){cancel(account,offered);end("Local review is unavailable.");return;}
            candidates.addView(label(activity,title+(detail.isEmpty()?"":" · "+detail)));
        }
        candidates.addView(label(activity,Math.max(0,parsed.optInt("rejected",0))+" excluded · "
                +Math.max(0,parsed.optInt("duplicates",0))+" duplicates"));
        if(text!=null) text.getText().clear();
        text=null;section=null;sectionIds=null;
        body.removeAllViews();
        body.addView(candidates);
        feedback=label(activity,"");
        feedback.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        body.addView(feedback);
        ticket=offered;
        dialog.setTitle("Review local paste");
        dialog.getButton(DialogInterface.BUTTON_POSITIVE).setText("Save locally");
        dialog.getButton(DialogInterface.BUTTON_POSITIVE).setEnabled(true);
        dialog.getButton(DialogInterface.BUTTON_POSITIVE).setOnClickListener(v->confirm(screen));
    }

    private void confirm(long screen) {
        final long account=handle,token=ticket;
        final String directory=root;
        if(busy || token<=0 || !live(screen,account)) return;
        busy=true;
        dialog.getButton(DialogInterface.BUTTON_POSITIVE).setEnabled(false);
        feedback.setText("Saving reviewed local records…");
        if(!queue(()->{
            String response=host.workerAllowed(account)?PasteNative.confirm(account,directory,token):null;
            ui.post(()->showReceipt(screen,account,response));
        })) {busy=false;end("Local save is unavailable.");}
    }

    private void showReceipt(long screen,long account,String raw) {
        if(!live(screen,account)) {if(screen==generation) invalidate();return;}
        JSONObject result=safeJson(raw);
        if(result==null || !"local-paste".equals(result.optString("source",""))) {
            end("Local save could not be confirmed.");return;
        }
        String state=result.optString("status","");
        if(!"saved".equals(state) && !"partial".equals(state) && !"nothing-added".equals(state)) {
            end(readError(state));return;
        }
        int added=Math.max(0,result.optInt("added",0)),kept=Math.max(0,result.optInt("preserved",0));
        int missing=Math.max(0,result.optInt("missingSubject",0)),rejected=Math.max(0,result.optInt("rejected",0));
        if(added>0 && !"nothing-added".equals(state)) {
            end(added+" local records saved · "+kept+" kept · "+missing+" courses not matched · "+rejected+" excluded.");
            host.refreshPrivatePage();
        } else {
            end("Nothing added · "+kept+" existing records kept · "+missing+" courses not matched · "+rejected+" excluded.");
        }
    }

    private static String readError(String error) {
        switch(error) {
            case "locked": case "stale-review": return "The local session or review changed. Reopen the form.";
            case "too-large": return "This table is too large. Paste a smaller section.";
            case "credential-columns-not-accepted": return "Remove sign-in or identity columns and paste only the academic table.";
            case "unknown-section": case "unrecognized-table": return "No safe rows matched this section. Include the table headers.";
            default:return "The local operation could not be confirmed.";
        }
    }
    private void end(String safe) { invalidate();host.status(safe); }
}
