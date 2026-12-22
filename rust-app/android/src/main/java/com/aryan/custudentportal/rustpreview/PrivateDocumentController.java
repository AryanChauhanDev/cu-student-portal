package com.aryan.custudentportal.rustpreview;

import android.app.*;
import android.content.*;
import android.content.pm.PackageManager;
import android.graphics.*;
import android.media.ExifInterface;
import android.net.Uri;
import android.os.*;
import android.provider.MediaStore;
import android.text.Editable;
import android.text.InputType;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.Arrays;

/** OS document/photo pickers only; never install on a WebView JavaScript bridge. */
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
        int[] mergeSelected(long handle,byte[] data,char[] passphrase,boolean explicitlyLegacy);
        boolean saveReviewedPng(long handle,byte[] cleanPng);
        void releasePickerTicket(long ticket,int nonce);
        void status(String nonIdentifyingMessage);
    }
    private final Activity activity; private final Host host;private final Handler ui=new Handler(Looper.getMainLooper());
    private volatile Job active;private volatile boolean destroyed;
    private static final class Job {
        final PrivateDocumentGuard g; volatile Uri selection;volatile CancellationSignal cancel;
        volatile Closeable stream; volatile byte[] preview; Bitmap previewBitmap;AlertDialog dialog; EditText secret;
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
    boolean start(int operation){
        if(destroyed||active!=null||!host.foregroundForPrompt()||operation<1||operation>4)return false;
        long before=host.currentOfflineHandle();int nonce=PrivateDocumentGuard.nextRequest();if(before<=0||nonce<0)return false;
        long ticket=host.pinAccountForPicker(before,operation,nonce);
        PrivateDocumentGuard guard=PrivateDocumentGuard.start(operation,nonce,now(),before,ticket);
        if(guard==null)return false;Job j=new Job(guard);active=j;
        Intent intent;
        if(operation==PrivateDocumentGuard.PHOTO&&Build.VERSION.SDK_INT>=33){
            intent=new Intent(MediaStore.ACTION_PICK_IMAGES).setType("image/*");
        }else{
            intent=new Intent(operation==PrivateDocumentGuard.EXPORT?Intent.ACTION_CREATE_DOCUMENT:Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType(operation==PrivateDocumentGuard.PHOTO?"image/*":operation==PrivateDocumentGuard.EXPORT?"application/json":"*/*");
            if(operation==PrivateDocumentGuard.EXPORT)intent.putExtra(Intent.EXTRA_TITLE,"CU-academic-backup.json");
            if(operation==PrivateDocumentGuard.IMPORT||operation==PrivateDocumentGuard.LEGACY_IMPORT)
                intent.putExtra(Intent.EXTRA_MIME_TYPES,new String[]{"application/json","text/plain","application/octet-stream"});
        }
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
        int permission=j.g.operation==PrivateDocumentGuard.EXPORT?Intent.FLAG_GRANT_WRITE_URI_PERMISSION:Intent.FLAG_GRANT_READ_URI_PERMISSION;
        if(selected==null||!"content".equals(selected.getScheme())||selected.getAuthority()==null||selected.getAuthority().isEmpty()||selected.getUserInfo()!=null||selected.getFragment()!=null||
            (returned.getClipData()!=null&&returned.getClipData().getItemCount()>1)||
            activity.checkUriPermission(selected,android.os.Process.myPid(),android.os.Process.myUid(),permission)!=PackageManager.PERMISSION_GRANTED){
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
            if(j.g.operation==PrivateDocumentGuard.PHOTO){if(j.g.beginWork(now()))host.worker(new Runnable(){public void run(){preparePhoto(j);}});}
            else showReview(j);
        }});
    }
    private boolean current(Job j){long h=j.g.handle();return !destroyed&&active==j&&j.g.alive(now())&&h>0&&host.leaseCurrent(j.g.ticket,j.g.request,h);}
    private void showReview(Job j){
        if(!current(j)||!host.foregroundForPrompt()){finish(j,"The private session expired.");return;}
        boolean legacy=j.g.operation==PrivateDocumentGuard.LEGACY_IMPORT, exporting=j.g.operation==PrivateDocumentGuard.EXPORT;
        AlertDialog.Builder b=new AlertDialog.Builder(activity).setTitle(exporting?"Export encrypted academic backup":legacy?"Import a legacy academic document?":"Import encrypted academic backup")
            .setMessage(exporting?"Only academic records are exported. Use a backup passphrase of at least 12 characters. The destination may already contain an empty file from the picker.":
                legacy?"The selected document may be unencrypted. Add missing records as local imports to this verified student, without replacing existing entries. Continue?":
                "Import missing academic records for this verified student. Existing records are kept. Enter the backup passphrase, not your CUIMS password.");
        if(!legacy){EditText e=new EditText(activity);e.setSingleLine();e.setSaveEnabled(false);e.setSaveFromParentEnabled(false);e.setImportantForContentCapture(View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS);e.setImeOptions(android.view.inputmethod.EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);e.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);e.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);e.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(4096)});j.secret=e;b.setView(e);}
        b.setNegativeButton("Cancel",(d,w)->finish(j,null))
                .setPositiveButton(exporting?"Encrypt and write":legacy?"Import local records":"Verify and import",null);
        AlertDialog dialog=showSecure(j,b);
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
            if(!current(j)||!j.g.beginWork(now())){finish(j,"Private authorization expired.");return;}
            char[] pass=new char[0];if(j.secret!=null){Editable e=j.secret.getText();pass=new char[e.length()];e.getChars(0,e.length(),pass,0);e.clear();j.secret.setEnabled(false);}
            final char[] word=pass;
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setEnabled(false);
            host.worker(()->transfer(j,word,exporting,legacy));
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
    private void transfer(Job j,char[] word,boolean exporting,boolean legacy){
        byte[] data=null;String message=null;
        try{
            if(!current(j))throw new IOException();
            if(exporting){
                data=host.exportEncrypted(j.g.handle(),word);if(data==null||data.length==0||data.length>PrivateDocumentGuard.MAX_DOCUMENT||!current(j))throw new IOException();
                CancellationSignal signal=new CancellationSignal();j.cancel=signal;
                // Require replacement/truncation support; never append to an older file.
                ParcelFileDescriptor fd=activity.getContentResolver().openFileDescriptor(j.selection,"wt",signal);if(fd==null)throw new IOException();
                try(OutputStream out=new ParcelFileDescriptor.AutoCloseOutputStream(fd)){j.stream=out;
                    for(int i=0;i<data.length;){if(!current(j))throw new IOException();int n=Math.min(16384,data.length-i);out.write(data,i,n);i+=n;}out.flush();}
                j.stream=null;
                if(activity.checkUriPermission(j.selection,android.os.Process.myPid(),android.os.Process.myUid(),Intent.FLAG_GRANT_READ_URI_PERMISSION)==PackageManager.PERMISSION_GRANTED){
                    try(InputStream check=selectedInput(j)){if(!PrivateDocumentGuard.sameBytes(check,data))throw new IOException();}
                    message="Encrypted backup written and checked byte for byte.";
                }else{message="The provider accepted the encrypted backup. It did not grant access to verify the saved bytes.";}
            }else{
                try(InputStream in=selectedInput(j)){data=PrivateDocumentGuard.readBounded(in,PrivateDocumentGuard.MAX_DOCUMENT);}
                if(!current(j))throw new IOException();
                int[] receipt=host.mergeSelected(j.g.handle(),data,word,legacy);if(receipt==null||receipt.length!=3||receipt[0]<0||receipt[1]<0||receipt[2]<0)throw new IOException();
                message="Academic import: "+receipt[0]+" added, "+receipt[1]+" already present, "+receipt[2]+" skipped.";
            }
        }catch(Exception|OutOfMemoryError failed){message=exporting?"Export was not confirmed. The selected document may be empty or partial.":"Import was not confirmed. Check the document, backup passphrase and active account.";}
        finally{Arrays.fill(word,'\0');if(data!=null)Arrays.fill(data,(byte)0);j.stream=null;j.cancel=null;}
        final String result=message;ui.post(new Runnable(){public void run(){finish(j,result);}});
    }
    private void preparePhoto(Job j){
        byte[] original=null;Bitmap sampled=null,oriented=null;byte[] clean=null;
        try(InputStream in=selectedInput(j)){
            original=PrivateDocumentGuard.readBounded(in,PrivateDocumentGuard.MAX_ORIGINAL);
            BitmapFactory.Options bounds=new BitmapFactory.Options();bounds.inJustDecodeBounds=true;BitmapFactory.decodeByteArray(original,0,original.length,bounds);
            if(bounds.outWidth<1||bounds.outHeight<1||(long)bounds.outWidth*bounds.outHeight>64_000_000L||bounds.outWidth>32768||bounds.outHeight>32768)throw new IOException();
            int sample=1;while(Math.max(bounds.outWidth,bounds.outHeight)/sample>384)sample*=2;
            BitmapFactory.Options opts=new BitmapFactory.Options();opts.inSampleSize=sample;opts.inScaled=false;opts.inPreferredConfig=Bitmap.Config.ARGB_8888;
            sampled=BitmapFactory.decodeByteArray(original,0,original.length,opts);if(sampled==null)throw new IOException();
            int orientation=new ExifInterface(new ByteArrayInputStream(original)).getAttributeInt(ExifInterface.TAG_ORIENTATION,ExifInterface.ORIENTATION_NORMAL);
            Matrix m=new Matrix();switch(orientation){case 2:m.setScale(-1,1);break;case 3:m.setRotate(180);break;case 4:m.setScale(1,-1);break;case 5:m.setRotate(90);m.postScale(-1,1);break;case 6:m.setRotate(90);break;case 7:m.setRotate(-90);m.postScale(-1,1);break;case 8:m.setRotate(-90);break;default:break;}
            oriented=Bitmap.createBitmap(sampled,0,0,sampled.getWidth(),sampled.getHeight(),m,true);
            float ratio=Math.min(1f,96f/Math.max(oriented.getWidth(),oriented.getHeight()));int w=Math.max(1,Math.round(oriented.getWidth()*ratio)),h=Math.max(1,Math.round(oriented.getHeight()*ratio));
            Bitmap small=Bitmap.createScaledBitmap(oriented,w,h,true);
            try(PrivateDocumentGuard.WipingBuffer out=new PrivateDocumentGuard.WipingBuffer()){if(!small.compress(Bitmap.CompressFormat.PNG,100,out)||out.size()>128*1024)throw new IOException();clean=out.toByteArray();}
            finally{if(small!=oriented&&small!=sampled)small.recycle();}
            if(!current(j)||!j.g.returnForPhotoReview(now()))throw new IOException();
            final byte[] reviewed=clean;clean=null;ui.post(new Runnable(){public void run(){showPhotoReview(j,reviewed);}});
        }catch(Exception|OutOfMemoryError unsupported){ui.post(new Runnable(){public void run(){finish(j,"Photo preview unavailable. No photo was saved.");}});}
        finally{if(original!=null)Arrays.fill(original,(byte)0);if(clean!=null)Arrays.fill(clean,(byte)0);if(oriented!=null&&oriented!=sampled)oriented.recycle();if(sampled!=null)sampled.recycle();j.stream=null;j.cancel=null;}
    }
    private void showPhotoReview(Job j,byte[] png){
        if(!current(j)||!host.foregroundForPrompt()){Arrays.fill(png,(byte)0);finish(j,null);return;}
        Bitmap b=BitmapFactory.decodeByteArray(png,0,png.length);if(b==null){Arrays.fill(png,(byte)0);finish(j,"Photo preview unavailable.");return;}
        ImageView view=new ImageView(activity);view.setImageBitmap(b);view.setContentDescription("Selected private profile photo preview");view.setSaveEnabled(false);j.preview=png;j.previewBitmap=b;
        AlertDialog dlg=showSecure(j,new AlertDialog.Builder(activity).setTitle("Save this profile photo?")
                .setMessage("Only this resized preview is stored for this student. The original photo and its location are not kept.")
                .setView(view).setNegativeButton("Cancel",(d,w)->finish(j,null)).setPositiveButton("Save this photo",null));
        dlg.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
            if(!current(j)||!j.g.beginWork(now())){finish(j,null);return;}
            final byte[] image=j.preview;j.preview=null;
            dlg.getButton(AlertDialog.BUTTON_POSITIVE).setEnabled(false);
            host.worker(()->{boolean ok=false;try{ok=current(j)&&host.saveReviewedPng(j.g.handle(),image);}
                catch(RuntimeException failed){}finally{Arrays.fill(image,(byte)0);}
                final boolean good=ok;ui.post(()->finish(j,good?"Reviewed profile photo saved.":"Profile photo was not confirmed saved."));});
        });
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
        if(j.preview!=null){Arrays.fill(j.preview,(byte)0);j.preview=null;}if(j.previewBitmap!=null){j.previewBitmap.recycle();j.previewBitmap=null;}
        host.releasePickerTicket(j.g.ticket,j.g.request);if(message!=null&&!destroyed)host.status(message);
    }
}
