package com.aryan.custudentportal.rustpreview;

import android.app.AlertDialog;
import android.net.Uri;
import android.os.Looper;
import android.os.SystemClock;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.widget.EditText;
import android.widget.Switch;
import java.lang.reflect.Field;
import java.util.Collections;
import java.util.Map;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import org.robolectric.shadows.ShadowAlertDialog;
import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;
import static com.aryan.custudentportal.rustpreview.ActivityLifecycleTest.first;

/** A synthetic Activity-level admission test; neither phone sign-in nor real records. */
@RunWith(RobolectricTestRunner.class) @Config(sdk=34) @LooperMode(LooperMode.Mode.PAUSED)
public class ForecastExitTest {
    static Field field(String name)throws Exception {
        Field f=MainActivity.class.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    static WebResourceRequest req(String route,boolean gesture) {
        return request("screen/"+route,gesture,false);
    }

    private static WebResourceRequest request(String path,boolean gesture,boolean redirect) {
        return new WebResourceRequest() {
            public Uri getUrl(){return Uri.parse(OriginPolicy.APP_BASE+path);}
            public boolean hasGesture(){return gesture;}
            public boolean isForMainFrame(){return true;}
            public boolean isRedirect(){return redirect;}
            public String getMethod(){return "GET";}
            public Map<String,String> getRequestHeaders(){return Collections.emptyMap();}
        };
    }

    private static int count(View v,Class<?> kind) {
        int matches=kind.isInstance(v)?1:0;
        if(v instanceof ViewGroup) {
            ViewGroup group=(ViewGroup)v;
            for(int i=0;i<group.getChildCount();i++)matches+=count(group.getChildAt(i),kind);
        }
        return matches;
    }

    @Test public void forgedManualRoutesCannotReplacePrivateWorkspaceOrOpenAnEditor() throws Exception {
        try(PrivacyBiometricMenuTest.Fixture f=new PrivacyBiometricMenuTest.Fixture()) {
            MainActivity a=f.activity;
            WebView signedOut=first(a.findViewById(android.R.id.content));
            for (String blocked:new String[]{"forecast","forecast?attended=3&total=4&target=75",
                    "scenario","scenario?attended=3&total=4&miss=1&attend=0&target=75","new-slot"}) {
                assertTrue(signedOut.getWebViewClient().shouldOverrideUrlLoading(signedOut,req(blocked,true)));
            }
            assertEquals("login",field("route").get(a));
            assertNull(field("editor").get(a));

            WebView admitted=f.ordinaryPinUnlock(true);
            long originalHandle=field("offlineHandle").getLong(a);
            OfflineUnlockGate gate=(OfflineUnlockGate)field("offlineGate").get(a);
            assertNotNull(gate.openTicket(SystemClock.elapsedRealtime()));
            for (String blocked:new String[]{"screen/forecast","screen/scenario",
                    "screen/choose-horizon-35","screen/edit-profile","screen/new-subject","screen/edit-subject-1",
                    "screen/correct-attendance-note-1","screen/select-photo","screen/import-backup",
                    "screen/import-legacy-backup","action/manual-import","screen/edit-preferences?name=manual"}) {
                assertTrue(admitted.getWebViewClient().shouldOverrideUrlLoading(admitted,request(blocked,true,false)));
            }
            assertTrue(admitted.getWebViewClient().shouldOverrideUrlLoading(admitted,request("screen/edit-preferences",true,true)));
            assertTrue(admitted.getWebViewClient().shouldOverrideUrlLoading(admitted,req("edit-preferences",false)));
            shadowOf(Looper.getMainLooper()).idle();
            assertNull(field("editor").get(a));
            assertNull(field("documents").get(a));
            assertNull(ShadowAlertDialog.getLatestAlertDialog());
            assertEquals(originalHandle,field("offlineHandle").getLong(a));
            assertSame(admitted,first(a.findViewById(android.R.id.content)));

            // Positive control: presentation only, no manual data/credential field.
            assertTrue(admitted.getWebViewClient().shouldOverrideUrlLoading(admitted,req("edit-preferences",true)));
            AlertDialog display=PrivacyBiometricMenuTest.waitDialog("Display preferences");
            View dialog=display.getWindow().getDecorView();
            assertNotEquals(0,display.getWindow().getAttributes().flags & WindowManager.LayoutParams.FLAG_SECURE);
            assertEquals(2,count(dialog,Switch.class));
            assertEquals(0,count(dialog,EditText.class));
            display.dismiss();
            shadowOf(Looper.getMainLooper()).idle();
        }
    }
}
