package com.aryan.custudentportal.rustpreview;

import android.app.AlertDialog;
import android.app.KeyguardManager;
import android.hardware.biometrics.BiometricManager;
import android.os.Looper;
import android.os.SystemClock;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.WebView;
import android.widget.EditText;
import android.widget.ListAdapter;
import android.widget.TextView;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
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
import org.robolectric.shadows.ShadowDialog;
import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;
import static com.aryan.custudentportal.rustpreview.ActivityLifecycleTest.*;

/** Actual privacy menu, protected PIN dialog and persistence through Rust JNI;
 * Android capability and OS results are controlled fixtures, not real authentication. */
@RunWith(RobolectricTestRunner.class) @Config(sdk=34) @LooperMode(LooperMode.Mode.PAUSED)
public class PrivacyBiometricMenuTest {
    private static final String ON="Allow strong biometric alternative";
    private static final String OFF="Turn off biometric alternative";
    private static final String PIN="1637"; // Disposable synthetic account only.
    private static byte[] pin() { return PIN.getBytes(StandardCharsets.US_ASCII); }
    private static void idle() { shadowOf(Looper.getMainLooper()).idle(); }

    static class Fixture implements AutoCloseable {
        final ActivityController<MainActivity> controller;
        final MainActivity activity;
        final Path root;
        final List<Long> handles=new ArrayList<>();
        Fixture() throws Exception {
            ShadowBuild.setType("user");ShadowBuild.setTags("release-keys");
            KeyguardManager keyguard=RuntimeEnvironment.getApplication().getSystemService(KeyguardManager.class);
            shadowOf(keyguard).setKeyguardLocked(false);
            shadowOf(keyguard).setIsDeviceLocked(false);
            controller=Robolectric.buildActivity(MainActivity.class).create();
            activity=controller.get();
            root=activity.getNoBackupFilesDir().toPath();
            Files.setPosixFilePermissions(root,PosixFilePermissions.fromString("rwx------"));
            controller.start().resume().visible().windowFocusChanged(true);
            waitFor(activity,"Open CUIMS Students");
            seedSynthetic(root);
        }
        void eligible(boolean knownStrong) {
            BiometricManager service=activity.getSystemService(BiometricManager.class);
            assertNotNull(service);
            org.robolectric.shadows.ShadowBiometricManager shadow=org.robolectric.shadow.api.Shadow.extract(service);
            shadow.setAuthenticatorType(BiometricManager.Authenticators.BIOMETRIC_STRONG);
            shadow.setCanAuthenticate(knownStrong);
        }
        long issue() throws Exception {
            long h=(Long)nativeCall("nativeNewOfflineSession",new Class<?>[0]);
            assertTrue(h>0);handles.add(h);return h;
        }
        long challenge(long h) throws Exception {
            return (Long)nativeCall("nativeRequestOfflineUnlock",new Class<?>[]{long.class},h);
        }
        boolean checkProof(long h,long t,int proof) throws Exception {
            return (Boolean)nativeCall("nativeAcceptVerifiedUnlockWithProof",
                    new Class<?>[]{long.class,long.class,String.class,int.class},h,t,root.toString(),proof);
        }
        boolean syntheticStrongCanUnlock() throws Exception {
            long h=issue();
            try { return checkProof(h,challenge(h),2); }
            finally { nativeCall("nativeEndOfflineSession",new Class<?>[]{long.class},h);handles.remove(h); }
        }
        WebView ordinaryPinUnlock(boolean setup) throws Exception {
            long h=issue(), t=challenge(h);
            assertTrue(t>0);
            assertFalse("An ordinary OS result alone never substitutes for the app PIN",checkProof(h,t,1));
            Method pinDialogNative=NativePinPrompt.class.getDeclaredMethod("nativeFinishUnlock",
                    long.class,long.class,String.class,int.class,byte[].class,byte[].class);
            pinDialogNative.setAccessible(true);
            assertEquals(1,pinDialogNative.invoke(null,h,t,root.toString(),setup ? 2 : 3,pin(),setup ? pin() : new byte[0]));
            long now=SystemClock.elapsedRealtime();
            OfflineUnlockGate gate=(OfflineUnlockGate)ForecastExitTest.field("offlineGate").get(activity);
            OfflineUnlockGate.Ticket ticket=gate.begin(now);
            assertNotNull(ticket);assertTrue(gate.promptReady(ticket,t,now));
            assertTrue(gate.osVerified(ticket,OfflineUnlockGate.Proof.ORDINARY,now));assertNotNull(gate.claim(ticket,true,now));
            long remain=(Long)nativeCall("nativeOfflineLeaseRemainingMillis",new Class<?>[]{long.class},h);
            assertTrue(gate.publish(ticket,true,now,now,remain));
            ForecastExitTest.field("offlineAttempt").set(activity,ticket);
            ForecastExitTest.field("offlineHandle").setLong(activity,h);
            Method render=MainActivity.class.getDeclaredMethod("renderOffline",String.class,boolean.class);
            render.setAccessible(true);render.invoke(activity,"settings",false);
            waitFor(activity,"Lock and privacy settings");
            return first(activity.findViewById(android.R.id.content));
        }
        AlertDialog privacyMenu(WebView privateView) throws Exception {
            assertTrue(privateView.getWebViewClient().shouldOverrideUrlLoading(privateView,ForecastExitTest.req("manage-privacy",true)));
            AlertDialog menu=waitDialog("Local account privacy");
            assertTrue((menu.getWindow().getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)!=0);
            return menu;
        }
        void waitForLock() throws Exception {
            long until=System.nanoTime()+TimeUnit.SECONDS.toNanos(8);
            do {
                idle();
                if(ForecastExitTest.field("offlineHandle").getLong(activity)==0L)return;
                Thread.sleep(12);
            }while(System.nanoTime()<until);
            fail("Private settings lease was not locked after accepting the PIN preference");
        }
        @Override public void close() throws Exception {
            controller.windowFocusChanged(false).pause().stop().destroy();
            for(long h:handles) nativeCall("nativeEndOfflineSession",new Class<?>[]{long.class},h);
        }
    }

    private static List<String> labels(AlertDialog menu) {
        List<String> out=new ArrayList<>();
        ListAdapter adapter=menu.getListView().getAdapter();
        for(int i=0;i<adapter.getCount();i++)out.add(adapter.getItem(i).toString());
        return out;
    }
    private static void tap(AlertDialog menu,String label) {
        int index=labels(menu).indexOf(label);
        assertTrue("Missing command "+label,index>=0);
        assertTrue(menu.getListView().performItemClick(null,index,menu.getListView().getAdapter().getItemId(index)));
        idle();
    }
    private static AlertDialog waitDialog(String title)throws Exception {
        long until=System.nanoTime()+TimeUnit.SECONDS.toNanos(8);
        do {
            idle();
            if(ShadowDialog.getLatestDialog() instanceof AlertDialog) {
                AlertDialog d=(AlertDialog)ShadowDialog.getLatestDialog();
                if(d.isShowing() && title.contentEquals(shadowOf(d).getTitle()))return d;
            }
            Thread.sleep(12);
        }while(System.nanoTime()<until);
        fail("Missing actual dialog "+title);return null;
    }
    private static EditText pinField(View node) {
        if(node instanceof EditText)return (EditText)node;
        if(node instanceof ViewGroup) { ViewGroup g=(ViewGroup)node;
            for(int i=0;i<g.getChildCount();i++){EditText child=pinField(g.getChildAt(i));if(child!=null)return child;}
        }
        return null;
    }
    private static TextView pinLabel(View node,int editId) {
        if (node instanceof TextView && !(node instanceof EditText) && node.getLabelFor()==editId)
            return (TextView)node;
        if (node instanceof ViewGroup) {
            ViewGroup group=(ViewGroup)node;
            for (int i=0;i<group.getChildCount();i++) {
                TextView label=pinLabel(group.getChildAt(i),editId);
                if (label!=null) return label;
            }
        }
        return null;
    }

    private static void confirmWithSyntheticAppPin(AlertDialog pane) {
        EditText edit=pinField(pane.getWindow().getDecorView());
        assertNotNull("Preference must request the current local app PIN",edit);
        TextView label=pinLabel(pane.getWindow().getDecorView(),edit.getId());
        assertNotNull("Persistent label identifies the sensitive field",label);
        assertEquals("Current PIN",label.getText().toString());
        assertEquals("4–6 digits",edit.getHint().toString());
        assertEquals(android.text.InputType.TYPE_NUMBER_VARIATION_PASSWORD,
                edit.getInputType() & android.text.InputType.TYPE_MASK_VARIATION);
        assertFalse("Do not persist a PIN in view state",edit.isSaveEnabled());
        edit.setText(PIN);
        pane.getButton(AlertDialog.BUTTON_POSITIVE).performClick();
        idle();
    }

    @Test public void hidesEnableWithoutStrongCapabilityButKeepsDisableAndAccountCommands() throws Exception {
        try(Fixture f=new Fixture()) {
            f.eligible(false);
            WebView w=f.ordinaryPinUnlock(true);
            assertTrue(w.getWebViewClient().shouldOverrideUrlLoading(w,ForecastExitTest.req("manage-privacy",false)));
            assertNull("No profile menu without a gesture",ShadowDialog.getLatestDialog());
            AlertDialog menu=f.privacyMenu(w);
            assertEquals(Arrays.asList("Set app PIN","Change app PIN","Turn off app PIN",OFF,"Review sign-out","Review preview account reset"),labels(menu));
            assertFalse(f.syntheticStrongCanUnlock());
            menu.dismiss();idle();
            f.eligible(true);
            menu=f.privacyMenu(w);
            assertTrue(labels(menu).contains(ON));
            // Capability lost since the menu was displayed: a stale visible row cannot enable it.
            f.eligible(false);
            tap(menu,ON);
            assertFalse(f.syntheticStrongCanUnlock());
            assertFalse(ShadowDialog.getLatestDialog().isShowing());
        }
    }

    @Test public void typedStrongAlternativeChangesOnlyAfterActualCurrentPinConfirmation() throws Exception {
        try(Fixture f=new Fixture()) {
            f.eligible(true);
            WebView w=f.ordinaryPinUnlock(true);
            assertFalse(f.syntheticStrongCanUnlock());
            AlertDialog m=f.privacyMenu(w);
            assertEquals(Arrays.asList("Set app PIN","Change app PIN","Turn off app PIN",ON,OFF,"Review sign-out","Review preview account reset"),labels(m));
            tap(m,ON);
            AlertDialog request=waitDialog(ON);
            assertFalse("Opening preference is not stronger authentication",f.syntheticStrongCanUnlock());
            confirmWithSyntheticAppPin(request);
            f.waitForLock();
            assertTrue("A simulated exact strong proof succeeds after the PIN-authorized policy opt-in",f.syntheticStrongCanUnlock());
            f.eligible(false);
            w=f.ordinaryPinUnlock(false);
            m=f.privacyMenu(w);
            assertFalse(labels(m).contains(ON));
            tap(m,OFF);
            confirmWithSyntheticAppPin(waitDialog(OFF));
            f.waitForLock();
            assertFalse("Current PIN-authorized disarm works without an available sensor",f.syntheticStrongCanUnlock());
        }
    }
}
