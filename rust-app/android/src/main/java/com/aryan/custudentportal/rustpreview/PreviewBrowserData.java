package com.aryan.custudentportal.rustpreview;

import android.webkit.WebStorage;
import java.lang.reflect.Method;

/** Optional public AndroidX WebKit capability; never uses Android hidden APIs or directory deletion. */
final class PreviewBrowserData {
    private PreviewBrowserData() {}
    private static final String FEATURE = "DELETE_BROWSING_DATA";

    // The command-line preview builder can operate without AndroidX. Only the actual
    // packaged official dependency + provider feature can enable a destructive flow.
    // Reflection here is to public AndroidX API (documented since WebKit 1.13.0).
    static Method supportedCleanup() {
        try {
            Class<?> feature=Class.forName("androidx.webkit.WebViewFeature");
            Object supported=feature.getMethod("isFeatureSupported",String.class).invoke(null,FEATURE);
            if (!Boolean.TRUE.equals(supported)) return null;
            return Class.forName("androidx.webkit.WebStorageCompat")
                    .getMethod("deleteBrowsingData",WebStorage.class,Runnable.class);
        } catch(ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return null;
        }
    }

    // Requires the system-owned app default profile, and an already quiesced
    // browser. Never fall back to WebStorage.deleteAllData: it has no completion.
    static boolean delete(Method publicApi,Runnable completed) {
        if (publicApi==null || completed==null) return false;
        try {
            publicApi.invoke(null,WebStorage.getInstance(),completed);
            return true;
        } catch(ReflectiveOperationException | RuntimeException | LinkageError uncertain) {
            return false;
        }
    }
}
