package com.aryan.custudentportal.rustpreview;

import java.io.ByteArrayInputStream;
import java.io.IOException;

class PrivateDocumentGuardTest {
    static void check(boolean ok) { if(!ok)throw new AssertionError(); }

    public static void main(String[] unused)throws Exception {
        check(AndroidRequestCodes.DEVICE_START>0
                && AndroidRequestCodes.DEVICE_LAST<AndroidRequestCodes.PICKER_START
                && AndroidRequestCodes.PICKER_LAST<0xffff);

        int next=PrivateDocumentGuard.nextRequest();
        PrivateDocumentGuard a=PrivateDocumentGuard.start(PrivateDocumentGuard.EXPORT,next,100,9,11);
        check(!a.takeResult(next+1,102));
        check(a.takeResult(next,103));
        check(!a.takeResult(next,104));
        check(a.requestProof(105));
        check(!a.acceptProof(9,true,106));
        check(!a.acceptProof(12,false,106));
        check(a.acceptProof(12,true,106));
        check(a.beginWork(107));
        check(!a.beginWork(107));
        a.close();
        check(!a.alive(108)&&a.handle()==0);

        int id=PrivateDocumentGuard.nextRequest();
        check(id!=next);
        PrivateDocumentGuard expired=PrivateDocumentGuard.start(PrivateDocumentGuard.EXPORT,id,100,50,8);
        check(!expired.alive(99));
        check(!expired.takeResult(id,100+PrivateDocumentGuard.WINDOW_MS));
        for(int retired : new int[]{0,2,3,4,5}) {
            // Old import, legacy restore, photo, and invalid operations cannot get a picker ticket.
            check(PrivateDocumentGuard.start(retired,id,0,1,1)==null);
        }
        check(PrivateDocumentGuard.start(PrivateDocumentGuard.EXPORT,next,0,0,1)==null);
        check(PrivateDocumentGuard.start(PrivateDocumentGuard.EXPORT,next,0,1,0)==null);

        byte[] fixture={1,2,3,4};
        check(PrivateDocumentGuard.sameBytes(new ByteArrayInputStream(fixture),fixture));
        check(!PrivateDocumentGuard.sameBytes(new ByteArrayInputStream(new byte[]{1,2,3}),fixture));
        check(!PrivateDocumentGuard.sameBytes(new ByteArrayInputStream(new byte[]{1,2,3,4,5}),fixture));
        check(!PrivateDocumentGuard.sameBytes(new ByteArrayInputStream(new byte[]{1,2,9,4}),fixture));
        try {
            PrivateDocumentGuard.sameBytes(new ByteArrayInputStream(new byte[0]),new byte[0]);
            throw new AssertionError("An empty document is not a confirmed export");
        } catch(IOException expected) { /* no receipt */ }
        System.out.println("Export-only picker guard: retired import/photo denied; exact nonce, fresh account, expiry, and byte read-back passed.");
    }
}
