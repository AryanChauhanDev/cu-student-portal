package com.aryan.custudentportal.rustpreview;

import com.aryan.custudentportal.rustpreview.OfficialSectionController.Document;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Section;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Step;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Task;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Ticket;
import com.aryan.custudentportal.rustpreview.OfficialSectionController.Read;

final class OfficialSectionControllerTest {
    private static final String ORIGIN="https://students.cuchd.in";
    private static final Object VIEW=new Object();
    private static Document document(long epoch,String path) { return Document.committed(VIEW,epoch,ORIGIN+path,true); }
    private static void require(boolean accepted) { if (!accepted) throw new AssertionError(); }
    private static final class Native implements OfficialSectionController.NativeAccess {
        int invalidations, previews, saves, staged;
        Read read=Read.READY;
        String route="/student/attendance";
        String reviewed;
        @Override public void invalidate(long flow) { require(flow>0); invalidations++; reviewed=null; }
        @Override public boolean preview(Ticket ticket,String wire) { previews++; reviewed=wire; return true; }
        @Override public boolean saveReviewed(Ticket ticket,String freshWire) {
            boolean same=freshWire.equals(reviewed);
            reviewed=null;
            if (same) saves++;
            return same;
        }
        @Override public boolean beginAuto(long flow,String origin) { return flow>0 && ORIGIN.equals(origin); }
        @Override public Read autoStage(Ticket ticket,String wire) { staged++; return read; }
        @Override public String approveGetPath(Ticket ticket,String wire) { return route; }
    }

    private static void officialForegroundOnly() {
        Object unrelated=new Object();
        require(Document.committed(unrelated,1,"https://students.cuchd.in.invalid/student",true)==null);
        require(Document.committed(unrelated,1,"https://who@students.cuchd.in/student",true)==null);
        require(Document.committed(unrelated,1,"https://students.cuchd.in:8443/student",true)==null);
        require(Document.committed(unrelated,1,ORIGIN+"/student",false)==null);
        require(Document.committed(unrelated,0,ORIGIN+"/student",true)==null);
        require(document(1,"/student")!=null);
    }

    private static void manualRequiresFreshSeparateExplicitConfirmation() {
        Native nativeAccess=new Native();
        OfficialSectionController gate=new OfficialSectionController(nativeAccess);
        Document current=document(1,"/student/marks");
        require(gate.beginConfirm(current)==null);
        Ticket read=gate.beginReview(Section.MARKS,current);
        require(read.task==Task.REVIEW && read.section==Section.MARKS);
        require(!gate.didReview(read,document(2,"/student/marks"),"captured"));
        require(nativeAccess.previews==0 && nativeAccess.saves==0);
        require(gate.didReview(read,current,"captured"));
        require(!gate.didConfirm(read,current,"captured"));
        Ticket confirmation=gate.beginConfirm(current);
        require(confirmation.task==Task.CONFIRM && confirmation!=read);
        require(!gate.didConfirm(confirmation,current,"changed"));
        require(!gate.didConfirm(confirmation,current,"captured"));
        require(gate.beginConfirm(current)==null && nativeAccess.saves==0);
        Ticket fresh=gate.beginReview(Section.MARKS,current);
        require(gate.didReview(fresh,current,"new"));
        Ticket agree=gate.beginConfirm(current);
        require(gate.didConfirm(agree,current,"new"));
        require(!gate.didConfirm(agree,current,"new") && nativeAccess.saves==1);
    }

    private static void cancellationRefusesRetainedCallbacks() {
        Native nativeAccess=new Native();
        OfficialSectionController gate=new OfficialSectionController(nativeAccess);
        Document current=document(1,"/student/marks");
        Ticket read=gate.beginReview(Section.MARKS,current);
        gate.cancel();
        require(!gate.didReview(read,current,"stale") && nativeAccess.previews==0);
        read=gate.beginReview(Section.MARKS,current);
        require(gate.didReview(read,current,"captured"));
        Ticket confirmation=gate.beginConfirm(current);
        gate.cancel();
        require(!gate.didConfirm(confirmation,current,"captured") && nativeAccess.saves==0);
        require(nativeAccess.invalidations>=2);
    }

    private static void autoKeepsTwelveSectionsAndNeverSavesOnItsOwn() {
        Native nativeAccess=new Native();
        OfficialSectionController gate=new OfficialSectionController(nativeAccess);
        Document current=document(1,"/student/profile");
        Step step=gate.beginAuto(current);
        for (Section section:Section.values()) {
            require(step.read!=null && step.read.task==Task.AUTO_READ && step.read.section==section);
            step=gate.didAutoRead(step.read,current,"capture");
        }
        require(step.ready && step.read==null && step.safeGetUrl==null);
        require(gate.readyFlow(current)>0 && gate.readyFlow(document(2,"/student/profile"))==0);
        require(nativeAccess.staged==12 && nativeAccess.saves==0);
    }

    private static void navigationRequiresApprovedRelativePathAndFreshCommit() {
        Native nativeAccess=new Native();
        OfficialSectionController gate=new OfficialSectionController(nativeAccess);
        Document profile=document(1,"/student/profile");
        Step step=gate.beginAuto(profile);
        step=gate.didAutoRead(step.read,profile,"profile");
        nativeAccess.read=Read.NEED_LINK;
        step=gate.didAutoRead(step.read,profile,"not-here");
        require(step.read.task==Task.AUTO_LINK && step.read.section==Section.ATTENDANCE);
        Ticket original=step.read;
        step=gate.didFindGet(step.read,profile,"visible-link");
        require((ORIGIN+"/student/attendance").equals(step.safeGetUrl));
        require(gate.didFindGet(original,profile,"visible-link")==null);
        require(gate.didCommitGet(document(1,"/student/attendance"))==null);
        step=gate.didCommitGet(document(2,"/student/attendance"));
        require(step.read.documentEpoch()==2 && step.read.section==Section.ATTENDANCE);
        require(nativeAccess.saves==0);
    }

    private static void unsafeGetAndUnexpectedRedirectNeverProduceReadTickets() {
        for (String target:new String[]{"//foreign.invalid/student","/student/../attendance","/student/attendance?pay=now",
                "javascript:void(0)", "/student/attendance#form", "/student/%2e/attendance", "/student/profile"}) {
            Native nativeAccess=new Native();
            OfficialSectionController gate=new OfficialSectionController(nativeAccess);
            Document current=document(1,"/student/profile");
            nativeAccess.read=Read.NEED_LINK;
            nativeAccess.route=target;
            Step step=gate.beginAuto(current);
            step=gate.didAutoRead(step.read,current,"content");
            step=gate.didFindGet(step.read,current,"hint");
            require(step.safeGetUrl==null && step.read.section==Section.ATTENDANCE);
        }
        Native nativeAccess=new Native();
        OfficialSectionController gate=new OfficialSectionController(nativeAccess);
        Document current=document(1,"/student/profile");
        nativeAccess.read=Read.NEED_LINK;
        Step step=gate.beginAuto(current);
        step=gate.didAutoRead(step.read,current,"content");
        step=gate.didFindGet(step.read,current,"hint");
        require(step.safeGetUrl!=null);
        require(gate.didCommitGet(document(2,"/student/login"))==null);
        require(gate.didCommitGet(document(3,"/student/attendance"))==null);
        require(nativeAccess.invalidations>0);
    }

    private static void humanChallengesWrongAccountAndRetriesStayBounded() {
        for(Read result:new Read[]{Read.HUMAN_STEP,Read.WRONG_ACCOUNT}) {
            Native nativeAccess=new Native();
            OfficialSectionController gate=new OfficialSectionController(nativeAccess);
            Document current=document(1,"/student/profile");
            Step step=gate.beginAuto(current);
            nativeAccess.read=result;
            require(gate.didAutoRead(step.read,current,"content")==null);
            require(nativeAccess.invalidations>0 && nativeAccess.saves==0);
        }
        Native nativeAccess=new Native();
        OfficialSectionController gate=new OfficialSectionController(nativeAccess);
        Document current=document(1,"/student/profile");
        Step step=gate.beginAuto(current);
        nativeAccess.read=Read.RETRY;
        for(int i=0;i<3;i++) {
            Ticket replaced=step.read;
            step=gate.didAutoRead(step.read,current,"not-ready");
            require(step.read!=replaced && step.read.section==Section.PROFILE);
            require(gate.didAutoRead(replaced,current,"stale")==null);
        }
        step=gate.didAutoRead(step.read,current,"still-not-ready");
        Ticket lookup=step.read;
        require(lookup.task==Task.AUTO_LINK && lookup.section==Section.PROFILE);
        nativeAccess.route=null;
        step=gate.didFindGet(lookup,current,"no-link");
        require(step.read.section==Section.ATTENDANCE && nativeAccess.staged==4 && nativeAccess.saves==0);
        require(gate.didFindGet(lookup,current,"repeated-link")==null);
    }

    private static void boundedFallbackFindsVisibleRouteAndNeverLoops() {
        Native nativeAccess=new Native();
        nativeAccess.route="/student/profile";
        nativeAccess.read=Read.RETRY;
        OfficialSectionController gate=new OfficialSectionController(nativeAccess);
        Document dashboard=document(1,"/student");
        Step step=gate.beginAuto(dashboard);
        for(int i=0;i<4;i++) step=gate.didAutoRead(step.read,dashboard,"section-heading-without-data");
        require(step.read.task==Task.AUTO_LINK && step.read.section==Section.PROFILE);
        step=gate.didFindGet(step.read,dashboard,"visible-link");
        require((ORIGIN+nativeAccess.route).equals(step.safeGetUrl));
        Document target=document(2,nativeAccess.route);
        step=gate.didCommitGet(target);
        for(int i=0;i<4;i++) {
            require(step.read.task==Task.AUTO_READ && step.read.section==Section.PROFILE);
            step=gate.didAutoRead(step.read,target,"still-unavailable");
        }
        require(step.read.task==Task.AUTO_READ && step.read.section==Section.ATTENDANCE);
        require(step.safeGetUrl==null && nativeAccess.staged==8 && nativeAccess.saves==0);
    }

    public static void main(String... args) {
        officialForegroundOnly();
        manualRequiresFreshSeparateExplicitConfirmation();
        cancellationRefusesRetainedCallbacks();
        autoKeepsTwelveSectionsAndNeverSavesOnItsOwn();
        navigationRequiresApprovedRelativePathAndFreshCommit();
        unsafeGetAndUnexpectedRedirectNeverProduceReadTickets();
        humanChallengesWrongAccountAndRetriesStayBounded();
        boundedFallbackFindsVisibleRouteAndNeverLoops();
        System.out.println("8 Java official-section controller fixture groups passed");
    }
}
