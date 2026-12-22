package com.aryan.custudentportal.rustpreview;
import java.util.regex.*;
import java.nio.file.*;
/** Calls production JNI exports against a disposable SQLite root. Gated test harness, not an Activity. */
public final class MainActivity{
    static native long nativeNewOfflineSession();
    static native long nativeRequestOfflineUnlock(long h);
    static native boolean nativeAcceptVerifiedUnlock(long h,long token,String root);
    static native void nativeLockOffline(long h);
    static native void nativeEndOfflineSession(long h);
    static native String nativeOfflineHtml(long h,String route,String root);
    static int n;
    static void ok(boolean condition,String label){if(!condition)throw new AssertionError(label);++n;}
    static long ticket(String s){Matcher m=Pattern.compile("\"ticket\":([0-9]+)").matcher(s);if(!m.find())throw new AssertionError("missing native ticket");return Long.parseLong(m.group(1));}
    static String vals(String name){return "[[\"name\",\""+name+"\"],[\"code\",\"QAL002\"],[\"credits\",\"3\"],[\"teacher\",\"\"],[\"leaves\",\"0\"],[\"target\",\"\"],[\"attended\",\"1\"],[\"total\",\"3\"]]";}
    static String action(long h,String r,long t,String cmd,String data){return EditorNative.apply(h,r,t,cmd,data);}
    static void unlock(long h,String r,boolean explicitInitialSkip){
        long c=nativeRequestOfflineUnlock(h);ok(c>0,"fresh synthetic platform challenge");
        boolean ready=nativeAcceptVerifiedUnlock(h,c,r);
        if(explicitInitialSkip){
            ok(!ready,"missing policy cannot implicitly unlock");
            ok(NativePinPrompt.explicitlyChooseSystemOnlyAfterVerifiedFixtureChallenge(h,c,r),"explicit synthetic setup opt-out");
        }else ok(ready,"fresh platform proof accepted after explicitly configured system-only policy");
    }
    static boolean status(String s,String k){return s!=null&&s.contains("\"status\":\""+k+"\"");}
    public static void main(String[] args)throws Exception{
        for(String bad:new String[]{"https://students.cuchd.in/screen/new-subject","https://cu-preview.invalid/screen/new-subject?name=hidden","https://cu-preview.invalid/screen/edit-subject-1#fragment","https://cu-preview.invalid/screen/edit-subject-00","https://cu-preview.invalid/screen/new-subject%2f","https://cu-preview.invalid/portal/new-subject"})ok(EditorRoutes.command(bad)==null,"non-local or ambiguous action rejected");
        ok("new-module-fees".equals(EditorRoutes.command("https://cu-preview.invalid/screen/new-module-fees")),"official local command selected");
        InlineChoices model=new InlineChoices();for(int i=0;i<24;++i)model.add("key-"+i,"Subject "+i,"key-15");
        int[] list=new int[InlineChoices.VISIBLE_LIMIT];ok(model.matches("",list)==24&&list.length==8&&list[7]==7,"at most eight visible choices");
        ok(model.matches("KEY-23",list)==0&&"key-15".equals(model.value()),"typing a key does not select it");
        ok(model.matches("SUBjECt 23",list)==1&&"key-15".equals(model.value()),"filter retains prior choice");model.chooseRendered(list[0]);ok("key-23".equals(model.value()),"only actual option index chooses source key");
        System.load(args[0]);String root=args[1];long h=nativeNewOfflineSession();
        try{
            ok(EditorNative.open(h,root,"new-subject")==null,"locked before OS confirmation");ok(EditorNative.document(h,root,"subjects")==null,"no editor links while locked");
            ok(!nativeAcceptVerifiedUnlock(h,777,root),"unrequested callback refused");
            unlock(h,root,true);ok(EditorNative.documentAt(h,root,"timetable",7,630).contains("Sun · Today"),"valid acquired ISO civil day is preserved");ok(EditorNative.documentAt(h,root,"timetable",0,630)==null&&EditorNative.documentAt(h,root,"timetable",7,-1)==null,"unusable civil clock rejected");ok(EditorNative.open(h,root,"edit-subject-1")==null,"official row not manually editable");
            String opened=EditorNative.open(h,root,"new-subject");long t=ticket(opened);
            ok(EditorNative.document(h,root,"subjects").contains("/screen/new-subject"),"native host exposes wired addition");
            ok(opened.contains("Subject name")&&!opened.contains("QAEDITORFIXTURE01"),"native sheet has fields and no UID");
            ok(status(action(h,root,t,"save","[]"),"invalid"),"invalid input may retry without write");
            ok(status(action(h,root,t,"cancel",""),"cancelled"),"cancel is nonmutating");
            ok(action(h,root,t,"save",vals("Never saved"))==null,"cannot replay cancelled form");
            t=ticket(EditorNative.open(h,root,"new-subject"));ok(status(action(h,root,t,"save",vals("Synthetic local")),"saved"),"explicit save");
            ok(EditorNative.document(h,root,"subjects").contains("/screen/edit-subject-2"),"only local saved row gains edit control");ok(!EditorNative.document(h,root,"subjects").contains("/screen/edit-subject-1"),"no edit button for official row");
            ok(nativeOfflineHtml(h,"subjects",root).contains("Synthetic local"),"reopened SQLite shows saved row");
            String aNote="new-attendance-note-2", cNote="correct-attendance-note-2";
            String note="[[\"date\",\"2024-02-29\"],[\"mark\",\"P\"]]";
            ok(nativeOfflineHtml(h,"subject-2",root).contains("/screen/"+aNote) && !nativeOfflineHtml(h,"subject-1",root).contains("attendance-note-1"),"only local subject advertises attendance form");
            ok(EditorNative.open(h,root,"new-attendance-note-1")==null && EditorNative.open(h,root,cNote)==null,"official and absent corrections unavailable");
            long nt=ticket(EditorNative.open(h,root,aNote));
            ok(status(action(h,root,nt,"save",note.replace("2024","2023")),"invalid"),"invalid date can retry");
            ok(status(action(h,root,nt,"save",note.replace("\"P\"","\"?\"")),"invalid"),"unsupported status rejected");
            ok(status(action(h,root,nt,"save",note),"saved"),"actual dated note saved explicitly");
            String notes=nativeOfflineHtml(h,"subject-2",root);
            ok(notes.contains("2024-02-29 · Present") && notes.contains("2/4 attended") && notes.contains("/screen/"+cNote),"new local evidence included in local projection");
            ok(nativeOfflineHtml(h,"subject-1",root).contains("9/10 attended"),"official totals unchanged");
            nt=ticket(EditorNative.open(h,root,aNote));ok(status(action(h,root,nt,"save",note),"changed"),"add never replaces an existing annotation");
            String choices=EditorNative.open(h,root,cNote);nt=ticket(choices);
            ok(choices.contains("2024-02-29 · Present"),"correction requires selecting an actual note");
            ok(status(action(h,root,nt,"save",note.replace("02-29","03-01")),"invalid"),"unoffered correction date cannot write");
            ok(status(action(h,root,nt,"save",note.replace("\"P\"","\"C\"")),"saved"),"explicit correction saves cancelled");
            ok(nativeOfflineHtml(h,"subject-2",root).contains("2024-02-29 · Cancelled") && nativeOfflineHtml(h,"subject-2",root).contains("1/3 attended"),"corrected date persisted in SQLite");
            nt=ticket(EditorNative.open(h,root,cNote));nativeLockOffline(h);
            ok(action(h,root,nt,"save",note)==null,"relock invalidates pending correction");
            unlock(h,root,false);ok(action(h,root,nt,"save",note)==null,"reopened lease cannot revive pending correction");
            long edit=ticket(EditorNative.open(h,root,"edit-subject-2"));
            ok(status(action(h,root,edit,"save",vals("Updated fixture")),"saved"),"revision-checked update");
            ok(nativeOfflineHtml(h,"subjects",root).contains("Updated fixture"),"updated row visible");
            edit=ticket(EditorNative.open(h,root,"edit-subject-2"));nativeLockOffline(h);
            ok(action(h,root,edit,"save",vals("Should not persist"))==null,"relock invalidates form");
            unlock(h,root,false);ok(action(h,root,edit,"save",vals("Should not persist"))==null,"fresh OS lease cannot revive old ticket");
            edit=ticket(EditorNative.open(h,root,"edit-subject-2"));ok(action(h,root,edit,"confirm-delete","")==null,"no direct delete without separate authorization");
            ok(status(action(h,root,edit,"request-delete",""),"confirm-delete"),"first delete tap just reviews");
            ok(nativeOfflineHtml(h,"subjects",root).contains("Updated fixture"),"review did not delete");
            ok(status(action(h,root,edit,"confirm-delete",""),"deleted"),"separate confirmation deletes local row");
            String after=nativeOfflineHtml(h,"subjects",root);ok(!after.contains("Updated fixture")&&after.contains("Official fixture"),"official record preserved");
            long exam=ticket(EditorNative.open(h,root,"new-module-datesheet"));
            ok(status(action(h,root,exam,"save","[[\"title\",\"Local exam\"],[\"body\",\"\"],[\"date\",\"2024-03-01\"],[\"status\",\"\"]]"),"saved"),"scoped exam date fixture");
            long leap=java.time.LocalDate.of(2024,2,29).toEpochDay();
            String card=DateSheetClock.documentAt(h,root,4,1439,leap);
            ok(card!=null&&card.contains("Local exam")&&card.contains("<strong>Tomorrow</strong>"),"phone local leap date yields tomorrow");
            ok(DateSheetClock.documentAt(h,root,5,0,leap+1).contains("<strong>Today</strong>"),"civil midnight changes exam countdown");
            ok(DateSheetClock.documentAt(h,root,4,0,leap+1)==null&&DateSheetClock.documentAt(h,root,4,1440,leap)==null,"inconsistent or impossible date/time rejected");
            ok(!nativeOfflineHtml(h,"datesheet",root).contains("<strong>Tomorrow</strong>"),"no clock means no invented countdown");
            for(int i=7;i<=90;i++)if(EditorRoutes.horizon("choose-horizon-"+i)!=i)throw new AssertionError("out of range");
            ok(!EditorRoutes.isRecordCommand("choose-horizon-07")&&!EditorRoutes.isRecordCommand("choose-horizon-91")
                    &&!EditorRoutes.isRecordCommand("choose-horizon-5")&&!EditorRoutes.isRecordCommand("choose-horizon-7?x"),"slider command rejects ambiguous inputs");
            ok(nativeOfflineHtml(h,"prediction-48",root).contains("/screen/choose-horizon-48"),"verified private forecast renders current slider control");
            long prefs=ticket(EditorNative.open(h,root,"edit-preferences"));
            try(java.util.stream.Stream<Path> files=Files.list(Paths.get(root))){ok(files.noneMatch(p->p.getFileName().toString().startsWith("preferences-")),"opening preference form creates no file");}
            ok(status(action(h,root,prefs,"save","[[\"name\",\"Test Display\"],[\"course\",\"\"],[\"section\",\"\"],[\"mentor\",\"\"],[\"target\",\"77\"],[\"dark\",\"true\"],[\"hidden\",\"true\"]]"),"saved"),"explicit settings save");
            ok(nativeOfflineHtml(h,"settings",root).contains("Test Display"),"fresh scoped settings shown");
            ok(EditorNative.open(h,root,"https://example.invalid/")==null,"unknown action refused");
        }finally{nativeEndOfflineSession(h);}
        ok(EditorNative.open(h,root,"new-subject")==null,"retired host cannot reuse session");
        System.out.println("Editor JNI: "+n+" checks passed; real SQLite, synthetic account/OS callback; no device claim.");
    }
}
