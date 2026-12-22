package com.aryan.custudentportal.rustpreview;

import android.app.AlertDialog;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.WebView;
import android.widget.Switch;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import org.robolectric.shadows.ShadowAlertDialog;
import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;

/** Real Activity's owned Settings sheet. No real sound device, account, portal or authentication. */
@RunWith(RobolectricTestRunner.class) @Config(sdk=34) @LooperMode(LooperMode.Mode.PAUSED)
public class UiSoundSettingsTest {
    private static Switch toggle(View view) {
        if (view instanceof Switch) return (Switch) view;
        if (view instanceof ViewGroup) {
            ViewGroup g=(ViewGroup)view;
            for(int i=0;i<g.getChildCount();i++) {
                Switch found=toggle(g.getChildAt(i));
                if(found!=null)return found;
            }
        }
        return null;
    }

    private static AlertDialog open(WebView view) {
        assertTrue(view.getWebViewClient().shouldOverrideUrlLoading(view,ForecastExitTest.req("interface-sounds",true)));
        AlertDialog dialog=ShadowAlertDialog.getLatestAlertDialog();
        assertNotNull(dialog);
        assertTrue(dialog.isShowing());
        assertTrue((dialog.getWindow().getAttributes().flags & WindowManager.LayoutParams.FLAG_SECURE)!=0);
        assertNotNull(toggle(dialog.getWindow().getDecorView()));
        return dialog;
    }

    @Test public void interfaceSoundsAreOptInAndOnlyCommitFromAnOwnedSettingsGesture() throws Exception {
        try (PrivacyBiometricMenuTest.Fixture f = new PrivacyBiometricMenuTest.Fixture()) {
            MainActivity a=f.activity;
            UiFeedback feedback=(UiFeedback)ForecastExitTest.field("feedback").get(a);
            assertFalse(feedback.enabled());
            WebView publicView=ActivityLifecycleTest.first(a.findViewById(android.R.id.content));
            assertEquals("Startup canvas uses the app's dark theme before local HTML paints",
                    android.graphics.Color.BLACK, shadowOf(publicView).getBackgroundColor());
            publicView.getWebViewClient().shouldOverrideUrlLoading(publicView,ForecastExitTest.req("interface-sounds",true));
            assertNull(ForecastExitTest.field("privacyDialog").get(a));
            WebView privateView=f.ordinaryPinUnlock(true);
            assertEquals("Private canvas uses the scoped document's dark theme",
                    android.graphics.Color.BLACK, shadowOf(privateView).getBackgroundColor());
            privateView.getWebViewClient().shouldOverrideUrlLoading(privateView,ForecastExitTest.req("interface-sounds",false));
            assertNull(ForecastExitTest.field("privacyDialog").get(a));
            AlertDialog chosen=open(privateView);
            assertFalse(toggle(chosen.getWindow().getDecorView()).isChecked());
            toggle(chosen.getWindow().getDecorView()).setChecked(true);
            assertFalse("Do not save on a toggle alone",feedback.enabled());
            chosen.getButton(AlertDialog.BUTTON_NEGATIVE).performClick();
            shadowOf(Looper.getMainLooper()).idle();
            assertFalse("Cancel must not opt in",feedback.enabled());
            chosen=open(privateView);
            toggle(chosen.getWindow().getDecorView()).setChecked(true);
            chosen.getButton(AlertDialog.BUTTON_POSITIVE).performClick();
            shadowOf(Looper.getMainLooper()).idle();
            assertTrue("Apply persists only this presentation preference",feedback.enabled());
            assertTrue(new UiFeedback(a).enabled());
            chosen=open(privateView);
            assertTrue(toggle(chosen.getWindow().getDecorView()).isChecked());
            toggle(chosen.getWindow().getDecorView()).setChecked(false);
            chosen.getButton(AlertDialog.BUTTON_POSITIVE).performClick();
            shadowOf(Looper.getMainLooper()).idle();
            assertFalse("User can mute again",feedback.enabled());
        }
    }
}
