package com.aryan.custudentportal.rustpreview;

import android.app.KeyguardManager;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.WebView;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.concurrent.TimeUnit;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.android.controller.ActivityController;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import org.robolectric.shadows.ShadowBuild;
import org.robolectric.shadows.ShadowWebView;
import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;

/** Actual Activity + Rust JNI; Android SDK and WebView are simulated, no sign-in. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk=34)
@LooperMode(LooperMode.Mode.PAUSED)
public class ActivityLifecycleTest {
    static WebView first(View node) {
        if(node instanceof WebView) return (WebView)node;
        if(node instanceof ViewGroup) { ViewGroup g=(ViewGroup)node;
            for(int i=0;i<g.getChildCount();i++){WebView w=first(g.getChildAt(i));if(w!=null)return w;}
        }
        return null;
    }
    private static String page(MainActivity activity){
        WebView w=first(activity.findViewById(android.R.id.content));
        if(w==null)return ""; ShadowWebView.LoadDataWithBaseURL d=shadowOf(w).getLastLoadDataWithBaseURL();
        return d==null||d.data==null?"":d.data;
    }
    static String waitFor(MainActivity activity,String phrase) throws InterruptedException {
        long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(8);
        String last;
        do {shadowOf(Looper.getMainLooper()).idle(); last=page(activity);
            if(last.contains(phrase))return last;
            Thread.sleep(15);
        } while(System.nanoTime()<end);
        fail("Missing "+phrase+"; title="+(last.contains("<title>")?
            last.substring(last.indexOf("<title>"),last.indexOf("</title>")+8):"no Rust document"));
        return "";
    }
    static Object nativeCall(String name,Class<?>[] args,Object... values) throws Exception {
        Method method=MainActivity.class.getDeclaredMethod(name,args); method.setAccessible(true);return method.invoke(null,values);
    }
    static void seedSynthetic(Path root) throws Exception {
        // Private test data only; not a replacement for interacting with CUIMS.
        Files.setPosixFilePermissions(root,PosixFilePermissions.fromString("rwx------"));
        String origin="https://students.cuchd.in";
        String raw="{\"ok\":true,\"origin\":\""+origin+"\",\"studentUid\":\"QA12345\",\"tables\":[{\"headers\":[\"Subject\",\"Present\",\"Total\"],\"rows\":[[\"Synthetic Secret Course\",\"3\",\"4\"]]}],\"truncated\":false,\"rejectedRows\":0}";
        long id=(Long)nativeCall("nativeNewAttendanceSession",new Class<?>[0]);
        assertTrue(id>0);
        try {
            Object review=nativeCall("nativeReviewAttendance",new Class<?>[]{long.class,String.class,String.class,long.class},id,raw,origin,1L);
            assertTrue(review instanceof String && ((String)review).contains("Synthetic Secret Course"));
            Object receipt=nativeCall("nativeCommitAttendanceWithOfflineSession",new Class<?>[]{long.class,String.class,String.class,String.class,long.class,long.class},id,raw,origin,root.toString(),1L,0L);
            assertTrue(receipt instanceof String && ((String)receipt).contains("saved"));
        } finally {nativeCall("nativeEndAttendanceSession",new Class<?>[]{long.class},id);}
    }
    @Test public void packagedCaptureScriptsFitBoundAndLoadVerbatim() throws Exception {
        ActivityController<MainActivity> c=Robolectric.buildActivity(MainActivity.class).create();
        try {
            MainActivity a=c.get();
            Method loader=MainActivity.class.getDeclaredMethod("readCaptureScript",String.class);
            loader.setAccessible(true);
            Field limit=MainActivity.class.getDeclaredField("MAX_SCRIPT_BYTES");limit.setAccessible(true);
            for(String name : new String[]{"cuims_attendance_capture.js","cuims_visible_section.js"}) {
                byte[] packaged;
                try(java.io.InputStream in=a.getAssets().open(name);
                    java.io.ByteArrayOutputStream out=new java.io.ByteArrayOutputStream()) {
                    byte[] chunk=new byte[4096];
                    for(int n;(n=in.read(chunk))!=-1;) out.write(chunk,0,n);
                    packaged=out.toByteArray();
                }
                String loaded=(String)loader.invoke(a,name);
                assertNotNull("Packaged "+name+" ("+packaged.length+" bytes) must load inside the native APK-asset budget",loaded);
                assertTrue("fixed packaged asset must remain bounded",packaged.length<=limit.getInt(null));
                assertEquals(new String(packaged,java.nio.charset.StandardCharsets.UTF_8),loaded);
            }
            assertNull("missing packaged asset must not produce a synthetic script",loader.invoke(a,"missing-capture-script.js"));
            Method bounded=MainActivity.class.getDeclaredMethod("readPackagedCapture",java.io.InputStream.class);
            bounded.setAccessible(true);
            byte[] atLimit=new byte[limit.getInt(null)];java.util.Arrays.fill(atLimit,(byte)'x');
            assertEquals("exact fixed byte budget remains inclusive",atLimit.length,
                    ((String)bounded.invoke(null,new java.io.ByteArrayInputStream(atLimit))).length());
            assertNull("one byte over the packaged budget remains rejected",
                    bounded.invoke(null,new java.io.ByteArrayInputStream(new byte[atLimit.length+1])));
            assertNull("empty packaged script remains rejected",
                    bounded.invoke(null,new java.io.ByteArrayInputStream(new byte[0])));

        } finally { c.destroy(); }
    }
    @Test public void privateStartupWaitsReadsRegistryAndNeverShowsSavedRowsBeforeUnlock() throws Exception {
        ShadowBuild.setType("user");ShadowBuild.setTags("release-keys");
        KeyguardManager keyguard=RuntimeEnvironment.getApplication().getSystemService(KeyguardManager.class);
        shadowOf(keyguard).setKeyguardLocked(false);shadowOf(keyguard).setIsDeviceLocked(false);
        ActivityController<MainActivity> one=Robolectric.buildActivity(MainActivity.class).create();
        MainActivity a=one.get();
        assertTrue(page(a).contains("Opening CU Student Portal"));
        assertTrue((a.getWindow().getAttributes().flags & WindowManager.LayoutParams.FLAG_SECURE)!=0);
        WebView view=first(a.findViewById(android.R.id.content)); assertNotNull(view);
        assertFalse(view.getSettings().getJavaScriptEnabled());assertTrue(view.getSettings().getBlockNetworkLoads());
        Path dir=a.getNoBackupFilesDir().toPath();
        Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwx------"));
        one.start().resume().visible().windowFocusChanged(true);
        String login=waitFor(a,"Login with CUIMS");
        assertFalse(login.contains("Synthetic Secret Course"));
        assertTrue(login.contains("href=\"/portal/students\""));
        assertFalse(login.contains("/portal/uims"));
        assertFalse(login.contains("/offline/unlock"));
        assertFalse(login.contains("/screen/forecast"));
        assertFalse(login.contains("/screen/scenario"));
        assertFalse(login.contains("<form"));
        assertTrue(view.getWebViewClient().shouldOverrideUrlLoading(view,SyncActionLinksTest.request("portal/uims",true)));
        assertTrue(view.getWebViewClient().shouldOverrideUrlLoading(view,SyncActionLinksTest.request("portal/students",false)));
        assertFalse(ForecastExitTest.field("launchingPortal").getBoolean(a));
        seedSynthetic(dir);
        // Simulate an already-owned first CUIMS pane's terminal callback; no page or network is opened.
        WebView firstPane=new WebView(a);
        PortalPaneLease firstPermit=PortalPaneLease.acquire(0,android.os.SystemClock.elapsedRealtime(),0,true);
        assertNotNull(firstPermit);
        ForecastExitTest.field("portal").set(a,firstPane);
        ForecastExitTest.field("portalPermit").set(a,firstPermit);
        Method ended=MainActivity.class.getDeclaredMethod("closeAfterFirstSave",WebView.class,PortalPaneLease.class);
        ended.setAccessible(true);
        assertTrue((Boolean)ended.invoke(a,firstPane,firstPermit));
        android.app.AlertDialog notice=org.robolectric.shadows.ShadowAlertDialog.getLatestAlertDialog();
        if(notice!=null && notice.isShowing()) notice.dismiss();
        one.windowFocusChanged(true);
        String rechecked=waitFor(a,"Unlock saved academics");
        assertFalse(rechecked.contains("Synthetic Secret Course"));
        assertFalse(rechecked.contains("href=\"/portal/students\""));
        one.windowFocusChanged(false).pause().stop().destroy();
        // Fresh Activity. Same persistent private sandbox; no reused login/PIN authority.
        ActivityController<MainActivity> two=Robolectric.buildActivity(MainActivity.class).create();
        MainActivity b=two.get();assertTrue(page(b).contains("Opening CU Student Portal"));
        two.start().resume().visible().windowFocusChanged(true);
        String returning=waitFor(b,"Welcome back");
        assertTrue(returning.contains("Unlock saved academics"));assertFalse(returning.contains("Synthetic Secret Course"));
        assertFalse(returning.contains("QA12345"));assertFalse(returning.contains("href=\"/screen/home"));
        two.windowFocusChanged(false).pause().stop().destroy();
        shadowOf(keyguard).setIsDeviceLocked(true);
        ActivityController<MainActivity> locked=Robolectric.buildActivity(MainActivity.class).create().start().resume().visible().windowFocusChanged(true);
        String denied=waitFor(locked.get(),"Workspace unavailable");
        assertFalse(denied.contains("Synthetic Secret Course"));assertFalse(denied.contains("Welcome back"));
        locked.windowFocusChanged(false).pause().stop().destroy();
    }
    @Test public void onlyNativeConfirmedReceiptCanMarkSuccessfulSectionSave() {
        String marker = "<!--cuims-native-save-confirmed-->";
        assertTrue(PortalSections.confirmedWrite("<!doctype html>" + marker + "<html lang=\"en\">"));
        assertFalse(PortalSections.confirmedWrite(null));
        assertFalse(PortalSections.confirmedWrite("<!doctype html><html><p>0 records saved</p>"));
        assertFalse(PortalSections.confirmedWrite("<!doctype html><html><p>" + marker + "</p>"));
        assertFalse(PortalSections.confirmedWrite("<!doctype html>" + marker + "<script>"));
    }

    private static Field field(Object owner,String name) throws Exception {
        Field f=owner.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    @Test public void backCancelsReviewBeforeClosingEitherKindOfOfficialPane() throws Exception {
        ActivityController<MainActivity> entry=Robolectric.buildActivity(MainActivity.class).create();
        MainActivity activity=entry.get();
        try {
            for (boolean returning : new boolean[]{false,true}) {
                for (boolean section : new boolean[]{false,true}) {
                    WebView pane=new WebView(activity);
                    field(activity,"portal").set(activity,pane);
                    OfflineUnlockGate.Ticket ticket=null;
                    if (returning) {
                        // Simulate only the already-authorized host state. No network,
                        // student account, cookies or OS verifier is used by this check.
                        OfflineUnlockGate gate=(OfflineUnlockGate)field(activity,"offlineGate").get(activity);
                        ticket=gate.begin(android.os.SystemClock.elapsedRealtime());
                        assertNotNull(ticket);
                        field(activity,"offlineAttempt").set(activity,ticket);
                    }
                    Object sections=field(activity,"portalSections").get(activity);
                    if (section) field(sections,"starting").set(sections,true);
                    else field(activity,"reviewView").set(activity,new WebView(activity));
                    activity.onBackPressed();
                    assertSame("Back must preserve the current pane while cancelling review",pane,field(activity,"portal").get(activity));
                    assertNull(field(activity,"reviewView").get(activity));
                    assertFalse(field(sections,"starting").getBoolean(sections));
                    assertSame(ticket,field(activity,"offlineAttempt").get(activity));
                    activity.onBackPressed();
                    assertNull("Back after cancelling review closes the pane",field(activity,"portal").get(activity));
                    assertNull(field(activity,"offlineAttempt").get(activity));
                }
            }
        } finally { entry.destroy(); }
    }

}
