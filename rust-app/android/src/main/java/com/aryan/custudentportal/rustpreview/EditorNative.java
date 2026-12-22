package com.aryan.custudentportal.rustpreview;
// Package-private native dialog API. No @JavascriptInterface or Intent receiver.
final class EditorNative {
    private EditorNative() {}
    static native String documentAt(long handle,String trustedPrivateRoot,String route,int isoDay,int minute);
    static native String document(long handle,String trustedPrivateRoot,String route);
    static native String open(long handle, String trustedPrivateRoot, String localAction);
    static native String apply(long handle, String trustedPrivateRoot, long ticket, String operation, String fields);
}
