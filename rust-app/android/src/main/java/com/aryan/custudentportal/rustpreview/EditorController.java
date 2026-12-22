package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.text.InputFilter;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.Button;
import android.text.TextWatcher;
import android.text.Editable;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import org.json.JSONArray;
import org.json.JSONObject;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Executor;

/** Activity-owned, script-free dialogs. Controller never authenticates a student. */
final class EditorController {
    interface Host {
        Activity activity();
        long currentHandle(); String trustedPrivateRoot();
        // UI thread: foreground, same Activity/handle/open ticket, nonexpired lease.
        boolean visible(long handle);
        // Worker: recheck thread-safe gate + DeviceAdmission (never block UI). JNI re-verifies lease too.
        boolean workerAllowed(long handle);
        void reevaluateOwnedWindow();
        default void actionCue() {}
        void refreshPrivatePage(); void status(String safeText);
        // Select only owner-registered native actions; never launch arbitrary URLs/intents.
        boolean handleSeparateAction(String action);
    }
    private final Host h; private final Executor worker; private final Handler ui=new Handler(Looper.getMainLooper());
    private long seq,handle,ticket; private String root; private AlertDialog dialog; private boolean busy;
    EditorController(Host h, Executor worker) { this.h=h; this.worker=worker; }
    // Only call from a top-frame gesture inside the Activity-owned local offline WebView.
    boolean start(String action) {
        if(!EditorRoutes.isRecordCommand(action) && !EditorRoutes.separate(action))return false;
        final long session=h.currentHandle();final String path=h.trustedPrivateRoot();
        if(session<=0||path==null||!h.visible(session))return false;
        close();
        if(EditorRoutes.separate(action))return h.handleSeparateAction(action);
        final long g=seq;handle=session;root=path;
        int initial=EditorRoutes.horizon(action);
        if(initial>=7){showHorizon(g,session,initial);return true;}
        queue(new Runnable(){@Override public void run(){String data=h.workerAllowed(session)?EditorNative.open(session,path,action):null;
            ui.post(new Runnable(){@Override public void run(){
                if(!live(g,session)){if(data!=null)cancelTicket(session,path,readTicket(data));return;}
                if(data==null){end("This local form is not available.");return;}
                try{JSONObject obj=new JSONObject(data);ticket=obj.getLong("ticket");if(ticket<=0)throw new IllegalArgumentException();show(g,session,obj.getJSONObject("sheet"));}
                catch(Exception ignored){end("This form could not be opened.");}
            }});
        }});return true;
    }
    /** A user gesture chooses a view parameter only; neither academic data nor preferences are written. */
    private void showHorizon(final long g,final long session,final int initial) {
        final Activity a=h.activity();final LinearLayout panel=new LinearLayout(a);panel.setOrientation(LinearLayout.VERTICAL);
        int pad=UiChrome.dp(a,24);panel.setPadding(pad,UiChrome.dp(a,8),pad,pad);
        TextView guide=new TextView(a);guide.setText("Try a different date range. This does not change saved attendance.");
        UiChrome.text(guide,UiChrome.dialogDark(a),false);panel.addView(guide);
        final TextView selected=new TextView(a);
        UiChrome.text(selected,UiChrome.dialogDark(a),true);
        selected.setPadding(0,UiChrome.dp(a,14),0,UiChrome.dp(a,4));
        selected.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        final android.widget.SeekBar days=new android.widget.SeekBar(a);
        days.setId(View.generateViewId());days.setSaveEnabled(false);days.setMin(7);days.setMax(90);days.setKeyProgressIncrement(1);
        days.setContentDescription("Forecast window in days, 7 to 90");
        selected.setLabelFor(days.getId());days.setProgress(initial);selected.setText(initial+" days");
        days.setOnSeekBarChangeListener(new android.widget.SeekBar.OnSeekBarChangeListener(){
            public void onProgressChanged(android.widget.SeekBar bar,int value,boolean fromUser){selected.setText(value+" days");}
            public void onStartTrackingTouch(android.widget.SeekBar bar){}public void onStopTrackingTouch(android.widget.SeekBar bar){}
        });panel.addView(selected);panel.addView(days);
        AlertDialog d=new AlertDialog.Builder(a).setTitle("Forecast window").setView(panel).setNegativeButton("Cancel",null).setPositiveButton("Show forecast",null).create();
        dialog=d;install(d);
        d.getButton(DialogInterface.BUTTON_POSITIVE).setOnClickListener(v->{
            if(!live(g,session)||busy)return;
            int chosen=days.getProgress();if(chosen<7||chosen>90)return;
            h.actionCue();
            // Queue the typed route for the admitted handle before closing its owned secure window.
            if(!h.handleSeparateAction("prediction-"+chosen)){end("The forecast could not be opened.");return;}
            close();h.reevaluateOwnedWindow();
        });
    }
    private static long readTicket(String s){try{return new JSONObject(s).getLong("ticket");}catch(Exception ignored){return 0;}}
    private boolean live(long g,long session){return g==seq && handle==session && h.visible(session);}
    private void queue(Runnable task){try{worker.execute(task);}catch(java.util.concurrent.RejectedExecutionException retired){/* no work after host retirement */}}
    private void cancelTicket(final long session,final String path,final long t){if(session>0&&t>0&&path!=null)queue(new Runnable(){@Override public void run(){EditorNative.apply(session,path,t,"cancel","");}});}
    void close(){++seq;cancelTicket(handle,root,ticket);ticket=0;handle=0;root=null;busy=false;if(dialog!=null){AlertDialog d=dialog;dialog=null;d.setOnDismissListener(null);d.dismiss();}}
    private void end(String msg){close();h.status(msg);}
    private static final class Field {String key; EditText text; InlineChoices options;String value(){return text!=null?text.getText().toString():options.value();}}
    private void inlineOptions(final Activity a,final LinearLayout form,final TextView label,final Field field,JSONArray choices,String initial)throws Exception{
        if(choices.length()>3000)throw new IllegalArgumentException();
        final InlineChoices model=new InlineChoices();field.options=model;
        for(int i=0;i<choices.length();++i){JSONObject c=choices.getJSONObject(i);model.add(c.getString("value"),c.getString("label"),initial);}
        final TextView picked=new TextView(a);picked.setId(View.generateViewId());label.setLabelFor(picked.getId());picked.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);form.addView(picked);
        final EditText search=new EditText(a);search.setSingleLine(true);search.setHint("Filter "+label.getText());search.setSaveEnabled(false);search.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        search.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);search.setImeOptions(EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);search.setFilters(new InputFilter[]{new InputFilter.LengthFilter(160)});
        if(choices.length()>InlineChoices.VISIBLE_LIMIT)form.addView(search);
        final LinearLayout buttons=new LinearLayout(a);buttons.setOrientation(LinearLayout.VERTICAL);form.addView(buttons);final TextView count=new TextView(a);form.addView(count);
        final Runnable display=new Runnable(){@Override public void run(){
            picked.setText("Selected: "+model.displayed());buttons.removeAllViews();int[] first=new int[InlineChoices.VISIBLE_LIMIT];int n=model.matches(search.getText().toString(),first);
            count.setText(n==0?"No matching options.":n>InlineChoices.VISIBLE_LIMIT?"Showing 8 of "+n+". Filter to narrow the list.":"");
            for(int at=0;at<Math.min(n,first.length);++at){
                final int index=first[at];Button b=new Button(a);b.setText(model.labels.get(index));
                UiChrome.button(b,UiChrome.dialogDark(a),false);b.setSelected(index==model.selected);
                b.setSoundEffectsEnabled(false);
                b.setOnClickListener(v->{
                    if(handle<=0 || !h.visible(handle)) return;
                    h.actionCue();
                    model.chooseRendered(index);picked.setText("Selected: "+model.displayed());
                    for(int i=0;i<buttons.getChildCount();++i)buttons.getChildAt(i).setSelected(buttons.getChildAt(i)==v);
                });
                LinearLayout.LayoutParams slot=new LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT,LinearLayout.LayoutParams.WRAP_CONTENT);
                slot.topMargin=UiChrome.dp(a,4);buttons.addView(b,slot);
            }
        }};
        search.addTextChangedListener(new TextWatcher(){public void beforeTextChanged(CharSequence s,int start,int count,int after){}public void onTextChanged(CharSequence s,int start,int before,int count){display.run();}public void afterTextChanged(Editable e){}});
        display.run();
    }
    boolean hasOwnedDialog(){return dialog!=null && dialog.isShowing();}
    boolean ownsFocusedDialog(){
        AlertDialog d=dialog;
        return d!=null && d.isShowing() && d.getWindow()!=null && (d.getWindow().getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)!=0
            && d.getWindow().getDecorView().isShown() && d.getWindow().getDecorView().hasWindowFocus();
    }
    private void install(final AlertDialog d){
        d.setOnDismissListener(new DialogInterface.OnDismissListener(){@Override public void onDismiss(DialogInterface ignored){if(dialog==d)close();}});
        secure(d);d.show();secure(d);
        final boolean dark=UiChrome.dialogDark(h.activity());
        for(int which:new int[]{DialogInterface.BUTTON_POSITIVE,DialogInterface.BUTTON_NEGATIVE,DialogInterface.BUTTON_NEUTRAL}){
            Button button=d.getButton(which);
            if(button==null)continue;
            button.setAllCaps(false);button.setMinHeight(UiChrome.dp(h.activity(),48));
            button.setSoundEffectsEnabled(false);
            button.setTextColor(which==DialogInterface.BUTTON_POSITIVE ? (dark ? 0xffffa5b5 : 0xff9c1833) : UiChrome.foreground(dark));
        }
        d.getWindow().getDecorView().getViewTreeObserver().addOnWindowFocusChangeListener(new android.view.ViewTreeObserver.OnWindowFocusChangeListener(){
            @Override public void onWindowFocusChanged(boolean has){if(dialog==d)h.reevaluateOwnedWindow();}
        });
    }
    private void secure(AlertDialog d){if(d.getWindow()!=null)d.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);}
    private void show(final long g,final long session,JSONObject sheet)throws Exception{
        Activity a=h.activity();LinearLayout form=new LinearLayout(a);form.setOrientation(LinearLayout.VERTICAL);
        int pad=UiChrome.dp(a,24);form.setPadding(pad,UiChrome.dp(a,8),pad,UiChrome.dp(a,16));
        boolean dark=UiChrome.dialogDark(a);
        TextView info=new TextView(a);info.setText("Changes stay on this device. Required fields are marked below.");
        UiChrome.text(info,dark,false);form.addView(info);
        ScrollView scroll=new ScrollView(a);scroll.setSaveEnabled(false);scroll.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);scroll.addView(form);
        List<Field> fields=new ArrayList<>();JSONArray arr=sheet.getJSONArray("fields");if(arr.length()>24||arr.length()==0)throw new IllegalArgumentException();
        for(int i=0;i<arr.length();++i){
            JSONObject f=arr.getJSONObject(i);Field value=new Field();value.key=f.getString("key");String w=f.getString("widget"),initial=f.getString("value");
            TextView label=new TextView(a);label.setText(f.getString("label")+(f.getBoolean("required")?" (required)":""));
            label.setTextColor(UiChrome.foreground(dark));
            label.setTypeface(android.graphics.Typeface.create("sans-serif-medium",android.graphics.Typeface.NORMAL));
            label.setPadding(0,UiChrome.dp(a,16),0,UiChrome.dp(a,3));form.addView(label);
            if(w.equals("choice")){
                inlineOptions(a,form,label,value,f.getJSONArray("choices"),initial);
            }else{
                EditText t=new EditText(a);t.setId(View.generateViewId());label.setLabelFor(t.getId());t.setSaveEnabled(false);t.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
                t.setMinHeight(UiChrome.dp(a,48));
                t.setSingleLine(!w.equals("multiline"));int type=InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
                if(w.equals("integer"))type=InputType.TYPE_CLASS_NUMBER;else if(w.equals("decimal"))type=InputType.TYPE_CLASS_NUMBER|InputType.TYPE_NUMBER_FLAG_DECIMAL;else if(w.equals("time"))type=InputType.TYPE_CLASS_DATETIME|InputType.TYPE_DATETIME_VARIATION_TIME;else if(w.equals("date"))type=InputType.TYPE_CLASS_DATETIME|InputType.TYPE_DATETIME_VARIATION_DATE;else if(w.equals("multiline"))type|=InputType.TYPE_TEXT_FLAG_MULTI_LINE;
                t.setInputType(type);t.setImeOptions(t.getImeOptions()|EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);t.setFilters(new InputFilter[]{new InputFilter.LengthFilter(w.equals("multiline")?32768:512)});t.setText(initial);form.addView(t);value.text=t;
            }fields.add(value);
        }
        TextView feedback=new TextView(a);
        UiChrome.text(feedback,dark,false);feedback.setPadding(0,UiChrome.dp(a,8),0,0);
        feedback.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);form.addView(feedback);
        AlertDialog.Builder b=new AlertDialog.Builder(a).setTitle(sheet.getString("title")).setView(scroll).setPositiveButton("Save",null).setNegativeButton("Cancel",null);
        if(sheet.getBoolean("can_delete"))b.setNeutralButton("Delete…",null);
        final AlertDialog d=b.create();dialog=d;secure(d);install(d);
        d.getButton(DialogInterface.BUTTON_POSITIVE).setOnClickListener(new View.OnClickListener(){@Override public void onClick(View v){
            if(!live(g,session)||busy)return;JSONArray vals=new JSONArray();for(Field f:fields)vals.put(new JSONArray().put(f.key).put(f.value()));
            command(g,session,"save",vals.toString(),feedback);
        }});
        if(sheet.getBoolean("can_delete"))d.getButton(DialogInterface.BUTTON_NEUTRAL).setOnClickListener(new View.OnClickListener(){@Override public void onClick(View v){command(g,session,"request-delete","",feedback);}});
    }
    private void command(final long g,final long session,final String cmd,final String fields,final TextView feedback){
        if(!live(g,session)||busy||ticket<=0)return;
        h.actionCue();
        busy=true;final long t=ticket;final String dir=root;
        queue(new Runnable(){@Override public void run(){final String out=h.workerAllowed(session)?EditorNative.apply(session,dir,t,cmd,fields):null;
            ui.post(new Runnable(){@Override public void run(){if(!live(g,session))return;busy=false;
                try{JSONObject r=new JSONObject(out==null?"{}":out);String status=r.optString("status");
                    if(status.equals("saved")||status.equals("deleted")){end(status.equals("saved")?"Saved on this device.":"Local record deleted.");h.refreshPrivatePage();return;}
                    if(status.equals("invalid")){String field=r.optString("field","fields");feedback.setText("Check the value for "+field.replace('_',' ')+".");return;}
                    if(status.equals("confirm-delete")){confirm(g,session);return;}
                }catch(Exception ignored){}
                end("The record or local session changed. Reopen the form; nothing further was saved.");
            }});
        }});
    }
    private void confirm(final long g,final long session){
        AlertDialog old=dialog;if(old!=null){old.setOnDismissListener(null);old.dismiss();}TextView feedback=new TextView(h.activity());
        AlertDialog d=new AlertDialog.Builder(h.activity()).setTitle("Delete this local record?").setMessage("This changes only the saved record on this device. Cancel to keep it.").setView(feedback).setNegativeButton("Cancel",null).setPositiveButton("Delete local record",null).create();dialog=d;secure(d);
        install(d);d.getButton(DialogInterface.BUTTON_POSITIVE).setOnClickListener(new View.OnClickListener(){@Override public void onClick(View v){command(g,session,"confirm-delete","",feedback);}});
    }
}
