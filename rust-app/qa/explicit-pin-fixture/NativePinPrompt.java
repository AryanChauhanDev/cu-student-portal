package com.aryan.custudentportal.rustpreview;
/** Synthetic desktop helper using real JNI; never part of the Android APK. */
final class NativePinPrompt {
    private static native int nativeStage(long handle,long challenge,String root);
    private static native int nativeFinishUnlock(long handle,long challenge,String root,int action,byte[] first,byte[] repeat);
    static boolean explicitlyChooseSystemOnlyAfterVerifiedFixtureChallenge(long handle,long challenge,String root) {
        return nativeStage(handle,challenge,root)==2
            && nativeFinishUnlock(handle,challenge,root,1,new byte[0],new byte[0])==1;
    }
}
