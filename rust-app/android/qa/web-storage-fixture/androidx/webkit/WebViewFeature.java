package androidx.webkit;
/** Synthetic host fixture, never bundled as the AndroidX dependency. */
public final class WebViewFeature {
    public static boolean supported;
    public static boolean isFeatureSupported(String name) {
        if(!"DELETE_BROWSING_DATA".equals(name)) throw new AssertionError(name);
        return supported;
    }
}
