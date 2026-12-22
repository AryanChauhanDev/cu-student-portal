package com.aryan.custudentportal.rustpreview;

public final class OriginPolicyTest {
    private static int assertions;

    private static void yes(boolean condition, String what) {
        assertions++;
        if (!condition) throw new AssertionError(what);
    }

    public static void main(String[] args) {
        yes(OriginPolicy.portalPage(OriginPolicy.STUDENTS_ENTRY), "students home");
        yes(OriginPolicy.portalPage(OriginPolicy.UIMS_ENTRY), "uims home");
        yes(OriginPolicy.portalPage("HTTPS://UIMS.CUCHD.IN:443/portal?q=public"), "case and explicit HTTPS port");
        for (String uri : new String[] {
            null, "", "/portal", "data:text/html,wrong", "file:///note", "http://uims.cuchd.in/",
            "https://example.com/", "https://uims.cuchd.in:444/", "https://uims.cuchd.in./",
            "https://cu-preview.invalid/", "https://uims.cuchd.in@example.com/",
            "https://example.com@uims.cuchd.in/", "https://uims.cuchd.in.example.com/",
            "https://uims.cuchd.in:0443/", "https://%75ims.cuchd.in/"
        }) yes(!OriginPolicy.portalPage(uri), "non-official URI must not open: " + uri);
        String base=OriginPolicy.APP_BASE;
        yes(OriginPolicy.initialPortalEntry(OriginPolicy.STUDENTS_ENTRY), "one initial login origin");
        yes(!OriginPolicy.initialPortalEntry(OriginPolicy.UIMS_ENTRY), "UIMS is allowed only within the official session");
        yes(!OriginPolicy.initialPortalEntry(OriginPolicy.STUDENTS_ENTRY+"login"), "arbitrary initial path refused");
        yes("portal:students".equals(OriginPolicy.localAction(base+"portal/students")), "student entry");
        yes(OriginPolicy.publicActionAt("login","portal:students"), "login can open Students");
        yes(!OriginPolicy.publicActionAt("returning","portal:students"), "locked page cannot skip its own unlock");
        yes(!OriginPolicy.publicActionAt("startup","portal:students"), "startup gate cannot be bypassed");
        yes(!OriginPolicy.publicActionAt("portal-blocked","portal:students"), "blocked portal must return to login");
        yes(OriginPolicy.publicActionAt("portal-blocked","login"), "blocked portal can return to login");
        yes(!OriginPolicy.publicActionAt("returning","login"), "direct login route does not replace the unlock gate");
        yes(OriginPolicy.publicActionAt("startup-unavailable","retry-startup"), "explicit device check retry");
        yes(!OriginPolicy.publicActionAt("login","retry-startup"), "retry limited to its owning route");
        yes(OriginPolicy.offlineUnlockAction(base+"offline/unlock"), "exact local offline unlock action");
        yes("marks".equals(OriginPolicy.privateAccountRoute(base+"screen/marks")), "canonical private screen");
        yes("prediction-35".equals(OriginPolicy.privateAccountRoute(base+"screen/prediction-35")), "derived private view, not an academic-entry form");
        yes(EditorRoutes.isDisplayPreferences(EditorRoutes.command(base+"screen/edit-preferences")), "typed display-only sheet");
        yes("export-backup".equals(EditorRoutes.command(base+"screen/export-backup")), "encrypted export only");
        yes("manage-privacy".equals(EditorRoutes.command(base+"screen/manage-privacy")), "explicit privacy sheet");
        yes(!PasteRoutes.opens(base+"action/manual-import"), "no clipboard route, including the former exact URL");
        for(String route:new String[]{
            "forecast","forecast?attended=27&total=34&target=75",
            "scenario","scenario?attended=27&total=34&miss=2&attend=3&target=75",
            "scenario?target=75&miss=2&attended=27&total=34&attend=3",
            "new-subject","edit-subject-7","new-slot","edit-slot-7","new-result",
            "new-attendance-note-7","correct-attendance-note-7","new-module-fees","edit-module-7",
            "edit-profile","select-photo","choose-horizon-35","manual-import",
            "import-backup","import-legacy-backup","edit-preferences?name=Manual","edit-preferences#injected"
        }) {
            yes(!OriginPolicy.publicScreen(route), "retired or parameterized internal route: "+route);
            yes(OriginPolicy.privateAccountRoute(base+"screen/"+route)==null, "no offline text-input route: "+route);
            yes(OriginPolicy.localAction(base+"screen/"+route)==null, "no public text-input route: "+route);
            yes(EditorRoutes.command(base+"screen/"+route)==null, "no manual native command: "+route);
        }
        yes(OriginPolicy.localAction(base+"portal/uims")==null, "no second signed-out login selector");
        yes(OriginPolicy.localAction(base+"screen/marks")==null, "private route has no public dispatch");
        for (String uri : new String[] {
            OriginPolicy.APP_BASE + "screen/scenario?attended=27&total=34&miss=2&target=75",
            OriginPolicy.APP_BASE + "screen/scenario?attended=27&total=34&miss=2&miss=3&target=75",
            OriginPolicy.APP_BASE + "screen/scenario?attended=27&total=34&miss=2&attend=3&target=75&extra=1",
            OriginPolicy.APP_BASE + "screen/scenario?attended=27&total=34&miss=-1&attend=3&target=75",
            OriginPolicy.APP_BASE + "screen/scenario?attended=27&total=34&miss=2&attend=3&target=%37%35",
            OriginPolicy.APP_BASE + "screen/scenario?attended=27&total=34&miss=1234567&attend=3&target=75",
            OriginPolicy.APP_BASE + "screen/scenario?attended=27&total=34&miss=2&attend=3&uid=75",
            OriginPolicy.APP_BASE + "screen/scenario?attended=27&total=34&miss=2&attend=3&target=75&",
            OriginPolicy.APP_BASE + "screen/forecast?attended=27&total=34&miss=2&attend=3&target=75",
            OriginPolicy.APP_BASE + "screen/marks?attended=27&total=34&target=75",
            OriginPolicy.APP_BASE + "screen/forecast?attended=%62",
            OriginPolicy.APP_BASE + "screen/forecast?attended=" + "1".repeat(65),
            OriginPolicy.APP_BASE + "screen/", OriginPolicy.APP_BASE + "screen/%6darks",
            OriginPolicy.APP_BASE + "screen/marks/more", OriginPolicy.APP_BASE + "screen/marks?extra",
            OriginPolicy.APP_BASE + "screen/marks#extra", OriginPolicy.STUDENTS_ENTRY + "screen/marks",
            "https://cu-preview.invalid:443/screen/marks", "https://cu-preview.invalid.example.com/screen/marks"
        }) yes(OriginPolicy.localAction(uri) == null, "non-bridge URI must not invoke native code: " + uri);
        System.out.println("OriginPolicyTest: " + assertions + " checks passed");
    }
}
