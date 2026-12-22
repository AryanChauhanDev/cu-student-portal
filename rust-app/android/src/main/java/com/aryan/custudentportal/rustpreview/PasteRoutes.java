package com.aryan.custudentportal.rustpreview;

/** Only the exact app-owned visible launcher. Review and Save are dialog buttons, not links. */
final class PasteRoutes {
    static final int MAX_INPUT_UNITS=65536;
    static final String OPEN = "https://cu-preview.invalid/action/manual-import";
    private PasteRoutes() {}
    /** This legacy placeholder intentionally does not authorize a clipboard route. */
    static boolean opens(String raw) { return false; }

    static boolean fitsWholeEdit(int initial, int removed, int added) {
        if(initial<0 || removed<0 || removed>initial || added<0) return false;
        int retained=initial-removed;
        return added<=MAX_INPUT_UNITS-retained;
    }
}
