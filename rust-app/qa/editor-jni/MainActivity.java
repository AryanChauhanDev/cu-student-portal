package com.aryan.custudentportal.rustpreview;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Production JNI contract, disposable local fixture; no real portal/device. */
public final class MainActivity {
    static native long nativeNewOfflineSession();
    static native long nativeRequestOfflineUnlock(long h);
    static native boolean nativeAcceptVerifiedUnlock(long h,long token,String root);
    static native void nativeLockOffline(long h);
    static native void nativeEndOfflineSession(long h);
    static native String nativeOfflineHtml(long h,String route,String root);
    static native String nativeHtml(String route);
    static int n;
    static void ok(boolean condition,String label) {
        if (!condition) throw new AssertionError(label);
        ++n;
    }
    static long ticket(String s) {
        Matcher m=Pattern.compile("\"ticket\":([0-9]+)").matcher(s);
        if(!m.find())throw new AssertionError("missing native ticket");
        return Long.parseLong(m.group(1));
    }
    static String action(long h,String r,long t,String cmd,String data) {
        return EditorNative.apply(h,r,t,cmd,data);
    }
    static void unlock(long h,String r,boolean explicitInitialSkip) {
        long c=nativeRequestOfflineUnlock(h);
        ok(c>0,"fresh synthetic platform challenge");
        boolean ready=nativeAcceptVerifiedUnlock(h,c,r);
        if(explicitInitialSkip) {
            ok(!ready,"missing policy cannot implicitly unlock");
            ok(NativePinPrompt.explicitlyChooseSystemOnlyAfterVerifiedFixtureChallenge(h,c,r),
                "explicit synthetic setup opt-out");
        } else ok(ready,"fresh verified OS challenge");
    }
    static boolean has(String s,String part) {return s!=null&&s.contains(part);}
    static boolean status(String s,String k) {return has(s,"\"status\":\""+k+"\"");}
    static final String DISPLAY="[ [\"dark\",\"false\"], [\"hidden\",\"true\"] ]";
    static final String[] RETIRED={
        "new-subject","new-slot","new-assessment","new-result","new-module-fees","new-module-datesheet",
        "edit-subject-1","edit-subject-2","edit-slot-1","edit-assessment-1","edit-result-1",
        "new-attendance-note-1","correct-attendance-note-1","edit-profile","choose-horizon-7",
        "select-photo","import-backup","import-legacy-backup"
    };

    public static void main(String[] args)throws Exception {
        String prefix="https://cu-preview.invalid/screen/";
        for (String route:RETIRED)
            ok(EditorRoutes.command(prefix+route)==null,"retired Java action refused: "+route);
        for (String bad:new String[]{"https://students.cuchd.in/screen/edit-preferences",
            prefix+"edit-preferences?dark=true",prefix+"edit-preferences#hidden",prefix+"edit%2dpreferences"})
            ok(EditorRoutes.command(bad)==null,"ambiguous/nonlocal action refused");
        ok("edit-preferences".equals(EditorRoutes.command(prefix+"edit-preferences")),"only display editor remains");
        System.load(args[0]);
        String root=args[1]; long h=nativeNewOfflineSession();
        try {
            ok(EditorNative.open(h,root,"edit-preferences")==null,"locked before platform confirmation");
            ok(EditorNative.document(h,root,"subjects")==null,"no protected projection while locked");
            ok(!nativeAcceptVerifiedUnlock(h,777,root),"unrequested callback refused");
            unlock(h,root,true);
            for (String route:RETIRED)
                ok(EditorNative.open(h,root,route)==null,"retired direct JNI action refused: "+route);
            for (String cmd:new String[]{"request-delete","confirm-delete","restore"}) {
                ok(action(h,root,1,cmd,"")==null,"invented edit ticket invalid");
            }
            ok(EditorNative.documentAt(h,root,"timetable",0,630)==null&&
                EditorNative.documentAt(h,root,"timetable",7,-1)==null,"invalid civil clock refused");
            ok(has(EditorNative.documentAt(h,root,"timetable",7,630),"Sun"),"valid day still rendered");
            String subjects=nativeOfflineHtml(h,"subjects",root);
            ok(has(subjects,"Official fixture")&&!has(subjects,"Preserved legacy fixture"),"official-only subject projection");
            ok(!has(subjects,"/screen/new-subject")&&!has(subjects,"/screen/edit-subject"),"no academic editor capability");
            long leap=java.time.LocalDate.of(2024,2,29).toEpochDay();
            String card=DateSheetClock.documentAt(h,root,4,1439,leap);
            ok(has(card,"Official fixture exam")&&has(card,"<strong>Tomorrow</strong>"),"official exam uses validated local date");
            ok(has(DateSheetClock.documentAt(h,root,5,0,leap+1),"<strong>Today</strong>"),"civil midnight changes countdown");
            ok(DateSheetClock.documentAt(h,root,4,0,leap+1)==null&&
                DateSheetClock.documentAt(h,root,4,1440,leap)==null,"inconsistent date and time rejected");
            ok(!has(nativeOfflineHtml(h,"datesheet",root),"<strong>Tomorrow</strong>"),"no clock does not invent countdown");
            ok(nativeHtml("forecast")==null&&nativeHtml("forecast?attended=2&total=3&target=75")==null
                &&nativeHtml("scenario")==null,"retired public academic input routes denied by native ABI");
            ok(nativeHtml("offline-sections")==null&&nativeHtml("preview-status")==null,
                "retired public information routes denied at the native entry point");
            ok(has(nativeHtml("login"),"/portal/students")&&!has(nativeHtml("login"),"/portal/uims"),"official Students sign-in remains");
            String opened=EditorNative.open(h,root,"edit-preferences");
            long t=ticket(opened);
            ok(has(opened,"\"key\":\"dark\"")&&has(opened,"\"key\":\"hidden\"")&&
                !has(opened,"\"key\":\"name\"")&&!has(opened,"\"key\":\"target\"")&&
                !has(opened,"QAEDITORFIXTURE01"),"display-only sheet without unrelated data");
            try (var files=Files.list(Path.of(root))) {
                ok(files.noneMatch(p->p.getFileName().toString().startsWith("preferences-")),"opening settings writes nothing");
            }
            ok(status(action(h,root,t,"save","[[\"name\",\"No\"] ,[ \"hidden\",\"true\"]]"),"invalid"),"forged profile field rejected");
            ok(status(action(h,root,t,"save","[[\"target\",\"95\"],[\"hidden\",\"true\"]]"),"invalid"),"forged attendance target rejected");
            ok(status(action(h,root,t,"save","[[\"dark\",\"true\"],[\"dark\",\"false\"]]"),"invalid"),"duplicate update keys rejected");
            ok(action(h,root,t,"confirm-delete","")==null,"display ticket cannot delete a row");
            ok(status(action(h,root,t,"cancel",""),"cancelled"),"nonmutating cancellation");
            ok(action(h,root,t,"save",DISPLAY)==null,"cancelled ticket cannot replay");
            t=ticket(EditorNative.open(h,root,"edit-preferences"));
            nativeLockOffline(h);
            ok(action(h,root,t,"save",DISPLAY)==null,"relock invalidates display ticket");
            unlock(h,root,false);
            ok(action(h,root,t,"save",DISPLAY)==null,"later unlock cannot reuse stale ticket");
            t=ticket(EditorNative.open(h,root,"edit-preferences"));
            ok(status(action(h,root,t,"save",DISPLAY),"saved"),"supported display settings save");
            ok(has(nativeOfflineHtml(h,"settings",root),"data-theme=\"light\""),"confirmed theme in private view");
            ok(action(h,root,t,"save",DISPLAY)==null,"one-use preferences ticket");
        } finally {nativeEndOfflineSession(h);}
        ok(EditorNative.open(h,root,"edit-preferences")==null,"retired handle denied");
        System.out.println("Editor JNI: "+n+" checks passed; synthetic platform proof and SQLite; no device claim.");
    }
}
