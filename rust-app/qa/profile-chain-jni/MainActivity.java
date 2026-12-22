package com.aryan.custudentportal.rustpreview;

/** Synthetic JVM-to-production JNI tests; no Android WebView or live CUIMS. */
public final class MainActivity {
    static native long nativeNewSectionSession();
    static native void nativeEndSectionSession(long h);
    static native String nativeProfileBootstrapLink(long h,String wire,String origin,String path,long epoch);
    static native boolean nativeBeginAutoSectionsFromProfile(long h,String origin,String wire,String root,String path,long epoch);
    static native int nativeAutoSectionStageAt(long h,String key,String wire,String origin,String path,String root,long epoch);
    static native int nativeAutoSectionStage(long h,String key,String wire,String origin,String root,long epoch);
    static native String nativeSectionLinkAt(long h,String key,String wire,String origin,String path,String root,long epoch);
    static native String nativeProfileReturnPath(long h,String origin,String path,long epoch);
    static native boolean nativeVerifyProfileReturn(long h,String wire,String origin,String path,long epoch);
    static native String nativeAutoSummary(long h);
    static native boolean nativeAutoSaveIdentityMatches(long h,String wire,String origin,long epoch);
    static final String ORIGIN="https://students.cuchd.in";
    static final String PROFILE="/frmStudentProfile.aspx";
    static final String[] KEYS={"profile","attendance","timetable","marks","syllabus","result","date-sheet","notices","messages","fees","leaves","hostel-mess"};
    static int passed;
    static void check(boolean okay,String label){if(!okay)throw new AssertionError(label);passed++;}
    static String identity(String uid){return "{\"ok\":true,\"origin\":\""+ORIGIN+"\",\"studentUid\":\""+uid+"\"}";}
    static String profile(){return "{\"ok\":true,\"origin\":\""+ORIGIN+"\",\"studentUid\":\"TEST001\",\"section\":\"profile\",\"selectedSemester\":null,\"officialCgpa\":null,\"profile\":[[\"Student Name\",\"Synthetic Student\"]],\"tables\":[],\"truncated\":false,\"rejectedRows\":0}";}
    static String attendance(){return "{\"ok\":true,\"origin\":\""+ORIGIN+"\",\"identityStatus\":\"not-visible\",\"section\":\"attendance\",\"selectedSemester\":null,\"officialCgpa\":null,\"profile\":[],\"tables\":[{\"headers\":[\"Subject\",\"Present\",\"Total\"],\"rows\":[[\"Synthetic Physics\",\"3\",\"4\"]]}],\"truncated\":false,\"rejectedRows\":0}";}
    static long begin(String root){
        long h=nativeNewSectionSession();check(h>0,"open");
        check(nativeBeginAutoSectionsFromProfile(h,ORIGIN,identity("TEST001"),root,PROFILE,10),"begin positive profile");
        check(nativeAutoSectionStageAt(h,"profile",profile(),ORIGIN,PROFILE,root,10)==0,"stage actual profile identity");
        return h;
    }
    public static void main(String[] args){
        System.load(args[0]);String root=args[1];
        long h=nativeNewSectionSession();
        String bootstrap="{\"ok\":true,\"origin\":\""+ORIGIN+"\",\"section\":\"profile\",\"path\":\""+PROFILE+"\"}";
        check(PROFILE.equals(nativeProfileBootstrapLink(h,bootstrap,ORIGIN,"/Home.aspx",2)),"minimal bootstrap");
        check(nativeProfileBootstrapLink(h,bootstrap,ORIGIN,PROFILE,2)==null,"bootstrap no current-path loop");
        check(nativeProfileBootstrapLink(h,bootstrap,ORIGIN,"/Home.aspx",0)==null,"bootstrap positive epoch");
        check(nativeProfileBootstrapLink(-1,bootstrap,ORIGIN,"/Home.aspx",2)==null,"bootstrap valid handle");
        check(nativeProfileBootstrapLink(h,null,ORIGIN,"/Home.aspx",2)==null,"bootstrap null rejected");
        check(nativeAutoSummary(h)==null,"bootstrap not auto state");nativeEndSectionSession(h);
        check(nativeProfileBootstrapLink(h,bootstrap,ORIGIN,"/Home.aspx",2)==null,"closed handle rejected");
        h=begin(root);
        check(nativeAutoSectionStageAt(h,"attendance","{\"ok\":false,\"error\":\"wrong_section\"}",ORIGIN,PROFILE,root,10)==3,"need observed attendance link");
        String link="{\"ok\":true,\"origin\":\""+ORIGIN+"\",\"identityStatus\":\"not-visible\",\"section\":\"attendance\",\"route\":\"/Attendance.aspx\"}";
        check("/Attendance.aspx".equals(nativeSectionLinkAt(h,"attendance",link,ORIGIN,PROFILE,root,10)),"approve exact observed link");
        check(nativeAutoSectionStageAt(h,"attendance",attendance(),ORIGIN,"/Attendance.aspx",root,11)==0,"stage UID-less provisional attendance");
        for(int i=2;i<KEYS.length;i++)check(nativeAutoSectionStageAt(h,KEYS[i],"{\"ok\":false,\"error\":\"section_unavailable\"}",ORIGIN,"/Attendance.aspx",root,11)==2,"explicit missing section not data");
        check(nativeAutoSummary(h)==null,"no provisional summary before final proof");
        check(PROFILE.equals(nativeProfileReturnPath(h,ORIGIN,"/Attendance.aspx",11)),"exact original return path");
        check(nativeVerifyProfileReturn(h,identity("TEST001"),ORIGIN,PROFILE,12),"same UID fresh return");
        check(nativeAutoSummary(h)!=null,"summary only after proof");
        check(nativeAutoSaveIdentityMatches(h,identity("TEST001"),ORIGIN,12),"fresh preflight");
        check(!nativeAutoSaveIdentityMatches(h,identity("OTHER002"),ORIGIN,12),"changed identity fails");
        check(!nativeAutoSaveIdentityMatches(h,identity("TEST001"),ORIGIN,12),"failed preflight cannot resurrect");nativeEndSectionSession(h);
        h=begin(root);
        check(nativeAutoSectionStage(h,"attendance",attendance(),ORIGIN,root,10)==5,"legacy API cannot process chain data");
        check(nativeAutoSectionStageAt(h,"attendance",attendance(),ORIGIN,PROFILE,root,10)==5,"legacy mixing invalidates chain");nativeEndSectionSession(h);
        h=begin(root);
        check(nativeAutoSectionStageAt(h,"attendance","{\"ok\":false,\"error\":\"wrong_section\"}",ORIGIN,PROFILE,root,10)==3,"prepare link terminal test");
        check(nativeSectionLinkAt(h,"attendance","{\"ok\":false,\"error\":\"section_unavailable\"}",ORIGIN,PROFILE,root,10)==null,"ordinary absent link stays null");
        String wrongLink=link.replace("\"identityStatus\":\"not-visible\"", "\"identityStatus\":\"observed-unqualified\",\"observedUid\":\"OTHER002\"");
        check("!account-boundary".equals(nativeSectionLinkAt(h,"attendance",wrongLink,ORIGIN,PROFILE,root,10)),"wrong observed UID gives terminal signal not absent link");
        check("!account-boundary".equals(nativeSectionLinkAt(h,"attendance",link,ORIGIN,PROFILE,root,10)),"corrected replay stays terminal");
        nativeEndSectionSession(h);
        check("!account-boundary".equals(nativeSectionLinkAt(h,"attendance",link,ORIGIN,PROFILE,root,10)),"closed session gives terminal signal");
        h=nativeNewSectionSession();
        check("!account-boundary".equals(nativeSectionLinkAt(h,"attendance",link,ORIGIN,PROFILE,root,10)),"missing chain gives terminal signal");
        nativeEndSectionSession(h);
        h=begin(root);
        check("!account-boundary".equals(nativeSectionLinkAt(h,"attendance",null,ORIGIN,PROFILE,root,10)),"malformed JNI input gives terminal signal");
        check(nativeAutoSummary(h)==null,"malformed link input invalidates session");nativeEndSectionSession(h);
        check(new java.io.File(root).list().length==0,"all route/stage/proof calls created no account or DB");
        System.out.println("Profile-chain production JNI: "+passed+" synthetic assertions passed; no live Android/CUIMS proof.");
    }
}
