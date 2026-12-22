package androidx.webkit;
import android.webkit.WebStorage;
/** Synthetic API contract adapter; no app or website data exists in this process. */
public final class WebStorageCompat {
    public static int calls;
    public static boolean fail;
    public static Runnable staged;
    public static void deleteBrowsingData(WebStorage profile,Runnable done) {
        if (profile!=WebStorage.getInstance()) throw new AssertionError("wrong profile");
        calls++;
        if (fail) throw new UnsupportedOperationException();
        staged=done;
    }
}
