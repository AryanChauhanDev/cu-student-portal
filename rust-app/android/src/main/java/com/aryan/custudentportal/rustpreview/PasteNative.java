package com.aryan.custudentportal.rustpreview;

/** Native-only service. Deliberately never registered on a WebView. */
final class PasteNative {
    private PasteNative() {}
    static native String review(long handle,String trustedPrivateRoot,String section,String explicitText);
    static native String confirm(long handle,String trustedPrivateRoot,long opaqueReview);
    static native void cancel(long handle,long opaqueReview);
}
