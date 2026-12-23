package com.aryan.custudentportal.rustpreview;

public final class ProfileIdentityWaitTest {
    public static void main(String[] args) {
        int checks = 0;
        ProfileIdentityWait wait = new ProfileIdentityWait(100L);
        long[] now = {100, 101, 2499, 2500, 5000, 10100, 15099};
        for (long value : now) { check(wait.active(value)); checks++; }
        long[] expired = {-1, 0, 99, 15100, 20000, Long.MAX_VALUE};
        for (long value : expired) { check(!wait.active(value)); checks++; }
        check(!new ProfileIdentityWait(-1).active(0)); checks++;
        check(new ProfileIdentityWait(Long.MAX_VALUE - 100).active(Long.MAX_VALUE)); checks++;
        check(!new ProfileIdentityWait(Long.MAX_VALUE - 100).active(Long.MIN_VALUE)); checks++;
        System.out.println("Profile identity readiness: " + checks + " checks passed");
    }
    private static void check(boolean value) { if (!value) throw new AssertionError(); }
}
