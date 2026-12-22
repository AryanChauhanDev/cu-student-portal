package com.aryan.custudentportal.rustpreview;
import android.app.KeyguardManager;
import android.net.Uri;
import android.os.SystemClock;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Collections;
import java.util.Map;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.*;
import org.robolectric.android.controller.ActivityController;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import org.robolectric.shadows.ShadowBuild;
import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;
import static com.aryan.custudentportal.rustpreview.ActivityLifecycleTest.*;
/** End-user transition through the production private WebViewClient, a real scoped Rust database,
 * and the public calculator renderer. No real biometric or CUIMS. */
@RunWith(RobolectricTestRunner.class) @Config(sdk=34) @LooperMode(LooperMode.Mode.PAUSED)
public class ForecastExitTest {
    static Field field(String name)throws Exception {Field f=MainActivity.class.getDeclaredField(name);f.setAccessible(true);return f;}
    static WebResourceRequest req(final String route,final boolean gesture){return new WebResourceRequest(){
        public Uri getUrl(){return Uri.parse(OriginPolicy.APP_BASE+"screen/"+route);}
        public boolean hasGesture(){return gesture;}public boolean isForMainFrame(){return true;}public boolean isRedirect(){return false;}
        public String getMethod(){return "GET";}public Map<String,String> getRequestHeaders(){return Collections.emptyMap();}
    };}
    @Test public void gestureLocksRealPrivateNotebookAndOpensEmptyPublicCalculator() throws Exception {
        ShadowBuild.setType("user");ShadowBuild.setTags("release-keys");
        KeyguardManager kg=RuntimeEnvironment.getApplication().getSystemService(KeyguardManager.class);
        shadowOf(kg).setKeyguardLocked(false);shadowOf(kg).setIsDeviceLocked(false);
        ActivityController<MainActivity> c=Robolectric.buildActivity(MainActivity.class).create();
        MainActivity a=c.get();Path p=a.getNoBackupFilesDir().toPath();
        Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwx------"));
        c.start().resume().visible().windowFocusChanged(true);waitFor(a,"Open CUIMS Students");seedSynthetic(p);
        long h=(Long)nativeCall("nativeNewOfflineSession",new Class<?>[0]);
        try {
            long token=(Long)nativeCall("nativeRequestOfflineUnlock",new Class<?>[]{long.class},h);
            assertFalse((Boolean)nativeCall("nativeAcceptVerifiedUnlockWithProof",new Class<?>[]{long.class,long.class,String.class,int.class},h,token,p.toString(),1));
            Method skip=NativePinPrompt.class.getDeclaredMethod("nativeFinishUnlock",long.class,long.class,String.class,int.class,byte[].class,byte[].class);
            skip.setAccessible(true);
            assertEquals(1,skip.invoke(null,h,token,p.toString(),1,new byte[0],new byte[0]));
            long now=SystemClock.elapsedRealtime(); OfflineUnlockGate gate=(OfflineUnlockGate)field("offlineGate").get(a);
            OfflineUnlockGate.Ticket ticket=gate.begin(now);assertTrue(gate.promptReady(ticket,token,now));
            assertTrue(gate.osVerified(ticket,OfflineUnlockGate.Proof.ORDINARY,now));assertNotNull(gate.claim(ticket,true,now));
            long remain=(Long)nativeCall("nativeOfflineLeaseRemainingMillis",new Class<?>[]{long.class},h);
            assertTrue(gate.publish(ticket,true,now,now,remain));field("offlineAttempt").set(a,ticket);field("offlineHandle").setLong(a,h);
            Method render=MainActivity.class.getDeclaredMethod("renderOffline",String.class,boolean.class);render.setAccessible(true);render.invoke(a,"prediction-35",false);
            String privateHtml=waitFor(a,"Lock saved academics and open the separate what-if calculator");
            assertTrue(privateHtml.contains("Synthetic Secret Course"));WebView v=first(a.findViewById(android.R.id.content));
            assertTrue(v.getWebViewClient().shouldOverrideUrlLoading(v,req("forecast",false)));
            assertTrue(v.getWebViewClient().shouldOverrideUrlLoading(v,req("forecast?attended=1",true)));
            assertNotNull(gate.openTicket(SystemClock.elapsedRealtime()));assertSame(v,first(a.findViewById(android.R.id.content)));
            assertTrue(v.getWebViewClient().shouldOverrideUrlLoading(v,req("forecast",true)));
            String publicHtml=waitFor(a,"Offline attendance forecast");assertFalse(publicHtml.contains("Synthetic Secret Course"));assertFalse(publicHtml.contains("QA12345"));
            assertNull(gate.openTicket(SystemClock.elapsedRealtime()));assertEquals(0L,field("offlineHandle").getLong(a));assertNull(field("offlineView").get(a));
            assertFalse(publicHtml.contains("value=\"3\""));assertFalse(publicHtml.contains("value=\"4\""));
            assertNotSame(v,first(a.findViewById(android.R.id.content)));
        } finally {nativeCall("nativeEndOfflineSession",new Class<?>[]{long.class},h);c.windowFocusChanged(false).pause().stop().destroy();}
    }
}
