package com.aryan.custudentportal.rustpreview;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;
import java.util.stream.Stream;
import javax.imageio.ImageIO;

/** Non-APK, desktop-JVM declarations exercised against the real Rust cdylib. */
public final class MainActivity {
    static native long nativeNewOfflineSession();
    static native void nativeEndOfflineSession(long h);
    static native long nativeRequestOfflineUnlock(long h);
    static native boolean nativeAcceptVerifiedUnlock(long h,long token,String root);
    static native String nativeOfflineHtml(long h,String route,String root);
    static native String nativeRevealedIdCard(long h,String root,int day,int minute);
    static native long nativeNewAttendanceSession();
    static native void nativeEndAttendanceSession(long h);
    static native long nativeNewSectionSession();
    static native void nativeEndSectionSession(long h);
    static native String nativeReviewAttendance(long h,String json,String origin,long epoch);
    static native String nativeCommitAttendance(long h,String json,String origin,String root,long epoch);
    static native long nativePinAccountForPicker(long h,int op,int nonce);
    static native boolean nativeVerifyPickerLease(long ticket,int nonce,long h);
    static native void nativeReleasePickerTicket(long ticket,int nonce);
    static native byte[] nativeExportEncryptedBackup(long h,String root,char[] pass);
    static native int[] nativeImportAcademicBackup(long h,String root,byte[] file,char[] pass,boolean legacy);
    static native boolean nativeSaveReviewedPhoto(long h,String root,byte[] png);
    static native long[] nativePrepareAcademicClear(long h,String root);
    static native long[] nativeConfirmAcademicClear(long h,String root,long ticket);
    static native void nativeCancelAcademicClear(long h,long ticket);
    static native long nativeStartPreviewReset(long h,String root);
    static native String nativeDescribePreviewReset(long reset);
    static native boolean nativeAcceptResetFirst(long reset);
    static native long nativeAcceptResetFinal(long reset);
    static native String nativeFinishPreviewReset(long reset,long nonce,String root,boolean os,boolean cookies,boolean foreground);
    static native void nativeCancelPreviewReset(long reset);
    static final String ORIGIN="https://students.cuchd.in",aUid="QAPRIVATE001",bUid="QAPRIVATE002";
    static final byte[] EMPTY=new byte[0];
    static int assertions;
    static void check(boolean ok,String why){assertions++;if(!ok) throw new AssertionError(why);}
    static boolean has(String text,String fragment){return text!=null&&text.contains(fragment);}
    static void seed(String root,String uid) {
        long h=nativeNewAttendanceSession(); check(h>0,"attendance handle");
        String data="{\"ok\":true,\"origin\":\""+ORIGIN+"\",\"studentUid\":\""+uid+"\",\"tables\":[{\"headers\":[\"Subject\",\"Course Code\",\"Present\",\"Total\"],\"rows\":[[\"Synthetic Calculus\",\"CAL101\",\"8\",\"10\"]]}],\"truncated\":false,\"rejectedRows\":0}";
        try {
            check(has(nativeReviewAttendance(h,data,ORIGIN,17),"Preview only"),"synthetic review");
            check(has(nativeCommitAttendance(h,data,ORIGIN,root,17),"Confirmed local save: 1 of 1"),"actual SQLite seed");
        } finally { nativeEndAttendanceSession(h); }
    }
    static long unlock(String root,boolean enroll){
        long h=nativeNewOfflineSession(),token=nativeRequestOfflineUnlock(h);
        check(h>0&&token>0,"setup or unlock challenge");
        check(!nativeAcceptVerifiedUnlock(h,token,root),"OS callback alone cannot admit PIN protected state");
        int expected=enroll?2:154;
        check(NativePinPrompt.nativeStage(h,token,root)==expected,"PIN stage expected="+expected);
        byte[] pin={'4','2','3','6'},repeat=enroll?pin.clone():EMPTY;
        check(NativePinPrompt.nativeFinishUnlock(h,token,root,enroll?2:3,pin,repeat)==1,"real local PIN admission");
        check(Arrays.equals(pin,new byte[pin.length])&&Arrays.equals(repeat,new byte[repeat.length]),"PIN arrays wiped");
        return h;
    }
    static Map<String,String> snapshot(Path root) throws Exception {
        Map<String,String> state=new TreeMap<>();
        try(Stream<Path> files=Files.walk(root)) {
            for(Path f:files.filter(Files::isRegularFile).toList()) {
                check(!Files.isSymbolicLink(f),"synthetic fixture has no links");
                // WAL frames may change when SQLite checkpoints read/write handles; unchanged
                // bytes on denied operations must include their sidecars as well.
                state.put(root.relativize(f).toString(),Base64.getEncoder().encodeToString(Files.readAllBytes(f)));
            }
        }
        return state;
    }
    static void cancel(long t){nativeCancelPreviewReset(t);}
    static long[] confirmReset(long h,String root){
        long t=nativeStartPreviewReset(h,root);
        check(t>0&&has(nativeDescribePreviewReset(t),"Exported backups"),"review exact reset scope");
        check(nativeAcceptResetFirst(t),"affirm review");
        long n=nativeAcceptResetFinal(t);check(n>0,"second confirmation");return new long[]{t,n};
    }
    static java.nio.file.Path root(Path base,String sub) throws Exception {
        return Files.createDirectory(base.resolve(sub),PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")));
    }
    public static void main(String[] args) throws Exception {
        if(args.length!=2)throw new IllegalArgumentException("compiled cdylib plus new fixture sandbox");
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        Path base=Path.of(args[1]),a=root(base,"one"),b=root(base,"two");
        String ar=a.toString(),br=b.toString();
        seed(ar,aUid);seed(br,bUid);
        long old=unlock(ar,true),foreign=unlock(br,true);
        int nonce=0x4665; long ticket=nativePinAccountForPicker(old,1,nonce);
        check(ticket>0,"fresh original picker ticket");
        check(!nativeVerifyPickerLease(ticket,nonce,old),"old handle refused");
        check(!nativeVerifyPickerLease(ticket,nonce,foreign),"foreign account refused");
        nativeEndOfflineSession(old);
        long h=unlock(ar,false);
        check(!nativeVerifyPickerLease(ticket,nonce+1,h),"incorrect picker nonce");
        check(nativeVerifyPickerLease(ticket,nonce,h)&&nativeVerifyPickerLease(ticket,nonce,h),"same newly verified OS+PIN lease may review and save");
        nativeReleasePickerTicket(ticket,nonce);
        check(!nativeVerifyPickerLease(ticket,nonce,h),"revoked picker receipt");
        nativeEndOfflineSession(foreign);
        check(!has(nativeOfflineHtml(h,"idcard",ar),aUid),"ordinary ID masked");
        check(has(nativeRevealedIdCard(h,ar,1,720),aUid),"UID visible only through explicit per-view native control");
        check(!has(nativeOfflineHtml(h,"idcard",ar),aUid),"ordinary view still masked after reveal");
        char[] pass="Synthetic QA phrase 1234".toCharArray();
        byte[] backup=nativeExportEncryptedBackup(h,ar,pass);
        check(backup!=null&&backup.length>100,"encrypted export actual JNI");
        check(!new String(backup,java.nio.charset.StandardCharsets.UTF_8).contains("Synthetic Calculus"),"no plaintext academic record in export");
        Path kept=base.resolve("chosen-backup.cubak");Files.write(kept,backup);
        Map<String,String> before=snapshot(a),beforeB=snapshot(b);
        check(nativeImportAcademicBackup(h,ar,backup,"fixture different".toCharArray(),false)==null,"wrong pass rejected");
        check(before.equals(snapshot(a)),"wrong pass leaves all local bytes untouched");
        check(nativeImportAcademicBackup(h,ar,backup,pass,false)==null,
            "even valid encrypted export cannot be restored as authority");
        byte[] legacy=("{\"app\":\"cu-student-portal\",\"version\":1,\"subjects\":["
            +"{\"name\":\"Retired source\",\"code\":\"ZZ1\",\"baseAttended\":1,\"baseTotal\":2}]}")
            .getBytes(java.nio.charset.StandardCharsets.UTF_8);
        check(nativeImportAcademicBackup(h,ar,legacy,new char[0],true)==null,"legacy JSON remains disabled");
        check(nativeImportAcademicBackup(h,ar,null,null,false)==null,"unsupported document is never read");
        check(has(nativeOfflineHtml(h,"subjects",ar),"Synthetic Calculus"),"protected record remains");
        BufferedImage im=new BufferedImage(96,60,BufferedImage.TYPE_INT_RGB);
        im.setRGB(5,6,0x7f8f6b);
        ByteArrayOutputStream os=new ByteArrayOutputStream();ImageIO.write(im,"png",os);
        check(!nativeSaveReviewedPhoto(h,ar,os.toByteArray()),"well-formed device portrait cannot become official");
        String id=nativeOfflineHtml(h,"idcard",ar);
        check(!has(id,"data:image/bmp;base64,")&&!has(id,aUid),"no local image and ordinary UID masking");
        check(!nativeSaveReviewedPhoto(h,ar,new byte[]{0,1,2}),"invalid selected image rejected");
        check(!nativeSaveReviewedPhoto(h,ar,null),"no portrait input is processed");
        check(has(nativeRevealedIdCard(h,ar,1,720),aUid),"explicit official binding reveal still available");
        for(int op:new int[]{2,3,4}) check(nativePinAccountForPicker(h,op,nonce+op)==0,"disabled picker operation "+op);
        check(before.equals(snapshot(a)),"all retired import/photo/picker attempts kept authoritative bytes unchanged");
        // Put a sentinel OUTSIDE the known ownership namespace even within preview's root.
        Files.writeString(a.resolve("unrelated.keep"),"synthetic preserved");
        Files.writeString(b.resolve("foreign.keep"),"different fixture");beforeB=snapshot(b);
        long t=nativeStartPreviewReset(h,ar);
        check(t>0&&nativeAcceptResetFinal(t)==0,"cannot skip first consent");cancel(t);
        t=nativeStartPreviewReset(h,ar);check(t>0&&nativeAcceptResetFirst(t),"first accepted");
        check(nativeFinishPreviewReset(t,1,ar,true,true,true)==null,"one consent cannot clear");cancel(t);
        long[] p=confirmReset(h,ar);long n=p[1];t=p[0];
        check(nativeFinishPreviewReset(t,n,ar,false,true,true)==null,"no OS re-verification refused");cancel(t);
        p=confirmReset(h,ar);
        check(nativeFinishPreviewReset(p[0],p[1],ar,true,false,true)==null,"no affirmative portal-clear callback refused");cancel(p[0]);
        p=confirmReset(h,ar);
        check(!has(nativeFinishPreviewReset(p[0],p[1],ar,true,true,true),"Reset complete."),"live offline slot forbids reset");cancel(p[0]);
        check(has(nativeOfflineHtml(h,"subjects",ar),"Synthetic Calculus"),"rejected resets kept protected rows");
        p=confirmReset(h,ar);nativeEndOfflineSession(h);
        long section=nativeNewSectionSession();check(section>0,"outstanding section writer slot");
        check(!has(nativeFinishPreviewReset(p[0],p[1],ar,true,true,true),"Reset complete."),"live section slot forbids reset");
        nativeEndSectionSession(section);cancel(p[0]);
        h=unlock(ar,false);
        p=confirmReset(h,ar);nativeEndOfflineSession(h);
        long att=nativeNewAttendanceSession();
        check(!has(nativeFinishPreviewReset(p[0],p[1],ar,true,true,true),"Reset complete."),"live attendance slot forbids reset");
        nativeEndAttendanceSession(att);cancel(p[0]);
        h=unlock(ar,false);
        p=confirmReset(h,ar);nativeEndOfflineSession(h);
        check(has(nativeFinishPreviewReset(p[0],p[1],ar,true,true,true),"Reset complete."),"fully authorized synthetic erase");
        check(nativeFinishPreviewReset(p[0],p[1],ar,true,true,true)==null,"reset proof not replayed");
        check(beforeB.equals(snapshot(b)),"other account bytes including registry remain untouched");
        check(Arrays.equals(Files.readAllBytes(kept),backup)&&Files.readString(a.resolve("unrelated.keep")).equals("synthetic preserved"),"separately selected export and unrelated file preserved");
        Map<String,String> rest=snapshot(a);
        check(rest.keySet().stream().noneMatch(x->x.startsWith("academic-")||x.startsWith("cuims-")||x.startsWith("portrait-")||x.endsWith("policy.sqlite")||x.startsWith("cu-preferences")), "no owned academic/portrait/PIN rows left");
        // Unrelated disposable sandbox only. No browser callback is supplied:
        // clearing local academic records is not a full reset or sign-out.
        String third=root(base,"academic-clear-only").toString();String uid="QAPRIVATE003";
        seed(third,uid);
        Path savedOld=Path.of(third,"academic-preserved-test.db");
        Files.writeString(savedOld,"untouched legacy fixture");
        long clearHandle=unlock(third,true);
        check(nativePrepareAcademicClear(0,third)==null,"no unauthenticated academic clearing");
        long[] preview=nativePrepareAcademicClear(clearHandle,third);
        check(preview!=null&&preview.length==8&&preview[1]==1&&preview[7]==1,"show real subject/receipt counts");
        nativeCancelAcademicClear(clearHandle,preview[0]);
        check(nativeConfirmAcademicClear(clearHandle,third,preview[0])==null,"cancelled clear cannot run");
        preview=nativePrepareAcademicClear(clearHandle,third);
        check(nativeConfirmAcademicClear(clearHandle,br,preview[0])==null,"wrong app sandbox refused");
        preview=nativePrepareAcademicClear(clearHandle,third);
        nativeEndOfflineSession(clearHandle);clearHandle=unlock(third,false);
        check(nativeConfirmAcademicClear(clearHandle,third,preview[0])==null,"fresh unlock does not revive stale authorization");
        preview=nativePrepareAcademicClear(clearHandle,third);
        long[] removed=nativeConfirmAcademicClear(clearHandle,third,preview[0]);
        check(removed!=null&&Arrays.equals(removed,Arrays.copyOfRange(preview,1,8)),"all seven actual delete counts equal reviewed counts");
        check(nativeConfirmAcademicClear(clearHandle,third,preview[0])==null,"one-shot clear");
        check(!has(nativeOfflineHtml(clearHandle,"subjects",third),"Synthetic Calculus"),"actually removed reviewed subject");
        check(Files.readString(savedOld).equals("untouched legacy fixture"),"explicit clear leaves separate legacy bytes untouched");
        check(has(nativeRevealedIdCard(clearHandle,third,1,720),uid),"private registration preserved");
        nativeEndOfflineSession(clearHandle);clearHandle=unlock(third,false);
        check(has(nativeRevealedIdCard(clearHandle,third,1,720),uid),"original app PIN and identity survive reopening");
        nativeEndOfflineSession(clearHandle);
        System.out.println("PrivateServicesJNI: "+assertions+" checks passed");
    }
}
final class NativePinPrompt {
    static native int nativeStage(long h,long challenge,String root);
    static native int nativeFinishUnlock(long h,long challenge,String root,int action,byte[] pin,byte[] repeat);
}
