package com.aryan.custudentportal.rustpreview;

/** Mirrors the pinned four primary tabs; nested and restored routes are not new tab taps. */
final class PrimaryTabs {
    private PrimaryTabs() {}
    private static boolean primary(String route) {
        return "home".equals(route)||"marks".equals(route)||"timetable".equals(route)||"results".equals(route);
    }
    static boolean changed(String before,String requested) {
        if (!primary(requested) || before==null || before.equals(requested)) return false;
        if ("timetable".equals(requested) && before.matches("timetable-[1-7]")) return false;
        return primary(before)||before.matches("timetable-[1-7]");
    }
}
