use super::*;
use crate::sync::{Advance, Coordinator, Mode, OfficialStore, Outcome, StudentScope, VisibleRow};
use serde_json::{json, Value};

const ORIGIN: &str = "https://students.cuchd.in";
fn scope() -> StudentScope {
    StudentScope::from_local_binding([1; 16]).unwrap()
}
fn context(document: u64) -> Context {
    Context::new(ORIGIN, ORIGIN, scope(), document).unwrap()
}
fn fixture(section: Section) -> Value {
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

#[test]
fn strict_wire_is_typed_for_each_section_and_keeps_official_cgpa_separate() {
    for section in Section::ALL {
        let payload = fixture(section).to_string();
        let exact_android_outer = serde_json::to_string(&payload).unwrap();
        let result =
            capture_from_wire(context(1), section, ORIGIN, "test001", &exact_android_outer)
                .unwrap();
        assert!(
            matches!(result.capture, Capture::Rows { rows, .. } if rows.len()==1 && rows[0].record.section()==section)
        );
        assert_eq!(
            result.official_cgpa,
            (section == Section::Result).then_some(0.0)
        );
    }
}
#[test]
fn strict_wire_refuses_unknown_fields_headers_and_account_scope() {
    let mut row = fixture(Section::Marks);
    row["tables"][0]["headers"][0] = json!("Credential");
    assert!(matches!(
        capture_from_wire(
            context(1),
            Section::Marks,
            ORIGIN,
            "TEST001",
            &row.to_string()
        ),
        Err(WireError::Malformed)
    ));
    row = fixture(Section::Marks);
    row["unexpectedField"] = json!("not read");
    assert!(matches!(
        capture_from_wire(
            context(1),
            Section::Marks,
            ORIGIN,
            "TEST001",
            &row.to_string()
        ),
        Err(WireError::Malformed)
    ));
    assert!(matches!(
        capture_from_wire(
            context(1),
            Section::Result,
            ORIGIN,
            "TEST001",
            &fixture(Section::Marks).to_string()
        ),
        Err(WireError::WrongSection)
    ));
    assert!(matches!(
        capture_from_wire(
            context(1),
            Section::Marks,
            ORIGIN,
            "TEST002",
            &fixture(Section::Marks).to_string()
        ),
        Err(WireError::WrongAccount)
    ));
    assert!(matches!(
        capture_from_wire(
            context(1),
            Section::Marks,
            "https://uims.cuchd.in",
            "TEST001",
            &fixture(Section::Marks).to_string()
        ),
        Err(WireError::WrongOrigin)
    ));
}
#[test]
fn nav_targets_are_only_known_same_origin_academic_get_paths() {
    let base = json!({"ok":true,"origin":ORIGIN,"studentUid":"TEST001","section":"marks","route":"/student/academics/InternalMarks.aspx"});
    assert_eq!(
        academic_get_path(
            context(1),
            Section::Marks,
            ORIGIN,
            "TEST001",
            &base.to_string()
        )
        .unwrap(),
        "/student/academics/InternalMarks.aspx"
    );
    for bad in [
        "//not-portal.invalid/marks",
        "/student/marks?submit=yes",
        "/student/marks#apply",
        "/portal/%2e%2e/marks",
        "/student/./marks",
        "/student/marks.exe",
        "/student/delete-marks",
        "javascript:void(0)",
        "/student/login/marks",
        "/student/fees",
        "/student//marks",
    ] {
        let mut reply = base.clone();
        reply["route"] = json!(bad);
        assert_eq!(
            academic_get_path(
                context(1),
                Section::Marks,
                ORIGIN,
                "TEST001",
                &reply.to_string()
            ),
            Err(WireError::Unavailable),
            "{bad}"
        );
    }
}
#[derive(Default)]
struct Store(Vec<Section>);
impl OfficialStore for Store {
    type Error = ();
    fn commit_visible(
        &mut self,
        account: StudentScope,
        section: Section,
        rows: &[VisibleRow],
    ) -> Result<BTreeSet<String>, Self::Error> {
        assert!(account == scope());
        self.0.push(section);
        Ok(rows.iter().map(|r| r.key.clone()).collect())
    }
}
#[test]
fn epoch_bound_wire_drives_all_twelve_steps_before_confirmed_receipts() {
    let mut coordinator = Coordinator::new(scope(), Mode::AutoSync);
    let mut store = Store::default();
    for (i, section) in Section::ALL.into_iter().enumerate() {
        let page = context(i as u64 + 1);
        let request = coordinator.request(page).unwrap();
        assert_eq!(request.section(), section);
        let (advance, _) = coordinator
            .receive_official_wire(
                request,
                page,
                ORIGIN,
                "TEST001",
                &fixture(section).to_string(),
            )
            .unwrap();
        assert_eq!(
            advance,
            if i == 11 {
                Advance::ReadyToSave
            } else {
                Advance::NextSection
            }
        );
        assert!(matches!(
            coordinator.outcome(section),
            Some(Outcome::WaitingForSave { rows: 1, .. })
        ));
        assert!(store.0.is_empty());
    }
    coordinator.commit(context(12), &mut store).unwrap();
    assert_eq!(store.0.len(), 12);
    assert!(Section::ALL
        .into_iter()
        .all(|section| coordinator.outcome(section) == Some(Outcome::Saved { rows: 1 })));
    assert!(!coordinator.copyable_status().contains("TEST001"));
}
#[test]
fn verified_wrong_account_invalidates_all_held_autosync_rows() {
    let mut coordinator = Coordinator::new(scope(), Mode::AutoSync);
    let page = context(1);
    let request = coordinator.request(page).unwrap();
    let _ = coordinator
        .receive_official_wire(
            request,
            page,
            ORIGIN,
            "TEST001",
            &fixture(Section::Profile).to_string(),
        )
        .unwrap();
    let page = context(2);
    let request = coordinator.request(page).unwrap();
    let mut payload = fixture(Section::Attendance);
    payload["studentUid"] = json!("TEST002");
    assert_eq!(
        coordinator
            .receive_official_wire(request, page, ORIGIN, "TEST001", &payload.to_string())
            .unwrap()
            .0,
        Advance::Stopped
    );
    assert_eq!(
        coordinator.outcome(Section::Profile),
        Some(Outcome::AccountChanged)
    );
    let mut store = Store::default();
    assert!(coordinator.commit(page, &mut store).is_err());
    assert!(store.0.is_empty());
}

#[test]
fn sealed_request_exposes_uid_only_after_valid_shape_and_accepts_bounded_wrapping() {
    let payload = fixture(Section::Result);
    let raw = payload.to_string();
    let single = serde_json::to_string(&raw).unwrap();
    let double = serde_json::to_string(&single).unwrap();
    let recapture = seal_official_capture(Section::Result, ORIGIN, &double).unwrap();
    let initial = seal_official_capture(Section::Result, ORIGIN, &raw).unwrap();
    assert!(initial == recapture);
    assert_eq!(initial.observed_uid(), "TEST001");
    let triple = serde_json::to_string(&double).unwrap();
    assert!(matches!(
        seal_official_capture(Section::Result, ORIGIN, &triple),
        Err(WireError::Malformed)
    ));
    assert!(matches!(
        seal_official_capture(Section::Marks, ORIGIN, &raw),
        Err(WireError::WrongSection)
    ));
    assert!(matches!(
        seal_official_capture(Section::Result, "https://not-cuims.invalid", &raw),
        Err(WireError::WrongOrigin)
    ));
}

#[test]
fn sealed_recapture_rejects_changed_scope_rows_metadata_or_limit_flags() {
    let raw = fixture(Section::Result);
    let initial = seal_official_capture(Section::Result, ORIGIN, &raw.to_string()).unwrap();
    for (field, value) in [
        ("studentUid", json!("TEST002")),
        ("officialCgpa", json!("1.00")),
        ("selectedSemester", json!("2")),
        ("truncated", json!(true)),
        ("rejectedRows", json!(1)),
    ] {
        let mut changed = raw.clone();
        changed[field] = value;
        let changed = seal_official_capture(Section::Result, ORIGIN, &changed.to_string()).unwrap();
        assert!(changed != initial);
    }
    let mut plus = raw;
    plus["tables"][0]["rows"][0][2] = json!("A");
    assert!(seal_official_capture(Section::Result, ORIGIN, &plus.to_string()).unwrap() != initial);
}

#[test]
fn sealed_preview_is_typed_without_context_or_account_binding() {
    let sealed = seal_official_capture(
        Section::Attendance,
        ORIGIN,
        &fixture(Section::Attendance).to_string(),
    )
    .unwrap();
    assert_eq!(sealed.observed_uid(), "TEST001");
    assert!(
        matches!(sealed.preview().unwrap().capture, Capture::Rows { rows,rejected_rows:0, .. }
        if rows.len()==1 && matches!(rows[0].record, crate::sync::Record::Attendance {attended:3,held:4,..}))
    );
}

#[test]
fn final_identity_has_no_page_fields_and_requires_exact_observed_account_shape() {
    let raw = json!({"ok":true,"origin":ORIGIN,"studentUid":"TEST001"});
    let one = serde_json::to_string(&raw.to_string()).unwrap();
    let two = serde_json::to_string(&one).unwrap();
    assert_eq!(
        confirmed_visible_identity(ORIGIN, &two),
        Ok("TEST001".into())
    );
    let mut unknown = raw.clone();
    unknown["section"] = json!("result");
    assert_eq!(
        confirmed_visible_identity(ORIGIN, &unknown.to_string()),
        Err(WireError::Malformed)
    );
    unknown = raw.clone();
    unknown["studentUid"] = json!("Mentor");
    assert_eq!(
        confirmed_visible_identity(ORIGIN, &unknown.to_string()),
        Err(WireError::WrongAccount)
    );
    assert_eq!(
        confirmed_visible_identity("https://uims.cuchd.in", &raw.to_string()),
        Err(WireError::WrongOrigin)
    );
    assert_eq!(
        confirmed_visible_identity(ORIGIN, r#"{"ok":false,"error":"sign_in"}"#),
        Err(WireError::SignInRequired)
    );
}

#[test]
fn strict_visible_link_can_be_matched_to_current_account_without_any_prior_binding() {
    let raw=json!({"ok":true,"origin":ORIGIN,"studentUid":"TEST001","section":"marks","route":"/student/InternalMarks.aspx"}).to_string();
    assert_eq!(
        observed_link(Section::Marks, ORIGIN, &raw),
        Ok(("TEST001".into(), "/student/InternalMarks.aspx".into()))
    );
    assert_eq!(
        observed_link(Section::Result, ORIGIN, &raw),
        Err(WireError::WrongSection)
    );
    assert_eq!(
        academic_get_path(context(1), Section::Marks, ORIGIN, "OTHER002", &raw),
        Err(WireError::WrongAccount)
    );
}

#[test]
fn official_link_failures_remain_human_account_or_origin_blocks() {
    for (error, expected) in [
        ("sign_in", WireError::SignInRequired),
        ("missing_student_uid", WireError::WrongAccount),
        ("ambiguous_student_uid", WireError::WrongAccount),
        ("wrong_origin", WireError::WrongOrigin),
        ("not_main_frame", WireError::WrongOrigin),
        ("section_unavailable", WireError::Unavailable),
    ] {
        assert_eq!(
            observed_link(Section::Marks, ORIGIN, &json!({"ok":false,"error":error}).to_string()),
            Err(expected)
        );
    }
}
