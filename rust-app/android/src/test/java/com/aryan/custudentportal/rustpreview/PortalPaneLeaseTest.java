package com.aryan.custudentportal.rustpreview;

public final class PortalPaneLeaseTest {
    private static int checks;
    private static void check(boolean condition) {
        checks++;
        if (!condition) throw new AssertionError("Portal lease check "+checks);
    }
    public static void main(String[] ignored) {
        check(PortalPaneLease.acquire(0,100,0,false)==null);
        check(PortalPaneLease.acquire(41,100,100,true)==null);
        check(PortalPaneLease.acquire(41,100,0,false)==null);
        check(PortalPaneLease.acquire(41,100,60_001,false)==null);
        check(PortalPaneLease.acquire(0,Long.MAX_VALUE,0,true)==null);
        PortalPaneLease first=PortalPaneLease.acquire(0,100,0,true);
        check(first!=null && first.isFirst() && first.remaining(100)==600_000);
        check(PortalPaneLease.acquire(44,100,100,false)==null);
        check(first.claimSave(101)==0);
        check(first.claimSave(102)==-1);
        first.revoke();
        check(first.remaining(106)==0 && first.claimSave(106)==-1);
        PortalPaneLease bound=PortalPaneLease.acquire(44,1000,200,false);
        check(bound!=null && !bound.isFirst() && bound.remaining(1000)==200);
        check(bound.claimSave(1001)==44);
        first.revoke();
        check(bound.claimSave(1199)==44);
        check(bound.remaining(1200)==0 && bound.claimSave(1200)==-1);
        bound.revoke();
        PortalPaneLease next=PortalPaneLease.acquire(47,2000,1,false);
        check(next!=null && next.claimSave(2000)==47 && next.claimSave(2001)==-1);
        check(PortalPaneLease.reserveMaintenance()==null);
        next.revoke();
        PortalPaneLease.Maintenance work=PortalPaneLease.reserveMaintenance();
        check(work!=null && PortalPaneLease.reserveMaintenance()==null);
        check(PortalPaneLease.acquire(0,3000,0,true)==null);
        check(PortalPaneLease.acquire(47,3000,100,false)==null);
        work.release();
        PortalPaneLease.Maintenance later=PortalPaneLease.reserveMaintenance();
        work.release();
        check(later!=null && PortalPaneLease.acquire(0,3000,0,true)==null);
        later.release();
        PortalPaneLease reopened=PortalPaneLease.acquire(0,3000,0,true);
        check(reopened!=null && reopened.claimSave(3001)==0);
        reopened.revoke();
        System.out.println("PortalPaneLeaseTest: "+checks+" checks passed");
    }
}
