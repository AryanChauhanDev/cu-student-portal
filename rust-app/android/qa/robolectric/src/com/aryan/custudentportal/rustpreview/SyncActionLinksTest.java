package com.aryan.custudentportal.rustpreview;
import android.app.KeyguardManager;
import android.content.ClipboardManager;
import android.net.Uri;
import android.os.Looper;
import android.os.SystemClock;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Collections;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.*;
import org.robolectric.android.controller.ActivityController;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import org.robolectric.shadows.ShadowAlertDialog;
import org.robolectric.shadows.ShadowBuild;
import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;
import static com.aryan.custudentportal.rustpreview.ActivityLifecycleTest.*;
import static com.aryan.custudentportal.rustpreview.ForecastExitTest.field;
@RunWith(RobolectricTestRunner.class) @Config(sdk=34) @LooperMode(LooperMode.Mode.PAUSED)
public class SyncActionLinksTest {
    static WebResourceRequest request(final String path,final boolean gesture) { return new WebResourceRequest(){
        public Uri getUrl(){return Uri.parse(OriginPolicy.APP_BASE+path);}
        public boolean isForMainFrame(){return true;} public boolean hasGesture(){return gesture;}
        public boolean isRedirect(){return false;} public String getMethod(){return "GET";}
        public Map<String,String> getRequestHeaders(){return Collections.emptyMap();}
    }; }
    @Test public void protectedSettingsAndSyncOfferOfficialEntryAndRedactedCopyButNotPaste() throws Exception {
        ShadowBuild.setType("user");ShadowBuild.setTags("release-keys");
        KeyguardManager kg=RuntimeEnvironment.getApplication().getSystemService(KeyguardManager.class);
        shadowOf(kg).setKeyguardLocked(false);shadowOf(kg).setIsDeviceLocked(false);
        ActivityController<MainActivity> c=Robolectric.buildActivity(MainActivity.class).create();
        MainActivity a=c.get();Path p=a.getNoBackupFilesDir().toPath();
        Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwx------"));
        c.start().resume().visible().windowFocusChanged(true);waitFor(a,"Login with CUIMS");seedSynthetic(p);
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
            Method render=MainActivity.class.getDeclaredMethod("renderOffline",String.class,boolean.class);render.setAccessible(true);
            String u=String.valueOf(nativeCall("nativeHtml",new Class<?>[]{String.class},"login"));
            assertFalse(u.contains("action/manual-import"));assertFalse(u.contains("screen/copy-sync-status"));
            ClipboardManager clip=a.getSystemService(ClipboardManager.class);assertFalse(clip.hasPrimaryClip());
            for(String route:new String[]{"settings","sync","autosync"}){
                render.invoke(a,route,false);
                long limit=System.nanoTime()+TimeUnit.SECONDS.toNanos(5);
                while(!route.equals(field("offlineRoute").get(a)) && System.nanoTime()<limit) {
                    shadowOf(Looper.getMainLooper()).idle();Thread.sleep(15);
                }
                assertEquals(route,field("offlineRoute").get(a));
                String html=waitFor(a,"href=\"/screen/copy-sync-status\"");
                assertFalse(html.contains("/action/manual-import"));
                assertFalse(html.contains("/screen/import-backup"));
                assertFalse(html.contains("/screen/import-legacy-backup"));
                assertTrue(html.contains("href=\"/screen/copy-sync-status\""));
                if (!"settings".equals(route)) {
                    assertTrue(html.contains("href=\"/portal/students\""));
                    assertFalse(html.contains("/portal/uims"));
                }
            }
            WebView v=first(a.findViewById(android.R.id.content));
            assertTrue(v.getWebViewClient().shouldOverrideUrlLoading(v,request("screen/copy-sync-status",false)));
            assertFalse(clip.hasPrimaryClip());
            assertTrue(v.getWebViewClient().shouldOverrideUrlLoading(v,request("screen/copy-sync-status",true)));
            long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(4);
            while(!clip.hasPrimaryClip() && System.nanoTime()<end){shadowOf(Looper.getMainLooper()).idle();Thread.sleep(15);}
            assertTrue("No copy after deliberate local gesture",clip.hasPrimaryClip());
            String safe=String.valueOf(clip.getPrimaryClip().getItemAt(0).getText());
            assertTrue(safe.contains("Locally confirmed CUIMS sync receipts"));
            assertFalse(safe.contains("QA12345"));assertFalse(safe.contains("Synthetic Secret Course"));
            assertTrue(v.getWebViewClient().shouldOverrideUrlLoading(v,request("action/manual-import",false)));
            assertTrue(v.getWebViewClient().shouldOverrideUrlLoading(v,request("action/manual-import",true)));
            assertTrue(v.getWebViewClient().shouldOverrideUrlLoading(v,request("portal/uims",true)));
            shadowOf(Looper.getMainLooper()).idle();
            assertNull(ShadowAlertDialog.getLatestAlertDialog());
            assertFalse(field("launchingPortal").getBoolean(a));
            assertSame(v,first(a.findViewById(android.R.id.content)));
        } finally {nativeCall("nativeEndOfflineSession",new Class<?>[]{long.class},h);c.windowFocusChanged(false).pause().stop().destroy();}
    }
}
