package com.aryan.custudentportal.rustpreview;

/** Calls retired, preserved JNI symbols against a disposable account. */
public final class MainActivity {
    static native long nativeNewOfflineSession();
    static native long nativeRequestOfflineUnlock(long h);
    static native boolean nativeAcceptVerifiedUnlock(long h,long token,String root);
    static native void nativeLockOffline(long h);
    static native void nativeEndOfflineSession(long h);
    static native String nativeOfflineHtml(long h,String route,String root);
    static int n;
    static void check(boolean valid,String message) {
        if (!valid) throw new AssertionError(message);
        n++;
    }
    static boolean denied(String reply) {
        return "{\"status\":\"cuims-only\",\"source\":\"disabled\"}".equals(reply);
    }
    static void denyAll(long h,String root) {
        String text="Course Name\tCourse Code\tPresent\tTotal\nLocal synthetic course\tLOCAL1\t1\t5";
        for (String route : new String[]{"attendance","marks","result","fees","profile","unknown",null}) {
            check(denied(PasteNative.review(h,root,route,text)),"no payload preview for "+route);
        }
        check(denied(PasteNative.review(h,root,"attendance",null)),"null, oversized or credential-bearing payloads not read");
        check(denied(PasteNative.review(h,root,"attendance","x".repeat(65537))),"oversized payload never parsed");
        check(denied(PasteNative.review(h,root,"profile","UID\tPassword\nSynthetic\tnot processed")),
            "credential-like fixture never parsed or echoed");
        for (long ticket : new long[]{-1,0,1,Long.MAX_VALUE}) {
            check(denied(PasteNative.confirm(h,root,ticket)),"stale or forged confirmation denied");
            PasteNative.cancel(h,ticket);
        }
    }
    public static void main(String[] args) {
        System.load(args[0]); String root=args[1];
        for (String suffix:new String[]{"","-review","-confirm","-cancel","?data=private"}) {
            check(!PasteRoutes.opens("https://cu-preview.invalid/action/manual-import"+suffix),"paste URL denied");
        }
        long h=nativeNewOfflineSession();
        denyAll(h,root);
        long challenge=nativeRequestOfflineUnlock(h);
        check(challenge>0&&!nativeAcceptVerifiedUnlock(h,challenge,root),"simulated platform proof granted no implicit unlock");
        check(NativePinPrompt.explicitlyChooseSystemOnlyAfterVerifiedFixtureChallenge(h,challenge,root),"explicit fixture consent");
        String official=nativeOfflineHtml(h,"subjects",root);
        check(official!=null&&official.contains("Official fixture")&&!official.contains("Preserved legacy fixture"),"only approved namespace renders");
        denyAll(h,root);
        check(official.equals(nativeOfflineHtml(h,"subjects",root)),"approved snapshot untouched");
        nativeLockOffline(h);
        denyAll(h,root);
        nativeEndOfflineSession(h);
        denyAll(h,null);
        System.out.println("Retired paste JNI: "+n+" denial and read-only fixture checks passed.");
    }
}
