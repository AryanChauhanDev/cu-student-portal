package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Handler;
import android.os.Looper;
import android.view.WindowManager;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import org.robolectric.shadows.ShadowDialog;
import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;

/** Actual Android sheet, synthetic prepare/cancel adapter: no data is erased. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk=34)
@LooperMode(LooperMode.Mode.PAUSED)
public class AcademicClearControllerTest {
    static final long LEASE=72L,TICKET=184L;
    static final class FakeHost implements AcademicClearController.Host {
        final Activity activity;
        boolean visible=true,malformed;
        int prepares,confirms,cancels;
        String status="";
        FakeHost(Activity a) { activity=a; }
        @Override public Activity activity(){ return activity; }
        @Override public boolean visible(long handle){ return visible&&handle==LEASE; }
        @Override public boolean workerAllowed(long handle){ return visible(handle); }
        @Override public String privateRoot(){return activity.getNoBackupFilesDir().getAbsolutePath();}
        @Override public void reevaluateOwnedWindow(){}
        @Override public void refreshSettings(){ fail("No confirmed clear in this fixture"); }
        @Override public void status(String text){ status=text; }
        @Override public long[] prepare(long handle,String root){
            assertEquals(LEASE,handle);
            assertEquals(privateRoot(),root);
            prepares++;
            return malformed ? new long[]{TICKET,5} : new long[]{TICKET,5,4,3,2,1,0,2};
        }
        @Override public long[] confirm(long h,String root,long ticket){
            confirms++;
            fail("No academic deletion should have been authorized");
            return null;
        }
        @Override public void cancel(long h,long ticket){
            assertEquals(LEASE,h);
            assertEquals(TICKET,ticket);
            cancels++;
        }
    }

    @Test public void showingReviewAndTappingAfterLeaseRevocationNeverWrites() {
        Activity a=Robolectric.buildActivity(Activity.class).setup().get();
        FakeHost adapter=new FakeHost(a);
        AcademicClearController controller=new AcademicClearController(adapter,new Handler(Looper.getMainLooper()),Runnable::run);
        assertTrue(controller.open(LEASE));
        shadowOf(Looper.getMainLooper()).idle();
        AlertDialog dialog=(AlertDialog)ShadowDialog.getLatestDialog();
        assertNotNull(dialog);
        assertTrue((dialog.getWindow().getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)!=0);
        assertEquals(1,adapter.prepares);
        assertEquals(0,adapter.confirms);
        adapter.visible=false;
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).performClick();
        shadowOf(Looper.getMainLooper()).idle();
        assertEquals(0,adapter.confirms);
        dialog.cancel();
        shadowOf(Looper.getMainLooper()).idle();
        assertEquals(1,adapter.cancels);
        controller.invalidate();
        assertEquals(1,adapter.cancels);
    }

    @Test public void malformedScopedPreviewIsCancelledWithoutShowingAConfirmation() {
        Activity a=Robolectric.buildActivity(Activity.class).setup().get();
        FakeHost adapter=new FakeHost(a);
        adapter.malformed=true;
        AcademicClearController controller=new AcademicClearController(adapter,new Handler(Looper.getMainLooper()),Runnable::run);
        assertFalse(controller.open(0));
        assertTrue(controller.open(LEASE));
        shadowOf(Looper.getMainLooper()).idle();
        assertEquals(1,adapter.prepares);
        assertEquals(1,adapter.cancels);
        assertEquals(0,adapter.confirms);
        assertTrue(adapter.status.contains("could be prepared"));
        assertFalse(controller.ownsFocusedDialog());
    }
}
