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
        yes("portal:students".equals(OriginPolicy.localAction(OriginPolicy.APP_BASE + "portal/students")), "student entry");
        yes("portal:uims".equals(OriginPolicy.localAction(OriginPolicy.APP_BASE + "portal/uims")), "uims entry");
        yes("marks".equals(OriginPolicy.localAction(OriginPolicy.APP_BASE + "screen/marks")), "canonical route");
        yes("forecast?attended=27&total=34&target=75".equals(OriginPolicy.localAction(
            OriginPolicy.APP_BASE + "screen/forecast?attended=27&total=34&target=75")), "numeric action bridge");
        yes("scenario?attended=27&total=34&miss=2&attend=3&target=75".equals(OriginPolicy.localAction(
            OriginPolicy.APP_BASE + "screen/scenario?attended=27&total=34&miss=2&attend=3&target=75")), "what-if form");
        yes("scenario?target=75&miss=2&attended=27&total=34&attend=3".equals(OriginPolicy.localAction(
            OriginPolicy.APP_BASE + "screen/scenario?target=75&miss=2&attended=27&total=34&attend=3")), "what-if field order");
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
