package com.aryan.custudentportal.rustpreview;
public final class PrimaryTabsTest {
    public static void main(String[] args) {
        if(!PrimaryTabs.changed("home","marks") || !PrimaryTabs.changed("timetable-7","results")
                || PrimaryTabs.changed("home","home") || PrimaryTabs.changed("timetable-3","timetable")
                || PrimaryTabs.changed("home","timetable-5") || PrimaryTabs.changed("settings","marks")
                || PrimaryTabs.changed(null,"home") || PrimaryTabs.changed("home","https://portal.example/marks"))
            throw new AssertionError("a non-primary or identical route must not announce a tab change");
        System.out.println("PrimaryTabsTest: 8 exact tab routing checks passed");
    }
}
