package com.aryan.custudentportal.rustpreview;

import java.net.URI;
import java.net.URISyntaxException;
import java.util.Locale;
import java.util.regex.Pattern;

/** Pure-Java policy, shared by Android callbacks and offline host tests. */
final class OriginPolicy {
    static final String APP_BASE = "https://cu-preview.invalid/";
    static final String STUDENTS_ENTRY = "https://students.cuchd.in/";
    static final String UIMS_ENTRY = "https://uims.cuchd.in/";

    private static final Pattern SUBJECT_ROUTE = Pattern.compile("subject-[1-9][0-9]{0,18}");
    private static final Pattern PREDICTION_ROUTE = Pattern.compile("prediction-[1-9][0-9]?");

    private OriginPolicy() {}

    private static URI parseTrustedAuthority(String raw) {
        if (raw == null) return null;
        try {
            URI uri = new URI(raw);
            if (!"https".equalsIgnoreCase(uri.getScheme()) || uri.getHost() == null
                    || uri.getRawUserInfo() != null) return null;
            String host = uri.getHost();
            // A silent parser reinterpretation of an encoded/malformed authority is not allowed.
            String authority = uri.getRawAuthority();
            if (!host.equalsIgnoreCase(authority) && !(host + ":443").equalsIgnoreCase(authority)) return null;
            return uri;
        } catch (URISyntaxException invalid) {
            return null;
        }
    }

    static String portalOrigin(String raw) {
        URI uri = parseTrustedAuthority(raw);
        if (uri == null) return null;
        String host = uri.getHost().toLowerCase(Locale.ROOT);
        if ("students.cuchd.in".equals(host) || "uims.cuchd.in".equals(host)) return "https://" + host;
        return null;
    }

    static boolean portalPage(String raw) {
        return portalOrigin(raw) != null;
    }

    static boolean offlineUnlockAction(String raw) {
        URI uri = parseTrustedAuthority(raw);
        return localAuthority(uri) && "/offline/unlock".equals(uri.getRawPath())
                && uri.getRawQuery() == null && uri.getRawFragment() == null;
    }

    static String privateAccountRoute(String raw) {
        URI uri = parseTrustedAuthority(raw);
        if (!localAuthority(uri) || uri.getRawQuery() != null || uri.getRawFragment() != null) return null;
        String path = uri.getRawPath();
        if (!path.startsWith("/screen/")) return null;
        String route = path.substring("/screen/".length());
        return isPrivateAccountRoute(route) ? route : null;
    }

    static boolean isPrivateAccountRoute(String route) {
        if (route == null) return false;
        switch (route) {
            case "home": case "timetable": case "timetable-1": case "timetable-2":
            case "timetable-3": case "timetable-4": case "timetable-5":
            case "timetable-6": case "timetable-7": case "marks": case "results":
            case "subjects": case "messages": case "datesheet": case "leaves":
            case "notices": case "fees": case "hostel": case "idcard":
            case "prediction": case "settings": case "more": case "sync": case "autosync":
                return true;
            default:
                if (SUBJECT_ROUTE.matcher(route).matches()) {
                    try { return Long.parseLong(route.substring("subject-".length())) > 0; }
                    catch (NumberFormatException overflow) { return false; }
                }
                if (PREDICTION_ROUTE.matcher(route).matches()) {
                    int horizon = Integer.parseInt(route.substring("prediction-".length()));
                    return horizon >= 7 && horizon <= 90;
                }
                return false;
        }
    }

    private static boolean localAuthority(URI uri) {
        return uri != null && "cu-preview.invalid".equalsIgnoreCase(uri.getHost()) && uri.getPort() == -1;
    }

    /** Initial login must be the single typed entry. Official same-session navigation
     * still uses portalPage(), which recognizes both approved university origins. */
    static boolean initialPortalEntry(String raw) {
        return STUDENTS_ENTRY.equals(raw);
    }

    /** Public/internal Rust documents that may be presented at all, including Back. */
    static boolean publicScreen(String route) {
        return "startup".equals(route) || "returning".equals(route)
                || "startup-unavailable".equals(route) || "login".equals(route)
                || "portal-blocked".equals(route) || "portal-unavailable".equals(route);
    }

    static String localAction(String raw) {
        URI uri = parseTrustedAuthority(raw);
        if (!localAuthority(uri) || uri.getRawQuery() != null || uri.getRawFragment() != null) return null;
        String path = uri.getRawPath();
        if ("/portal/students".equals(path)) return "portal:students";
        if ("/screen/retry-startup".equals(path)) return "retry-startup";
        if ("/screen/login".equals(path)) return "login";
        return null;
    }

    /** A URL on its own is not authority to activate controls from another screen. */
    static boolean publicActionAt(String current, String action) {
        if ("portal:students".equals(action)) return "login".equals(current);
        if ("retry-startup".equals(action)) return "startup-unavailable".equals(current);
        return "login".equals(action) && ("portal-blocked".equals(current) || "portal-unavailable".equals(current));
    }
}
