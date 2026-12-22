package com.aryan.custudentportal.rustpreview;
import androidx.webkit.WebViewFeature;
import androidx.webkit.WebStorageCompat;
import java.lang.reflect.Method;
public final class BrowserCleanupFixtureTest {
    private static int checks;
    private static void assertThat(boolean yes) {
        checks++;
        if (!yes) throw new AssertionError("cleanup check "+checks);
    }
    public static void main(String[] args) {
        if (args.length==0) {
            assertThat(PreviewBrowserData.supportedCleanup()==null);
            System.out.println("Browser capability unavailable safely without the optional dependency.");
            return;
        }
        final int[] confirmations={0};
        Runnable completed=()->confirmations[0]++;
        assertThat(PreviewBrowserData.supportedCleanup()==null);
        assertThat(!PreviewBrowserData.delete(null,completed));
        assertThat(WebStorageCompat.calls==0 && confirmations[0]==0);
        WebViewFeature.supported=true;
        Method api=PreviewBrowserData.supportedCleanup();
        assertThat(api!=null && "deleteBrowsingData".equals(api.getName()));
        assertThat(PreviewBrowserData.delete(api,completed));
        assertThat(WebStorageCompat.calls==1 && confirmations[0]==0 && WebStorageCompat.staged!=null);
        WebStorageCompat.staged.run();
        assertThat(confirmations[0]==1);
        WebStorageCompat.fail=true;
        assertThat(!PreviewBrowserData.delete(api,completed));
        assertThat(confirmations[0]==1);
        System.out.println("Browser cleanup API fixture: "+checks+" checked, not a real WebView.");
    }
}
