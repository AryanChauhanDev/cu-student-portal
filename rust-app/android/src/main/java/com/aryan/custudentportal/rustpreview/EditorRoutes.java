package com.aryan.custudentportal.rustpreview;
/** Command-only parser; never accepts a query, student data, remote origin or encoded token. */
final class EditorRoutes {
    private final static String PREFIX="https://cu-preview.invalid/screen/";
    static int horizon(String action) {
        if(action==null || !action.matches("choose-horizon-(?:[7-9]|[1-8][0-9]|90)"))return -1;
        return Integer.parseInt(action.substring("choose-horizon-".length()));
    }
    static boolean isRecordCommand(String a) {
        return a!=null && a.length()<=96 && (horizon(a)>=7 || a.matches("new-(subject|slot|assessment|result|module-(messages|datesheet|leaves|notices|fees|hostel))") ||
             a.matches("(new|correct)-attendance-note-[1-9][0-9]{0,18}") || a.matches("edit-(subject|slot|assessment|result|module)-[1-9][0-9]{0,18}") || a.equals("edit-profile") || a.equals("edit-preferences"));
    }
    static boolean separate(String a) { return a!=null && (a.equals("manual-import") || a.equals("export-backup") || a.equals("import-backup") || a.equals("import-legacy-backup") || a.equals("select-photo") || a.equals("reveal-uid") || a.equals("hide-uid") || a.equals("manage-privacy") || a.equals("logout-review")); }
    static String command(String raw) {
        if (raw==null||raw.length()>PREFIX.length()+96||!raw.startsWith(PREFIX)) return null;
        String a=raw.substring(PREFIX.length());
        return isRecordCommand(a)||separate(a)?a:null;
    }
    private EditorRoutes(){}
}
