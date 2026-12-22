package com.aryan.custudentportal.rustpreview;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Desktop-only exact production JNI against a disposable seeded SQLite database. */
public final class MainActivity {
    private static native long nativeNewOfflineSession();
    private static native long nativeRequestOfflineUnlock(long handle);
    private static native boolean nativeAcceptVerifiedUnlock(long handle,long challenge,String root);
    private static native void nativeLockOffline(long handle);
    private static native void nativeEndOfflineSession(long handle);
    private static native String nativeOfflineHtml(long handle,String route,String root);

    private static int assertions;
    private static void check(boolean value,String condition) {
        if(!value) throw new AssertionError(condition);
        assertions++;
    }
    private static boolean status(String out,String expected) {
        return out!=null && out.contains("\"status\":\""+expected+"\"") && out.contains("\"source\":\"local-paste\"");
    }
    private static long token(String payload) {
        Matcher found=Pattern.compile("\"ticket\":([0-9]+)").matcher(payload);
        if(!found.find()) throw new AssertionError("native payload did not contain a review ticket");
        return Long.parseLong(found.group(1));
    }
    private static void unlock(long handle,String root,boolean initial) {
        long requested=nativeRequestOfflineUnlock(handle);
        check(requested>0,"synthetic challenge available");
        boolean accepted=nativeAcceptVerifiedUnlock(handle,requested,root);
        if(initial) {
            check(!accepted,"no implicit acceptance before protected policy setup");
            check(NativePinPrompt.explicitlyChooseSystemOnlyAfterVerifiedFixtureChallenge(handle,requested,root),
                "explicit desktop fixture system-only proof");
        } else check(accepted,"new current OS lease");
    }
    private static final String HEADER="Course Name\tCourse Code\tPresent\tTotal\n";
    private static final String RAW=HEADER+"Test local astronomy\tLOCAL1\t0\t4\nOfficial fixture\tQAF001\t1\t10";

    public static void main(String[] args) {
        check(PasteRoutes.opens("https://cu-preview.invalid/action/manual-import"),"explicit app launcher accepted");
        for(String unsafe:new String[]{
            "https://cu-preview.invalid/action/manual-import?paste=text",
            "https://cu-preview.invalid/action/manual-import#paste",
            "https://cu-preview.invalid/action/manual-import-confirm",
            "https://students.cuchd.in/action/manual-import",
            "https://somebody@cu-preview.invalid/action/manual-import"
        }) check(!PasteRoutes.opens(unsafe),"no alternate app route");
        check(PasteRoutes.fitsWholeEdit(64000,3000,4000),"replacement fits without changing the user's text");
        check(!PasteRoutes.fitsWholeEdit(64000,100,2000),"whole oversized insert refused instead of truncating");
        check(!PasteRoutes.fitsWholeEdit(65000,0,Integer.MAX_VALUE),"oversize arithmetic stays bounded");
        System.load(args[0]);
        String root=args[1];
        long handle=nativeNewOfflineSession();
        try {
            check(handle>0,"native handle created");
            check(status(PasteNative.review(handle,root,"attendance",RAW),"locked"),"cannot preview before unlock");
            check(status(PasteNative.confirm(handle,root,1),"locked"),"cannot write before unlock");
            unlock(handle,root,true);
            check(status(PasteNative.review(handle,root,"profile",RAW),"unknown-section"),"no local profile upload");
            check(status(PasteNative.review(handle,root,"attendance",
                "Subject\tPresent\tTotal\tPassword\nFixture\t1\t2\tDO-NOT-READ"),
                "credential-columns-not-accepted"),"do not accept credential columns");
            StringBuilder huge=new StringBuilder();
            for(int i=0;i<65537;i++) huge.append('X');
            check(status(PasteNative.review(handle,root,"attendance",huge.toString()),"too-large"),"bound direct native input");
            String preview=PasteNative.review(handle,root,"attendance",RAW);
            check(status(preview,"review"),"recognized explicit local table");
            check(preview.contains("Test local astronomy") && !preview.contains("QAEDITORFIXTURE01"),"typed preview only, no UID");
            long t=token(preview);
            check(!nativeOfflineHtml(handle,"subjects",root).contains("Test local astronomy"),"review did not write");
            check(status(PasteNative.confirm(handle,root,t+1),"stale-review"),"wrong token is not a confirmation");
            check(!nativeOfflineHtml(handle,"subjects",root).contains("Test local astronomy"),"wrong token did not write");
            String receipt=PasteNative.confirm(handle,root,t);
            check(status(receipt,"partial") && receipt.contains("\"added\":1") && receipt.contains("\"preserved\":1"),
                "real local insert plus preserved official row");
            check(nativeOfflineHtml(handle,"subjects",root).contains("Test local astronomy"),"local save is durable");
            check(status(PasteNative.confirm(handle,root,t),"stale-review"),"confirmation cannot replay");
            t=token(PasteNative.review(handle,root,"attendance",RAW));
            receipt=PasteNative.confirm(handle,root,t);
            check(status(receipt,"nothing-added") && receipt.contains("\"added\":0"),"duplicates do not claim new writes");

            t=token(PasteNative.review(handle,root,"attendance",HEADER+"Never save stale row\tLOCAL2\t1\t4"));
            nativeLockOffline(handle);
            check(status(PasteNative.confirm(handle,root,t),"locked"),"lock cancels pending review");
            unlock(handle,root,false);
            check(status(PasteNative.confirm(handle,root,t),"stale-review"),"new unlock cannot revive review");
            check(!nativeOfflineHtml(handle,"subjects",root).contains("Never save stale row"),"stale record absent");

            long replaced=token(PasteNative.review(handle,root,"attendance",HEADER+"Never save old row\tLOCAL3\t1\t4"));
            long current=token(PasteNative.review(handle,root,"attendance",HEADER+"Never save cancelled row\tLOCAL4\t1\t4"));
            PasteNative.cancel(handle,replaced);
            check(status(PasteNative.confirm(handle,root,replaced),"stale-review"),"old review replaced");
            PasteNative.cancel(handle,current);
            check(status(PasteNative.confirm(handle,root,current),"stale-review"),"cancelled review cannot save");
            check(!nativeOfflineHtml(handle,"subjects",root).contains("Never save"),"no cancelled or stale data persisted");
        } finally {nativeEndOfflineSession(handle);}
        check(status(PasteNative.review(handle,root,"attendance",RAW),"locked"),"retired handle rejected");
        System.out.println("Paste JNI: "+assertions+" checks passed; actual SQLite, synthetic platform proof, no device claim.");
    }
}
