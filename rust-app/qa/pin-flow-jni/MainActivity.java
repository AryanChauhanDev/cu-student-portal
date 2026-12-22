package com.aryan.custudentportal.rustpreview;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

/** Desktop-only JNI signature fixture: the OS credential callback is simulated. */
public final class MainActivity {
    private static native long nativeNewOfflineSession();
    private static native void nativeEndOfflineSession(long session);
    private static native long nativeRequestOfflineUnlock(long session);
    private static native long nativeRequestPortalUnlock(long session);
    private static native boolean nativeAcceptVerifiedUnlock(long session,long challenge,String noBackupRoot);
    private static native boolean nativeAcceptVerifiedUnlockWithProof(long session,long challenge,String noBackupRoot,int proof);
    private static native void nativeLockOffline(long session);
    private static native String nativeOfflineHtml(long session,String route,String noBackupRoot);
    private static native long nativeNewAttendanceSession();
    private static native void nativeEndAttendanceSession(long session);
    private static native String nativeReviewAttendance(long session,String wire,String origin,long epoch);
    private static native String nativeCommitAttendance(long session,String wire,String origin,String root,long epoch);
    private static native String nativeCommitAttendanceWithOfflineSession(long session,String wire,String origin,String root,long epoch,long handle);

    private static final String ORIGIN="https://students.cuchd.in";
    private static final String UID="QAPINFLOW001";
    private static final byte[] EMPTY=new byte[0];
    private static int checks;
    private static void yes(boolean result,String message){ checks++; if(!result)throw new AssertionError(message); }
    private static boolean says(String v,String what){return v!=null&&v.contains(what);}
    private static String wire(int attended) {
        return "{\"ok\":true,\"origin\":\""+ORIGIN+"\",\"studentUid\":\""+UID+"\",\"tables\":[{\"headers\":[\"Subject\",\"Present\",\"Total\"],\"rows\":[[\"Synthetic Calculus\",\""+attended+"\",\"10\"]]}],\"truncated\":false,\"rejectedRows\":0}";
    }
    private static byte[] localPin(){ return new byte[]{'4','2','3','6'}; }
    private static boolean cleared(byte[] v){return Arrays.equals(v,new byte[v.length]);}
    private static String commit(String root,int count,long offline,boolean legacy) {
        long review=nativeNewAttendanceSession();
        try {
            String payload=wire(count);
            yes(says(nativeReviewAttendance(review,payload,ORIGIN,7),"Preview only"),"fresh synthetic review");
            return legacy ? nativeCommitAttendance(review,payload,ORIGIN,root,7)
                : nativeCommitAttendanceWithOfflineSession(review,payload,ORIGIN,root,7,offline);
        } finally {nativeEndAttendanceSession(review);}
    }
    private static void checkStrongProof(String root,long h) {
        nativeLockOffline(h);
        long challenge=nativeRequestOfflineUnlock(h);
        yes(!nativeAcceptVerifiedUnlockWithProof(h,challenge,root,2),"strong OS result does not replace app PIN before opt-in");
        yes(NativePinPrompt.nativeStage(h,challenge,root)==154,"before opt-in a strong result still requires PIN");
        byte[] current=localPin();
        yes(NativePinPrompt.nativeFinishUnlock(h,challenge,root,3,current,EMPTY)==1 && cleared(current),
                "explicit available app PIN yields current offline lease");
        long setting=NativePinPrompt.nativeRequestSetting(h,4,root);
        current=localPin();
        yes(setting>0 && NativePinPrompt.nativeApplySetting(h,setting,root,current,EMPTY,EMPTY)==1 && cleared(current),
                "explicit opt-in authenticated with current PIN");
        yes(nativeOfflineHtml(h,"home",root)==null,"policy change revokes old lease");
        challenge=nativeRequestOfflineUnlock(h);
        yes(!nativeAcceptVerifiedUnlockWithProof(h,challenge,root,0),"unrecognized JNI evidence rejected");
        yes(!nativeAcceptVerifiedUnlockWithProof(h,challenge,root,2),"retired unsupported evidence challenge cannot be retried as strong");
        challenge=nativeRequestOfflineUnlock(h);
        yes(!nativeAcceptVerifiedUnlockWithProof(h,challenge,root,1),"ordinary OS device proof still requires app PIN after strong opt-in");
        yes(nativeOfflineHtml(h,"home",root)==null,"ordinary still cannot show protected data");
        challenge=nativeRequestOfflineUnlock(h);
        yes(nativeAcceptVerifiedUnlockWithProof(h,challenge,root,2),"fresh, synthetic typed strong proof accepted only after explicit opt-in");
        yes(says(nativeOfflineHtml(h,"home",root),"Synthetic Calculus"),"authorized synthetic strong lease reads real scoped database");
        setting=NativePinPrompt.nativeRequestSetting(h,5,root);
        current=localPin();
        yes(setting>0 && NativePinPrompt.nativeApplySetting(h,setting,root,current,EMPTY,EMPTY)==1 && cleared(current),
                "strong alternative explicitly disabled with current PIN");
        challenge=nativeRequestOfflineUnlock(h);
        yes(!nativeAcceptVerifiedUnlockWithProof(h,challenge,root,2),"disabling restores mandatory PIN for strong result");
    }
    public static void main(String[] args) {
        if(args.length!=2)throw new IllegalArgumentException("Use the runner's synthetic private directory");
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        String root=Path.of(args[1]).toAbsolutePath().toString();
        yes(Files.isDirectory(Path.of(root)),"fixture path exists");
        yes(NativePinPrompt.nativePortalAccess(0,root)==1,"unbound-only first portal");
        yes(says(commit(root,8,0,true),"Confirmed local save: 1 of 1"),"first explicit reviewed save binds matching account");
        yes(NativePinPrompt.nativePortalAccess(0,root)==2,"returning local policy required after bind");
        yes(!says(commit(root,9,0,true),"Confirmed local save"),"legacy returning JNI write refused");
        long h=nativeNewOfflineSession();
        try {
            yes(h>0,"allocated private handle");
            yes(nativeOfflineHtml(h,"home",root)==null,"private local Home is locked");
            yes(NativePinPrompt.nativeStage(h,1,root)==0,"no PIN prompt before simulated OS success");
            long setup=nativeRequestOfflineUnlock(h);
            yes(setup>0&&!nativeAcceptVerifiedUnlock(h,setup,root),"simulated system success alone cannot use unset app PIN policy");
            yes(NativePinPrompt.nativeStage(h,setup,root)==2,"trusted native setup stage is present");
            long remaining=NativePinPrompt.nativeStageRemainingMillis(h,setup,root);
            yes(remaining>0&&remaining<=60_000,"bounded native setup opportunity");
            yes(nativeOfflineHtml(h,"home",root)==null,"no accidental academic read from setup stage");
            byte[] p=localPin(), again=localPin();
            yes(NativePinPrompt.nativeFinishUnlock(h,setup,root,2,p,again)==1,"local enrolled PIN resolved exact setup challenge");
            yes(cleared(p)&&cleared(again),"JNI input arrays cleared");
            yes(says(nativeOfflineHtml(h,"home",root),"Synthetic Calculus"),"authorized Home reads real saved fixture");
            yes(NativePinPrompt.nativePortalAccess(h,root)==3,"confirmed owner can transfer current lease");
            nativeLockOffline(h);
            yes(NativePinPrompt.nativePortalAccess(h,root)==2,"lock clears returning admission");
            yes(!says(commit(root,9,h,false),"Confirmed local save"),"locked stale handle cannot update bound account");
            long returning=nativeRequestPortalUnlock(h);
            yes(returning>0&&!nativeAcceptVerifiedUnlock(h,returning,root),"returning ordinary OS result does not bypass app PIN");
            yes(NativePinPrompt.nativeStage(h,returning,root)==154,"current app PIN length and attempts visible only to native dialog");
            byte[] wrong=new byte[]{'7','7','7','7'};
            yes(NativePinPrompt.nativeFinishUnlock(h,returning,root,3,wrong,EMPTY)==204 && cleared(wrong),"incorrect PIN is consumed and counted");
            yes(NativePinPrompt.nativePortalAccess(h,root)==2,"wrong PIN does not reopen returning portal");
            byte[] pin=localPin();
            yes(NativePinPrompt.nativeFinishUnlock(h,returning,root,3,pin,EMPTY)==1 && cleared(pin),"correct local PIN admits returning portal");
            yes(nativeOfflineHtml(h,"home",root)==null,"portal-only lease is not a private read lease");
            yes(NativePinPrompt.nativeRequestSetting(h,3,root)==0,"portal-only lease cannot change app PIN settings");
            yes(says(commit(root,9,h,false),"Confirmed local save: 1 of 1"),"matching current returning lease commits exact reviewed attendance update");
            yes(!says(commit(root,7,0,true),"Confirmed local save"),"second legacy returning JNI mutation refused");
            checkStrongProof(root,h);
        } finally { nativeEndOfflineSession(h); }
        yes(NativePinPrompt.nativePortalAccess(h,root)==2,"destroyed handle cannot reopen bound portal");
        System.out.println("PinFlowJni: "+checks+" checks passed");
    }
}

/** Identical native class and signatures, not the actual Android dialog. */
final class NativePinPrompt {
    static native int nativePortalAccess(long offlineHandle,String noBackupRoot);
    static native int nativeStage(long handle,long token,String noBackupRoot);
    static native long nativeStageRemainingMillis(long handle,long token,String noBackupRoot);
    static native int nativeFinishUnlock(long handle,long token,String noBackupRoot,int action,byte[] first,byte[] repeat);
    static native long nativeRequestSetting(long handle,int operation,String noBackupRoot);
    static native int nativeApplySetting(long handle,long token,String noBackupRoot,byte[] current,byte[] proposed,byte[] repeat);
}
