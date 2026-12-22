package com.aryan.custudentportal.rustpreview;

/** Exact app-owned commands only. Academic/manual edit paths have no authorizing route. */
final class EditorRoutes {
    static final String DISPLAY_PREFERENCES = "edit-preferences";
    private static final String PREFIX = "https://cu-preview.invalid/screen/";

    static boolean isDisplayPreferences(String action) {
        return DISPLAY_PREFERENCES.equals(action);
    }

    static String command(String raw) {
        if (raw==null || !raw.startsWith(PREFIX)) return null;
        String action=raw.substring(PREFIX.length());
        switch (action) {
            case DISPLAY_PREFERENCES:
            case "export-backup":
            case "reveal-uid":
            case "hide-uid":
            case "manage-privacy":
                return action;
            default:
                return null;
        }
    }

    private EditorRoutes() {}
}
