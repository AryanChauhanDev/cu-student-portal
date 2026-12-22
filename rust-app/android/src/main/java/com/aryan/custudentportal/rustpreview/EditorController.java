package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import org.json.JSONArray;
import org.json.JSONObject;

/** Only two display preferences are editable. No academic form or text entry is exposed. */
final class EditorController {
    interface Host {
        Activity activity();
        long currentHandle();
        String trustedPrivateRoot();
        boolean visible(long handle);
        boolean workerAllowed(long handle);
        void reevaluateOwnedWindow();
        default void actionCue() {}
        void refreshPrivatePage();
        void status(String safeText);
    }

    private final Host h;
    private final Executor worker;
    private final Handler ui=new Handler(Looper.getMainLooper());
    private long seq,handle,ticket;
    private String root;
    private AlertDialog dialog;
    private boolean busy;

    EditorController(Host h, Executor worker) { this.h=h; this.worker=worker; }

    // The caller must also validate the currently displayed, unlocked Settings route and gesture.
    boolean start(String action) {
        if (!EditorRoutes.isDisplayPreferences(action)) return false;
        final long session=h.currentHandle();
        final String path=h.trustedPrivateRoot();
        if(session<=0 || path==null || !h.visible(session)) return false;
        close();
        final long g=seq;
        handle=session;
        root=path;
        if (!queue(()-> {
            final String data=h.workerAllowed(session)
                    ? EditorNative.open(session,path,EditorRoutes.DISPLAY_PREFERENCES) : null;
            ui.post(()->opened(g,session,path,data));
        })) {
            close();
            return false;
        }
        return true;
    }

    private void opened(long g,long session,String path,String data) {
        long openedTicket=0;
        try {
            if(data==null || data.length()>8_192) throw new IllegalArgumentException();
            JSONObject reply=new JSONObject(data);
            openedTicket=reply.getLong("ticket");
            if(openedTicket<=0) throw new IllegalArgumentException();
            if(!live(g,session)) {
                cancelTicket(session,path,openedTicket);
                return;
            }
            ticket=openedTicket;
            // Never turn a Rust-provided arbitrary label/widget into a native control.
            JSONObject sheet=reply.getJSONObject("sheet");
            JSONArray fields=sheet.getJSONArray("fields");
            if(sheet.getBoolean("can_delete") || fields.length()!=2) throw new IllegalArgumentException();
            Boolean dark=null, hidden=null;
            for (int i=0;i<fields.length();i++) {
                JSONObject field=fields.getJSONObject(i);
                String key=field.getString("key");
                Object value=field.get("value");
                if (!"choice".equals(field.getString("widget"))
                        || !("true".equals(value) || "false".equals(value))) throw new IllegalArgumentException();
                if ("dark".equals(key) && dark==null) dark=Boolean.valueOf((String)value);
                else if ("hidden".equals(key) && hidden==null) hidden=Boolean.valueOf((String)value);
                else throw new IllegalArgumentException();
            }
            if(dark==null || hidden==null) throw new IllegalArgumentException();
            show(g,session,dark,hidden);
        } catch (Exception unavailable) {
            if (live(g,session)) {
                close();
                h.status("Display preferences could not be opened.");
            } else if (openedTicket>0) {
                cancelTicket(session,path,openedTicket);
            }
        }
    }

    private void show(long g,long session,boolean darkTheme,boolean hideCgpa) {
        Activity a=h.activity();
        int pad=UiChrome.dp(a,24);
        LinearLayout content=new LinearLayout(a);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(pad,UiChrome.dp(a,8),pad,UiChrome.dp(a,12));
        content.addView(UiChrome.scopeNote(a,UiChrome.dialogDark(a),"On this device",
                "These preferences change only how the app displays data. CUIMS records are not changed."));
        Switch dark=toggle(a,"Dark theme",darkTheme);
        Switch hidden=toggle(a,"Hide CGPA",hideCgpa);
        content.addView(dark);
        content.addView(hidden);
        ScrollView scroll=new ScrollView(a);
        scroll.setSaveEnabled(false);
        scroll.setSaveFromParentEnabled(false);
        scroll.addView(content);
        AlertDialog d=new AlertDialog.Builder(a).setTitle("Display preferences")
                .setView(scroll).setNegativeButton("Cancel",null).setPositiveButton("Save",null).create();
        dialog=d;
        d.setOnDismissListener(ignored->{ if(dialog==d) close(); });
        if(d.getWindow()!=null)d.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        d.show();
        Window w=d.getWindow();
        if(w==null) throw new IllegalStateException();
        w.addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        w.getDecorView().getViewTreeObserver().addOnWindowFocusChangeListener(
                focus->{ if(dialog==d)h.reevaluateOwnedWindow(); });
        for(int which:new int[]{DialogInterface.BUTTON_POSITIVE,DialogInterface.BUTTON_NEGATIVE}) {
            Button button=d.getButton(which);
            button.setAllCaps(false);
            button.setMinHeight(UiChrome.dp(a,48));
            button.setSoundEffectsEnabled(false);
        }
        d.getButton(DialogInterface.BUTTON_POSITIVE).setOnClickListener(
                view->save(g,session,d,dark.isChecked(),hidden.isChecked()));
    }

    private static Switch toggle(Activity a,String name,boolean value) {
        Switch control=new Switch(a);
        control.setText(name);
        control.setMinimumHeight(UiChrome.dp(a,48));
        control.setChecked(value);
        control.setSaveEnabled(false);
        control.setSaveFromParentEnabled(false);
        control.setSoundEffectsEnabled(false);
        return control;
    }

    private void save(long g,long session,AlertDialog current,boolean dark,boolean hidden) {
        if(!live(g,session) || !ownsFocusedDialog() || dialog!=current || busy || ticket<=0)return;
        h.actionCue();
        busy=true;
        current.getButton(DialogInterface.BUTTON_POSITIVE).setEnabled(false);
        final long t=ticket;
        final String path=root;
        final String fields=new JSONArray().put(new JSONArray().put("dark").put(Boolean.toString(dark)))
                .put(new JSONArray().put("hidden").put(Boolean.toString(hidden))).toString();
        if (!queue(()-> {
            final String result=h.workerAllowed(session) ? EditorNative.apply(session,path,t,"save",fields) : null;
            ui.post(()-> {
                if(!live(g,session) || dialog!=current)return;
                boolean saved=false;
                try { saved=result!=null && "saved".equals(new JSONObject(result).optString("status")); }
                catch (Exception ignored) { /* a malformed reply is not a save */ }
                close();
                h.status(saved ? "Display preferences saved on this device." : "Display preferences were not confirmed saved.");
                if(saved) h.refreshPrivatePage();
            });
        })) {
            close();
            h.status("Display preferences were not confirmed saved.");
        }
    }

    private boolean live(long g,long session) {
        return g==seq && handle==session && h.visible(session);
    }

    private boolean queue(Runnable task) {
        try { worker.execute(task);return true; }
        catch (RejectedExecutionException retired) { return false; }
    }

    private void cancelTicket(long session,String path,long t) {
        if(session>0 && t>0 && path!=null) queue(()->EditorNative.apply(session,path,t,"cancel",""));
    }

    void close() {
        seq++;
        cancelTicket(handle,root,ticket);
        ticket=0;handle=0;root=null;busy=false;
        if(dialog!=null) {
            AlertDialog old=dialog;
            dialog=null;
            old.setOnDismissListener(null);
            old.dismiss();
            h.reevaluateOwnedWindow();
        }
    }

    boolean ownsFocusedDialog() {
        AlertDialog d=dialog;
        if(d==null || !d.isShowing() || d.getWindow()==null)return false;
        Window w=d.getWindow();
        View decor=w.getDecorView();
        return (w.getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)!=0
                && decor.isShown() && decor.hasWindowFocus();
    }
}
