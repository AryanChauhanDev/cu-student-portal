use super::*;
use serde_json::{json, Value};
use std::{os::unix::fs::DirBuilderExt, path::PathBuf};
const ORIGIN: &str = "https://students.cuchd.in";
const UID: &str = "TEST001";
const ANCHOR: &str = "/frmStudentProfile.aspx";
struct Root(PathBuf);
impl Root {
    fn new()->Self {
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
        let path=std::env::temp_dir().join(format!("cu-profile-chain-{}-{}",std::process::id(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
        std::fs::DirBuilder::new().mode(0o700).create(&path).unwrap(); Self(path)
    }
    fn empty(&self) {assert!(std::fs::read_dir(&self.0).unwrap().next().is_none(),"no pre-proof writes");}
}
impl Drop for Root {fn drop(&mut self) {let _=std::fs::remove_dir_all(&self.0);}}
fn identity(uid:&str)->String {json!({"ok":true,"origin":ORIGIN,"studentUid":uid}).to_string()}
fn positive(section: Section) -> Value {
    let (headers, rows) = match section {
        Section::Profile => (vec![], vec![]),
        Section::Attendance => (
            vec!["Subject", "Present", "Total"],
            vec!["Synthetic Physics", "3", "4"],
        ),
        Section::Timetable => (
            vec!["Subject", "Day", "Start Time", "End Time"],
            vec!["Synthetic Physics", "Monday", "09:00", "09:45"],
        ),
        Section::Marks => (
            vec!["Subject", "Marks Obtained", "Max Marks", "Exam Name"],
            vec!["Synthetic Physics", "0", "8", "Synthetic Quiz"],
        ),
        Section::Syllabus => (
            vec!["Topic", "Details"],
            vec!["Sample Unit", "Example Diagram"],
        ),
        Section::Result => (
            vec!["Subject", "Semester", "Grade", "Credits"],
            vec!["Synthetic Physics", "2", "B", "3"],
        ),
        Section::DateSheet => (
            vec!["Subject", "Exam Date", "Room"],
            vec!["Synthetic Physics", "2027-01-23", "A-2"],
        ),
        Section::Notices => (
            vec!["Notice Title", "Posted Date"],
            vec!["Synthetic Notice", "2027-01-23"],
        ),
        Section::Messages => (
            vec!["Subject", "Message"],
            vec!["Synthetic Message", "Example Body"],
        ),
        Section::Fees => (
            vec!["Fee Type", "Paid Amount"],
            vec!["Synthetic Receipt", "0"],
        ),
        Section::Leaves => (
            vec!["Leave Type", "Status"],
            vec!["Synthetic Leave", "Pending"],
        ),
        Section::HostelMess => (
            vec!["Hostel", "Details"],
            vec!["Synthetic Hostel", "Example Schedule"],
        ),
    };
    json!({"ok":true,"origin":ORIGIN,"studentUid":"TEST001","section":section.capture_key(),
        "selectedSemester":null,"officialCgpa":if section==Section::Result {Some("0.00")} else {None},
        "profile":if section==Section::Profile {
            json!([["Student Name","Synthetic Student"],["Programme Name","Synthetic Course"],["Class Section","A"]])
        } else {json!([])},
        "tables":if section==Section::Profile {json!([])} else {json!([{"headers":headers,"rows":[rows]}])},
        "truncated":false,"rejectedRows":0})
}

fn provisional(section:Section)->String {
    let mut wire=positive(section);
    let map=wire.as_object_mut().unwrap();map.remove("studentUid");
    map.insert("identityStatus".into(),json!("not-visible"));wire.to_string()
}
fn route(section:Section)->&'static str {
    match section {
        Section::Profile=>ANCHOR,Section::Attendance=>"/Attendance.aspx",Section::Timetable=>"/TimeTable.aspx",
        Section::Marks=>"/Marks.aspx",Section::Syllabus=>"/Syllabus.aspx",Section::Result=>"/Result.aspx",
        Section::DateSheet=>"/DateSheet.aspx",Section::Notices=>"/Notices.aspx",Section::Messages=>"/Messages.aspx",
        Section::Fees=>"/FeeDetails.aspx",Section::Leaves=>"/LeaveStatus.aspx",Section::HostelMess=>"/Hostel.aspx",
    }
}
fn link(section:Section)->String {
    json!({"ok":true,"origin":ORIGIN,"identityStatus":"not-visible","section":section.capture_key(),"route":route(section)}).to_string()
}
fn started(root:&Root, now:Instant)->ProfileChain {
    let mut chain=ProfileChain::begin(ORIGIN,&identity(UID),&root.0,ANCHOR,10,now).unwrap();
    assert_eq!(chain.stage(Section::Profile,&positive(Section::Profile).to_string(),ORIGIN,ANCHOR,10,now),AutoRead::Ready);
    root.empty();chain
}
fn all_pending(root:&Root,now:Instant)->(ProfileChain,String,u64) {
    let mut chain=started(root,now);let mut path=ANCHOR.to_string();let mut epoch=10;
    for section in Section::ALL.into_iter().skip(1) {
        assert_eq!(chain.stage(section,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,&path,epoch,now),AutoRead::NeedLink);
        assert_eq!(chain.link(section,&link(section),ORIGIN,&path,epoch,now),Some(route(section).into()));
        path=route(section).into();epoch+=1;
        assert_eq!(chain.stage(section,&provisional(section),ORIGIN,&path,epoch,now),AutoRead::Ready,"{}",section.label());
        root.empty();
    }
    assert_eq!(chain.positive.len(),1);assert_eq!(chain.pending.len(),11);
    (chain,path,epoch)
}
#[test]
fn profile_chain_full_twelve_section_commit_requires_final_profile_then_reopens_sqlite() {
    let root=Root::new();let now=Instant::now();let (mut chain,path,epoch)=all_pending(&root,now);
    assert!(chain.summary(now).is_err());assert!(!chain.returned);
    assert_eq!(chain.return_path(ORIGIN,&path,epoch,now),Some(ANCHOR.into()));
    root.empty();
    assert!(chain.verify_return(&identity(UID),ORIGIN,ANCHOR,epoch+1,now));
    root.empty();assert_eq!(chain.pending.len(),11); // not promoted by a read-only proof
    let summary=chain.summary(now).unwrap();assert_eq!(summary.len(),12);assert!(summary.iter().all(|g|g.collected));
    assert!(chain.can_confirm(&identity(UID),ORIGIN,epoch+1,now));
    let receipt=chain.confirm(&identity(UID),ORIGIN,epoch+1,&root.0,1000,now).unwrap();
    assert_eq!(receipt.groups.len(),12);assert!(receipt.groups.iter().all(|(_,r)|r.as_ref().is_some_and(|r|r.saved>0||r.cgpa_saved)));
    let alias=crate::account_alias::existing_binding(&root.0,UID).unwrap().unwrap();
    let reopened=cu_store::ScopedStore::open_cuims_read_only(&root.0,alias).unwrap();
    let attendance=reopened.summaries(alias).unwrap();assert_eq!(attendance.len(),1);
    assert_eq!((attendance[0].attended,attendance[0].total),(3,4));
    let other=[7;16];assert!(reopened.summaries(other).is_err());
    assert!(!chain.can_confirm(&identity(UID),ORIGIN,epoch+1,now));
    assert!(chain.confirm(&identity(UID),ORIGIN,epoch+1,&root.0,1001,now).is_err());
}
#[test]
fn profile_chain_cannot_save_before_final_profile_or_with_missing_changed_identity() {
    let now=Instant::now();
    for final_wire in [identity("OTHER002"),r#"{"ok":false,"error":"missing_student_uid"}"#.into(),
        r#"{"ok":false,"error":"ambiguous_student_uid"}"#.into(),r#"{"ok":false,"error":"sign_in"}"#.into(),
        identity(UID).replace(ORIGIN,"https://uims.cuchd.in")] {
        let root=Root::new();let (mut chain,path,epoch)=all_pending(&root,now);
        assert_eq!(chain.return_path(ORIGIN,&path,epoch,now),Some(ANCHOR.into()));
        assert!(!chain.verify_return(&final_wire,ORIGIN,ANCHOR,epoch+1,now));
        assert!(chain.summary(now).is_err());assert_eq!(chain.pending.len(),0);
        assert!(!chain.verify_return(&identity(UID),ORIGIN,ANCHOR,epoch+1,now));
        assert!(chain.confirm(&identity(UID),ORIGIN,epoch+1,&root.0,1000,now).is_err());root.empty();
    }
    let root=Root::new();let (mut chain,_,epoch)=all_pending(&root,now);
    assert!(chain.confirm(&identity(UID),ORIGIN,epoch,&root.0,1000,now).is_err());root.empty();
}
#[test]
fn profile_chain_denies_stale_unplanned_foreign_and_replayed_navigation() {
    let now=Instant::now();
    for (path,epoch,origin) in [("/Marks.aspx",11,ORIGIN),("/Attendance.aspx",10,ORIGIN),
        ("/Attendance.aspx",11,"https://uims.cuchd.in"),("/Attendance.aspx?x=1",11,ORIGIN)] {
        let root=Root::new();let mut chain=started(&root,now);
        assert_eq!(chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now),AutoRead::NeedLink);
        assert!(chain.link(Section::Attendance,&link(Section::Attendance),ORIGIN,ANCHOR,10,now).is_some());
        assert_eq!(chain.stage(Section::Attendance,&provisional(Section::Attendance),origin,path,epoch,now),AutoRead::WrongAccount);
        assert!(chain.pending.is_empty());assert!(!chain.alive);root.empty();
    }
    let root=Root::new();let mut chain=started(&root,now);
    assert_eq!(chain.stage(Section::Attendance,&provisional(Section::Attendance),ORIGIN,"/Attendance.aspx",11,now),AutoRead::WrongAccount);
    root.empty();
}
#[test]
fn profile_chain_explicit_conflicts_and_malformed_mixed_identity_discard_pending() {
    let now=Instant::now();
    for raw in [positive(Section::Attendance).to_string().replace(UID,"OTHER002"),
        r#"{"ok":false,"error":"ambiguous_student_uid"}"#.into(),r#"{"ok":false,"error":"sign_in"}"#.into(),
        {let mut v:Value=serde_json::from_str(&provisional(Section::Attendance)).unwrap();v["studentUid"]=json!("OTHER002");v.to_string()}] {
        let root=Root::new();let mut chain=started(&root,now);
        chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now);
        chain.link(Section::Attendance,&link(Section::Attendance),ORIGIN,ANCHOR,10,now).unwrap();
        assert!(matches!(chain.stage(Section::Attendance,&raw,ORIGIN,route(Section::Attendance),11,now),AutoRead::WrongAccount|AutoRead::HumanStep));
        assert!(!chain.alive);assert!(chain.pending.is_empty());assert!(chain.positive.is_empty());root.empty();
    }
}
#[test]
fn profile_chain_requires_profile_anchor_positive_identity_and_expires() {
    let root=Root::new();let now=Instant::now();
    for path in ["/Login.aspx","/Marks.aspx","/Profile.aspx?x=1","//Profile.aspx"] {
        assert!(ProfileChain::begin(ORIGIN,&identity(UID),&root.0,path,1,now).is_none());
    }
    for raw in [r#"{"ok":false,"error":"missing_student_uid"}"#.into(),provisional(Section::Profile)] {
        assert!(ProfileChain::begin(ORIGIN,&raw,&root.0,ANCHOR,1,now).is_none());
    }
    assert!(ProfileChain::begin(ORIGIN,&identity(UID),&root.0,ANCHOR,0,now).is_none());root.empty();
    let mut chain=started(&root,now);
    assert_eq!(chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now+Duration::from_secs(301)),AutoRead::WrongAccount);
    root.empty();
}
#[test]
fn profile_chain_same_anchor_final_proof_allows_no_navigation_but_requires_fresh_result() {
    let root=Root::new();let now=Instant::now();let mut chain=started(&root,now);
    for section in Section::ALL.into_iter().skip(1) {
        assert_eq!(chain.stage(section,r#"{"ok":false,"error":"section_unavailable"}"#,ORIGIN,ANCHOR,10,now),AutoRead::Retry);
    }
    assert_eq!(chain.return_path(ORIGIN,ANCHOR,10,now),Some(ANCHOR.into()));
    assert!(chain.verify_return(&identity(UID),ORIGIN,ANCHOR,10,now));
    let groups=chain.summary(now).unwrap();assert_eq!(groups.iter().filter(|g|g.collected).count(),1);
    assert!(chain.can_confirm(&identity(UID),ORIGIN,10,now));
    root.empty();
}
#[test]
fn provisional_wire_cannot_enter_ordinary_capture_or_identity_or_link() {
    for section in Section::ALL.into_iter().skip(1) {
        let wire=provisional(section);
        assert!(seal_official_capture(section,ORIGIN,&wire).is_err());
        assert!(confirmed_visible_identity(ORIGIN,&wire).is_err());
        assert!(observed_link(section,ORIGIN,&link(section)).is_err());
    }
}

#[test]
fn profile_chain_failed_final_preflight_is_terminal_even_if_identity_later_matches() {
    let root=Root::new();let now=Instant::now();let (mut chain,path,epoch)=all_pending(&root,now);
    chain.return_path(ORIGIN,&path,epoch,now).unwrap();
    assert!(chain.verify_return(&identity(UID),ORIGIN,ANCHOR,epoch+1,now));
    chain.summary(now).unwrap();
    assert!(!chain.can_confirm(&identity("OTHER002"),ORIGIN,epoch+1,now));
    assert!(!chain.can_confirm(&identity(UID),ORIGIN,epoch+1,now));
    assert!(chain.pending.is_empty()&&chain.positive.is_empty());root.empty();
}

#[test]
fn profile_chain_account_change_after_pending_discards_every_section() {
    let root=Root::new();let now=Instant::now();let mut chain=started(&root,now);
    chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now);
    chain.link(Section::Attendance,&link(Section::Attendance),ORIGIN,ANCHOR,10,now).unwrap();
    assert_eq!(chain.stage(Section::Attendance,&provisional(Section::Attendance),ORIGIN,route(Section::Attendance),11,now),AutoRead::Ready);
    assert_eq!(chain.pending.len(),1);
    chain.stage(Section::Timetable,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,route(Section::Attendance),11,now);
    chain.link(Section::Timetable,&link(Section::Timetable),ORIGIN,route(Section::Attendance),11,now).unwrap();
    let other=positive(Section::Timetable).to_string().replace(UID,"OTHER002");
    assert_eq!(chain.stage(Section::Timetable,&other,ORIGIN,route(Section::Timetable),12,now),AutoRead::WrongAccount);
    assert!(chain.pending.is_empty()&&chain.positive.is_empty());root.empty();
}
#[test]
fn profile_chain_final_return_rejects_wrong_route_stale_epoch_and_root_switch() {
    let now=Instant::now();
    for (path,offset) in [("/MyProfile.aspx",1),(ANCHOR,0)] {
        let root=Root::new();let (mut chain,current,epoch)=all_pending(&root,now);
        chain.return_path(ORIGIN,&current,epoch,now).unwrap();
        assert!(!chain.verify_return(&identity(UID),ORIGIN,path,epoch+offset,now));
        assert!(!chain.verify_return(&identity(UID),ORIGIN,ANCHOR,epoch+1,now));root.empty();
    }
    let root=Root::new();let other=Root::new();let (mut chain,path,epoch)=all_pending(&root,now);
    chain.return_path(ORIGIN,&path,epoch,now).unwrap();
    assert!(chain.verify_return(&identity(UID),ORIGIN,ANCHOR,epoch+1,now));chain.summary(now).unwrap();
    assert!(chain.confirm(&identity(UID),ORIGIN,epoch+1,&other.0,1000,now).is_err());
    root.empty();other.empty();
}

fn unqualified(raw:&str,uid:&str)->String {
    let mut wire:Value=serde_json::from_str(raw).unwrap();
    wire["identityStatus"]=json!("observed-unqualified");wire["observedUid"]=json!(uid);wire.to_string()
}
#[test]
fn profile_chain_generic_observed_uid_only_constrains_existing_identity_and_stays_pending() {
    let root=Root::new();let now=Instant::now();let mut chain=started(&root,now);
    chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now);
    let generic_link=unqualified(&link(Section::Attendance),UID);
    assert_eq!(chain.link(Section::Attendance,&generic_link,ORIGIN,ANCHOR,10,now),Some(route(Section::Attendance).into()));
    let generic_capture=unqualified(&provisional(Section::Attendance),UID);
    assert_eq!(chain.stage(Section::Attendance,&generic_capture,ORIGIN,route(Section::Attendance),11,now),AutoRead::Ready);
    assert_eq!(chain.pending.len(),1);assert!(!chain.returned);root.empty();
    assert!(seal_official_capture(Section::Attendance,ORIGIN,&generic_capture).is_err());
    assert!(confirmed_visible_identity(ORIGIN,&generic_capture).is_err());
    assert!(observed_link(Section::Attendance,ORIGIN,&generic_link).is_err());
}
#[test]
fn profile_chain_unqualified_foreign_malformed_or_mixed_uid_is_terminal() {
    let now=Instant::now();
    for uid in ["OTHER002","test001","not-a-uid",""] {
        let root=Root::new();let mut chain=started(&root,now);
        chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now);
        assert!(chain.link(Section::Attendance,&unqualified(&link(Section::Attendance),uid),ORIGIN,ANCHOR,10,now).is_none());
        assert!(!chain.alive);root.empty();
    }
    for bad in [
        unqualified(&provisional(Section::Attendance),"OTHER002"),
        {let mut v:Value=serde_json::from_str(&provisional(Section::Attendance)).unwrap();v["observedUid"]=json!(UID);v.to_string()},
        {let mut v:Value=serde_json::from_str(&provisional(Section::Attendance)).unwrap();v["observedUid"]=Value::Null;v.to_string()},
        {let mut v:Value=serde_json::from_str(&provisional(Section::Attendance)).unwrap();v["identityStatus"]=json!("observed-unqualified");v.to_string()},
    ] {
        let root=Root::new();let mut chain=started(&root,now);
        chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now);
        chain.link(Section::Attendance,&link(Section::Attendance),ORIGIN,ANCHOR,10,now).unwrap();
        assert_eq!(chain.stage(Section::Attendance,&bad,ORIGIN,route(Section::Attendance),11,now),AutoRead::WrongAccount);
        assert!(!chain.alive);root.empty();
    }
}

#[test]
fn profile_chain_link_terminal_outcome_is_not_an_absent_optional_link() {
    let root=Root::new();let now=Instant::now();let mut chain=started(&root,now);
    chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now);
    assert!(matches!(chain.link_outcome(Section::Attendance,r#"{"ok":false,"error":"section_unavailable"}"#,ORIGIN,ANCHOR,10,now),LinkOutcome::Unavailable));
    assert!(chain.alive);
    let wrong=unqualified(&link(Section::Attendance),"OTHER002");
    assert!(matches!(chain.link_outcome(Section::Attendance,&wrong,ORIGIN,ANCHOR,10,now),LinkOutcome::AccountBoundary));
    assert!(matches!(chain.link_outcome(Section::Attendance,&link(Section::Attendance),ORIGIN,ANCHOR,10,now),LinkOutcome::AccountBoundary));
    assert!(chain.positive.is_empty()&&chain.pending.is_empty());root.empty();
    assert!(!LINK_ACCOUNT_BOUNDARY.starts_with('/'));
}
#[test]
fn profile_chain_link_outcome_preserves_valid_get_and_signin_stale_boundaries() {
    let now=Instant::now();
    let root=Root::new();let mut chain=started(&root,now);
    chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now);
    assert!(matches!(chain.link_outcome(Section::Attendance,&link(Section::Attendance),ORIGIN,ANCHOR,10,now),LinkOutcome::Path(ref path) if path==route(Section::Attendance)));
    root.empty();
    for (wire,epoch) in [(r#"{"ok":false,"error":"sign_in"}"#.to_owned(),10),(link(Section::Attendance),9)] {
        let root=Root::new();let mut chain=started(&root,now);
        chain.stage(Section::Attendance,r#"{"ok":false,"error":"wrong_section"}"#,ORIGIN,ANCHOR,10,now);
        assert!(matches!(chain.link_outcome(Section::Attendance,&wire,ORIGIN,ANCHOR,epoch,now),LinkOutcome::AccountBoundary));root.empty();
    }
}
