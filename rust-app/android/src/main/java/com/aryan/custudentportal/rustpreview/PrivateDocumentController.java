package com.aryan.custudentportal.rustpreview;

import android.app.*;
import android.content.*;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.*;
import android.text.Editable;
import android.text.InputType;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.Arrays;

/** A single OS CREATE_DOCUMENT export, with fresh same-account verification. No import path. */
final class PrivateDocumentController {
    interface Unlock {void result(long freshlyVerifiedOfflineHandle);}
    interface Host {
        long currentOfflineHandle();
        // Bind an opaque in-memory ticket to the current verified student, original
        // activity, requested operation and nonce; never return or display a UID.
        long pinAccountForPicker(long startingHandle,int operation,int nonce);
        // Must drive a NEW OS/PIN flow for the same student after picker return.
        // Callback on UI thread. A stale/retired handle is always rejected.
        void requireFreshSameAccount(long ticket,int nonce,Unlock cb);
        // Safe on UI and worker; refuse stale foreground/epoch/lease/other identity.
        boolean leaseCurrent(long ticket,int nonce,long newHandle);
        boolean foregroundForPrompt();
        void reevaluateOwnedWindow();
        void worker(Runnable r);
        byte[] exportEncrypted(long handle,char[] passphrase);
        void releasePickerTicket(long ticket,int nonce);
        void status(String nonIdentifyingMessage);
    }
    private final Activity activity; private final Host host;private final Handler ui=new Handler(Looper.getMainLooper());
    private volatile Job active;private volatile boolean destroyed;
    private static final class Job {
        final PrivateDocumentGuard g; volatile Uri selection;volatile CancellationSignal cancel;
        volatile Closeable stream; AlertDialog dialog; EditText secret;
        Job(PrivateDocumentGuard g){this.g=g;}
    }
    PrivateDocumentController(Activity activity,Host host){this.activity=activity;this.host=host;}
    private static long now(){return SystemClock.elapsedRealtime();}
    boolean active(){return active!=null;}
    boolean ownsFocusedDialog(){
        Job j=active;if(j==null||j.dialog==null||!j.dialog.isShowing()||j.dialog.getWindow()==null)return false;
        Window w=j.dialog.getWindow();
        return (w.getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)!=0&&w.getDecorView().hasWindowFocus();
    }
    void revokePrivateView(){
        Job j=active;
        if(j!=null&&(j.g.state()==PrivateDocumentGuard.REVIEWING||j.g.state()==PrivateDocumentGuard.WORKING))
            finish(j,null);
    }
    boolean startExport(){
        if(destroyed||active!=null||!host.foregroundForPrompt())return false;
        long before=host.currentOfflineHandle();int nonce=PrivateDocumentGuard.nextRequest();if(before<=0||nonce<0)return false;
        long ticket=host.pinAccountForPicker(before,PrivateDocumentGuard.EXPORT,nonce);
        PrivateDocumentGuard guard=PrivateDocumentGuard.start(PrivateDocumentGuard.EXPORT,nonce,now(),before,ticket);
        if(guard==null)return false;Job j=new Job(guard);active=j;
        Intent intent=new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/json").putExtra(Intent.EXTRA_TITLE,"CU-academic-backup.json");
        intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE,false);
        try{activity.startActivityForResult(intent,nonce);
            ui.postDelayed(new Runnable(){public void run(){if(active==j&&!j.g.alive(now()))finish(j,"Document selection expired. Nothing further was saved.");}},PrivateDocumentGuard.WINDOW_MS);
            return true;
        }catch(RuntimeException unavailable){finish(j,"The system picker is unavailable.");return false;}
    }
    boolean onActivityResult(int code,int result,Intent returned){
        Job j=active;if(j==null||j.g.request!=code)return false;
        if(!j.g.takeResult(code,now())){if(!j.g.alive(now()))finish(j,"The document request expired.");return true;}
        if(result!=Activity.RESULT_OK||returned==null){finish(j,null);return true;}
        Uri selected=returned.getData();
        if(selected==null||!"content".equals(selected.getScheme())||selected.getAuthority()==null||selected.getAuthority().isEmpty()||selected.getUserInfo()!=null||selected.getFragment()!=null||
            (returned.getClipData()!=null&&returned.getClipData().getItemCount()>1)||
            activity.checkUriPermission(selected,android.os.Process.myPid(),android.os.Process.myUid(),Intent.FLAG_GRANT_WRITE_URI_PERMISSION)!=PackageManager.PERMISSION_GRANTED){
            finish(j,"The picker did not grant access to one selected document.");return true;
        }
        // Keep only in memory. No persistable URI permission and no path, URI or
        // exception text in logs/status/Intent extras or saved instance state.
        j.selection=selected;ui.post(new Runnable(){public void run(){onForeground();}});return true;
    }
    void onForeground(){
        Job j=active;if(j==null||!host.foregroundForPrompt()||!j.g.requestProof(now()))return;
        host.requireFreshSameAccount(j.g.ticket,j.g.request,new Unlock(){public void result(long fresh){
            if(active!=j)return;
            if(!j.g.acceptProof(fresh,host.leaseCurrent(j.g.ticket,j.g.request,fresh),now())||!host.foregroundForPrompt()){
                finish(j,"Fresh verification of the same account is required.");return;
            }
            showReview(j);
        }});
    }
    private boolean current(Job j){long h=j.g.handle();return !destroyed&&active==j&&j.g.alive(now())&&h>0&&host.leaseCurrent(j.g.ticket,j.g.request,h);}
    private void showReview(Job j){
        if(!current(j)||!host.foregroundForPrompt()){finish(j,"The private session expired.");return;}
        AlertDialog.Builder b=new AlertDialog.Builder(activity).setTitle("Export encrypted academic backup")
            .setMessage("Only academic records are exported. Use a backup passphrase of at least 12 characters, not your CUIMS password. The selected destination may initially be empty.");
        EditText secret=new EditText(activity);
        secret.setSingleLine(true);
        secret.setSaveEnabled(false);
        secret.setSaveFromParentEnabled(false);
        secret.setImportantForContentCapture(View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS);
        secret.setImeOptions(android.view.inputmethod.EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        secret.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        secret.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);
        secret.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(4096)});
        j.secret=secret;
        b.setView(secret).setNegativeButton("Cancel",(d,w)->finish(j,null))
                .setPositiveButton("Encrypt and write",null);
        AlertDialog dialog=showSecure(j,b);
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
            if(!current(j)||!j.g.beginWork(now())){finish(j,"Private authorization expired.");return;}
            char[] pass=new char[0];if(j.secret!=null){Editable e=j.secret.getText();pass=new char[e.length()];e.getChars(0,e.length(),pass,0);e.clear();j.secret.setEnabled(false);}
            final char[] word=pass;
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setEnabled(false);
            host.worker(()->export(j,word));
        });
    }
    private AlertDialog showSecure(Job j,AlertDialog.Builder b){
        AlertDialog d=b.setOnCancelListener(x->finish(j,null)).create();j.dialog=d;
        Window w=d.getWindow();if(w!=null)w.addFlags(WindowManager.LayoutParams.FLAG_SECURE);d.show();
        if(d.getWindow()!=null){
            d.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
            d.getWindow().getDecorView().getViewTreeObserver().addOnWindowFocusChangeListener(
                    focus->host.reevaluateOwnedWindow());
        }
        return d;
    }
    private InputStream selectedInput(Job j)throws IOException{
        if(!current(j))throw new IOException();CancellationSignal signal=new CancellationSignal();j.cancel=signal;
        ParcelFileDescriptor fd=activity.getContentResolver().openFileDescriptor(j.selection,"r",signal);if(fd==null)throw new IOException();
        InputStream in=new ParcelFileDescriptor.AutoCloseInputStream(fd);j.stream=in;if(!current(j)){in.close();throw new IOException();}return in;
    }
    private void export(Job j,char[] word){
        byte[] data=null;String message;
        try{
            if(!current(j))throw new IOException();
            data=host.exportEncrypted(j.g.handle(),word);
            if(data==null||data.length==0||data.length>PrivateDocumentGuard.MAX_DOCUMENT||!current(j))throw new IOException();
            CancellationSignal signal=new CancellationSignal();j.cancel=signal;
            // Require replacement/truncation support; never append to an older file.
            ParcelFileDescriptor fd=activity.getContentResolver().openFileDescriptor(j.selection,"wt",signal);
            if(fd==null)throw new IOException();
            try(OutputStream out=new ParcelFileDescriptor.AutoCloseOutputStream(fd)){j.stream=out;
                for(int i=0;i<data.length;){if(!current(j))throw new IOException();int n=Math.min(16384,data.length-i);out.write(data,i,n);i+=n;}out.flush();}
            j.stream=null;
            // A read is permitted solely to verify our exact freshly exported bytes.
            if(activity.checkUriPermission(j.selection,android.os.Process.myPid(),android.os.Process.myUid(),Intent.FLAG_GRANT_READ_URI_PERMISSION)==PackageManager.PERMISSION_GRANTED){
                try(InputStream check=selectedInput(j)){if(!PrivateDocumentGuard.sameBytes(check,data))throw new IOException();}
                message="Encrypted backup written and checked byte for byte.";
            }else{message="The provider accepted the encrypted backup. It did not grant access to verify the saved bytes.";}
        }catch(Exception|OutOfMemoryError failed){message="Export was not confirmed. The selected document may be empty or partial.";}
        finally{Arrays.fill(word,'\0');if(data!=null)Arrays.fill(data,(byte)0);j.stream=null;j.cancel=null;}
        final String result=message;ui.post(()->finish(j,result));
    }
    void onPause(){Job j=active;if(j!=null&&j.g.state()!=PrivateDocumentGuard.PICKING&&j.g.state()!=PrivateDocumentGuard.RETURNED&&j.g.state()!=PrivateDocumentGuard.VERIFYING)finish(j,null);}
    void onDestroy(){destroyed=true;Job j=active;if(j!=null)finish(j,null);}
    private void finish(Job j,String message){
        if(active!=j)return;active=null;j.g.close();
        // A cloud-backed provider can block closing an active pipe. Never do its
        // I/O on the Activity thread or on a worker blocked waiting for that pipe.
        final CancellationSignal signal=j.cancel;final Closeable io=j.stream;
        if(signal!=null||io!=null){Thread t=new Thread(new Runnable(){public void run(){try{if(signal!=null)signal.cancel();}catch(RuntimeException ignored){}try{if(io!=null)io.close();}catch(IOException ignored){}}},"cu-picker-cancel");t.setDaemon(true);t.start();}
        j.selection=null;if(j.secret!=null){j.secret.getText().clear();j.secret=null;}
        if(j.dialog!=null){j.dialog.setOnCancelListener(null);j.dialog.dismiss();j.dialog=null;}
        host.releasePickerTicket(j.g.ticket,j.g.request);if(message!=null&&!destroyed)host.status(message);
    }
}
