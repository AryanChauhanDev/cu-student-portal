package com.aryan.custudentportal.rustpreview;
import java.io.*;
import java.util.Arrays;
class PrivateDocumentGuardTest{
  static void check(boolean b){if(!b)throw new AssertionError();}
  static boolean rejected(byte[] a,int size){try{PrivateDocumentGuard.readBounded(new ByteArrayInputStream(a),size);return false;}catch(IOException ok){return true;}}
  public static void main(String[] unused)throws Exception{
        if(AndroidRequestCodes.DEVICE_START<=0
                ||AndroidRequestCodes.DEVICE_LAST>=AndroidRequestCodes.PICKER_START
                ||AndroidRequestCodes.PICKER_LAST>=0xffff)
            throw new AssertionError("overlapping or invalid Android activity result ranges");

    int next=PrivateDocumentGuard.nextRequest();PrivateDocumentGuard a=PrivateDocumentGuard.start(1,next,100,9,11);
    check(!a.takeResult(next+1,102));check(a.takeResult(next,103));check(!a.takeResult(next,104));check(a.requestProof(105));check(!a.acceptProof(9,true,106));check(!a.acceptProof(12,false,106));check(a.acceptProof(12,true,106));check(a.beginWork(107));check(!a.beginWork(107));a.close();check(!a.alive(108)&&a.handle()==0);
    int id=PrivateDocumentGuard.nextRequest();check(id!=next);PrivateDocumentGuard p=PrivateDocumentGuard.start(4,id,100,50,8);
    check(p.takeResult(id,102)&&p.requestProof(103)&&p.acceptProof(51,true,104)&&p.beginWork(105)&&p.returnForPhotoReview(106)&&p.beginWork(107));
    check(!p.returnForPhotoReview(100+PrivateDocumentGuard.WINDOW_MS));check(!p.alive(99));p.close();
    check(rejected(new byte[0],8)&&rejected(new byte[9],8));byte[] fixture={1,2,3,4};check(Arrays.equals(fixture,PrivateDocumentGuard.readBounded(new ByteArrayInputStream(fixture),4)));
    check(PrivateDocumentGuard.sameBytes(new ByteArrayInputStream(fixture),fixture));check(!PrivateDocumentGuard.sameBytes(new ByteArrayInputStream(new byte[]{1,2,3}),fixture));
    check(!PrivateDocumentGuard.sameBytes(new ByteArrayInputStream(new byte[]{1,2,3,4,5}),fixture));check(!PrivateDocumentGuard.sameBytes(new ByteArrayInputStream(new byte[]{1,2,9,4}),fixture));
    check(PrivateDocumentGuard.start(5,next,0,1,1)==null&&PrivateDocumentGuard.start(1,next,0,0,1)==null);
    System.out.println("Picker guard: nonce, expired/foreign/same-handle admissions, review/confirm, document size and exact provider read-back all passed.");
  }
}
