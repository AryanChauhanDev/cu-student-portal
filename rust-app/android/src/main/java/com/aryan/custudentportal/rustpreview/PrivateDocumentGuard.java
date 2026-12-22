package com.aryan.custudentportal.rustpreview;
import java.io.*;
import java.util.concurrent.atomic.AtomicInteger;

/** Data-free, non-persisted picker state; no student identifiers or document URIs. */
final class PrivateDocumentGuard {
    static final int EXPORT=1,IMPORT=2,LEGACY_IMPORT=3,PHOTO=4;
    static final int PICKING=1,RETURNED=2,VERIFYING=3,REVIEWING=4,WORKING=5,CLOSED=6;
    static final int MAX_DOCUMENT=24*1024*1024, MAX_ORIGINAL=12*1024*1024;
    private static final AtomicInteger NEXT=new AtomicInteger(AndroidRequestCodes.PICKER_START);
    static final long WINDOW_MS=240_000L;
    final int operation,request; final long started,startingHandle,ticket;
    private volatile int state=PICKING; private volatile long authorizedHandle;
    private PrivateDocumentGuard(int op,int id,long now,long before,long ticket){this.operation=op;this.request=id;this.started=now;this.startingHandle=before;this.ticket=ticket;}
    static int nextRequest(){for(;;){int n=NEXT.get();if(n>AndroidRequestCodes.PICKER_LAST)return -1;if(NEXT.compareAndSet(n,n+1))return n;}}
    static PrivateDocumentGuard start(int op,int id,long now,long before,long ticket){if(op<EXPORT||op>PHOTO||id<AndroidRequestCodes.PICKER_START||id>AndroidRequestCodes.PICKER_LAST||now<0||before<=0||ticket<=0)return null;return new PrivateDocumentGuard(op,id,now,before,ticket);}
    boolean alive(long now){return state!=CLOSED&&now>=started&&now-started<WINDOW_MS;}
    synchronized boolean takeResult(int id,long now){if(!alive(now)||id!=request||state!=PICKING)return false;state=RETURNED;return true;}
    synchronized boolean requestProof(long now){if(!alive(now)||state!=RETURNED)return false;state=VERIFYING;return true;}
    synchronized boolean acceptProof(long freshHandle,boolean sameAccount,long now){if(!alive(now)||state!=VERIFYING||!sameAccount||freshHandle<=0||freshHandle==startingHandle)return false;authorizedHandle=freshHandle;state=REVIEWING;return true;}
    synchronized boolean beginWork(long now){if(!alive(now)||state!=REVIEWING)return false;state=WORKING;return true;}
    synchronized boolean returnForPhotoReview(long now){if(!alive(now)||operation!=PHOTO||state!=WORKING)return false;state=REVIEWING;return true;}
    synchronized void close(){state=CLOSED;authorizedHandle=0;}
    long handle(){return authorizedHandle;}int state(){return state;}
    static byte[] readBounded(InputStream in,int cap) throws IOException{
        if(cap<1||cap>MAX_DOCUMENT)throw new IOException("invalid limit");
        byte[] block=new byte[16_384];
        try(WipingBuffer out=new WipingBuffer()){
            for(;;){int n=in.read(block);if(n<0)break;if(n==0||n>cap-out.size())throw new IOException("invalid or oversized document");out.write(block,0,n);}
            if(out.size()==0)throw new IOException("empty document");return out.toByteArray();
        }finally{java.util.Arrays.fill(block,(byte)0);}
    }
    static boolean sameBytes(InputStream reader,byte[] expected)throws IOException{
        byte[] b=new byte[8192];int at=0;
        try{while(at<expected.length){int n=reader.read(b,0,Math.min(b.length,expected.length-at));if(n<=0)return false;
            for(int i=0;i<n;i++)if(expected[at+i]!=b[i])return false;at+=n;}return reader.read()==-1;}finally{java.util.Arrays.fill(b,(byte)0);}
    }
    static final class WipingBuffer extends ByteArrayOutputStream{public void close(){java.util.Arrays.fill(buf,(byte)0);reset();}}
}
