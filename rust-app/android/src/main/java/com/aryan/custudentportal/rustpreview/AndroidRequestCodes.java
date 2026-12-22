package com.aryan.custudentportal.rustpreview;

/** Non-reused process-local result codes, partitioned across native operations. */
final class AndroidRequestCodes {
    static final int DEVICE_START=0x0200,DEVICE_LAST=0x3ffe;
    // Kept aligned with the verified range accepted by the native picker ticket.
    static final int PICKER_START=0x4000,PICKER_LAST=0x7ffe;
    private AndroidRequestCodes() {}
}
