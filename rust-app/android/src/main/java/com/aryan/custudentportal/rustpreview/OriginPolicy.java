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

    private static final Pattern INPUT_DIGITS = Pattern.compile("[0-9]{1,6}");
    private static final String[] FORECAST_FIELDS = {"attended", "total", "target"};
    private static final String[] SCENARIO_FIELDS = {"attended", "total", "miss", "attend", "target"};
    private static final Pattern SCREEN_PATH = Pattern.compile("/screen/[a-z0-9-]{1,48}");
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

    static String localAction(String raw) {
        URI uri = parseTrustedAuthority(raw);
        if (uri == null || !"cu-preview.invalid".equalsIgnoreCase(uri.getHost())
                || uri.getPort() != -1 || uri.getRawFragment() != null) {
            return null;
        }
        String path = uri.getRawPath();
        String query = uri.getRawQuery();
        if (query != null) {
            if ("/screen/forecast".equals(path) && exactNumericFields(query, FORECAST_FIELDS)) {
                return "forecast?" + query;
            }
            if ("/screen/scenario".equals(path) && exactNumericFields(query, SCENARIO_FIELDS)) {
                return "scenario?" + query;
            }
            return null;
        }
        if ("/portal/students".equals(path)) return "portal:students";
        if ("/portal/uims".equals(path)) return "portal:uims";
        if (!SCREEN_PATH.matcher(path).matches()) return null;
        return path.substring("/screen/".length());
    }

    private static boolean exactNumericFields(String query, String[] fields) {
        if (query.length() > 96) return false;
        String[] parts = query.split("&", -1);
        if (parts.length != fields.length) return false;
        int seen = 0;
        for (String part : parts) {
            int equals = part.indexOf('=');
            if (equals < 1 || !INPUT_DIGITS.matcher(part.substring(equals + 1)).matches()) return false;
            String key = part.substring(0, equals);
            int index = 0;
            while (index < fields.length && !fields[index].equals(key)) index++;
            if (index == fields.length || (seen & (1 << index)) != 0) return false;
            seen |= 1 << index;
        }
        return true;
    }
}
