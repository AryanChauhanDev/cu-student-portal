use cu_portal::{
    account_alias::existing_binding,
    section_review::{Error, SectionReviewSession},
    sync::Section,
};
use cu_store::{ScopedStore, SectionObservation, StoreSection};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
const ORIGIN: &str = "https://students.cuchd.in";
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(1);
        let p = std::env::temp_dir().join(format!(
            "cu-typed-section-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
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
fn all_twelve_are_explicitly_confirmed_and_reopened() {
    let f = Fixture::new();
    let now = Instant::now();
    let mut s = SectionReviewSession::default();
    for (i, section) in Section::ALL.into_iter().enumerate() {
        let raw = fixture(section).to_string();
        let g = i as u64 + 1;
        let r = s.begin(section, ORIGIN, g, &raw, now).unwrap();
        assert_eq!(r.lines.len(), 1, "{section:?}");
        assert!(r.lines.iter().flatten().all(|t| !t.contains("TEST001")));
        if i == 0 {
            assert!(std::fs::read_dir(&f.0).unwrap().next().is_none())
        };
        let wrapped = serde_json::to_string(&raw).unwrap();
        let receipt = s
            .confirm(section, ORIGIN, g, &wrapped, &f.0, 100 + g as i64, now)
            .unwrap();
        assert_eq!((receipt.saved, receipt.offered), (1, 1), "{section:?}");
        assert_eq!(receipt.cgpa_saved, section == Section::Result);
        assert_eq!(
            s.confirm(section, ORIGIN, g, &wrapped, &f.0, 200, now),
            Err(Error::Stale)
        );
    }
    let b = existing_binding(&f.0, "TEST001").unwrap().unwrap();
    let db = ScopedStore::open_cuims_read_only(&f.0, b).unwrap();
    assert_eq!(db.summaries(b).unwrap()[0].attended, 3);
    for sec in [
        StoreSection::Attendance,
        StoreSection::Timetable,
        StoreSection::Marks,
        StoreSection::Result,
        StoreSection::Syllabus,
        StoreSection::DateSheet,
        StoreSection::Notices,
        StoreSection::Messages,
        StoreSection::Fees,
        StoreSection::Leaves,
        StoreSection::HostelMess,
    ] {
        assert!(
            matches!(
                db.section_observation(b, sec).unwrap(),
                SectionObservation::Saved { .. }
            ),
            "{sec:?}"
        );
    }
    let profile = db.cuims_profile(b).unwrap();
    assert_eq!(profile.student_name.unwrap().value, "Synthetic Student");
    assert_eq!(db.cuims_cgpa(b).unwrap(), Some((0.0, 106)));
    assert!(ScopedStore::open_existing_read_only(&f.0, b).is_err());

}
#[test]
fn no_binding_or_record_for_changed_evidence_expiry_cancel_or_account() {
    let f = Fixture::new();
    let now = Instant::now();
    for i in 0..6 {
        let mut s = SectionReviewSession::default();
        let mut value = fixture(Section::Attendance);
        s.begin(Section::Attendance, ORIGIN, 5, &value.to_string(), now)
            .unwrap();
        let (mut g, mut origin, mut when) = (5, ORIGIN, now);
        match i {
            0 => value["studentUid"] = json!("OTHER999"),
            1 => value["tables"][0]["rows"][0][1] = json!("1"),
            2 => g += 1,
            3 => origin = "https://uims.cuchd.in",
            4 => when = now + Duration::from_secs(120),
            _ => s.invalidate(),
        };
        assert_eq!(
            s.confirm(
                Section::Attendance,
                origin,
                g,
                &value.to_string(),
                &f.0,
                1000,
                when
            ),
            Err(Error::Stale)
        );
        assert!(std::fs::read_dir(&f.0).unwrap().next().is_none());
    }
}

#[test]
fn autosync_withholds_all_writes_until_fresh_identity_and_confirmation() {
    use cu_portal::auto_sections::{AutoRead, AutoSections};
    let f = Fixture::new();
    let now = Instant::now();
    let mut a = AutoSections::default();
    let identity = json!({"ok":true,"studentUid":"TEST001","origin":ORIGIN}).to_string();
    let stage = |a: &mut AutoSections| {
        assert!(a.begin(ORIGIN, now));
        for (i, k) in Section::ALL.into_iter().enumerate() {
            assert_eq!(
                a.stage(k, &fixture(k).to_string(), ORIGIN, i as u64 + 1, now),
                AutoRead::Ready
            )
        }
    };
    stage(&mut a);
    assert!(a.confirm(&identity, ORIGIN, 12, &f.0, 1, now).is_err());
    stage(&mut a);
    assert_eq!(
        a.summary(now)
            .unwrap()
            .iter()
            .filter(|g| g.collected)
            .count(),
        12
    );
    assert!(a
        .confirm(
            &identity.replace("TEST001", "OTHER100"),
            ORIGIN,
            12,
            &f.0,
            1,
            now
        )
        .is_err());
    assert!(std::fs::read_dir(&f.0).unwrap().next().is_none());
    stage(&mut a);
    a.summary(now).unwrap();
    assert!(a.confirm(&identity, ORIGIN, 11, &f.0, 1, now).is_err());
    stage(&mut a);
    a.summary(now).unwrap();
    assert!(a
        .confirm(
            &identity,
            ORIGIN,
            12,
            &f.0,
            1,
            now + Duration::from_secs(300)
        )
        .is_err());
    assert!(std::fs::read_dir(&f.0).unwrap().next().is_none());
    stage(&mut a);
    a.summary(now).unwrap();
    let r = a.confirm(&identity, ORIGIN, 12, &f.0, 501, now).unwrap();
    assert_eq!(
        r.groups
            .iter()
            .filter(|(_, r)| r.as_ref().is_some_and(|r| r.saved == 1))
            .count(),
        12
    );
    assert!(a.confirm(&identity, ORIGIN, 12, &f.0, 502, now).is_err());
    let b = existing_binding(&f.0, "TEST001").unwrap().unwrap();
    assert_eq!(
        ScopedStore::open_cuims_read_only(&f.0, b)
            .unwrap()
            .summaries(b)
            .unwrap()[0]
            .attended,
        3
    );
}
#[test]
fn auto_missing_is_not_an_empty_save_and_unexpected_accounts_cancel() {
    use cu_portal::auto_sections::{AutoRead, AutoSections};
    let f = Fixture::new();
    let now = Instant::now();
    let mut a = AutoSections::default();
    assert!(a.begin(ORIGIN, now));
    assert_eq!(
        a.stage(
            Section::Profile,
            &fixture(Section::Profile).to_string(),
            ORIGIN,
            1,
            now
        ),
        AutoRead::Ready
    );
    assert_eq!(
        a.stage(
            Section::Attendance,
            &fixture(Section::Attendance)
                .to_string()
                .replace("TEST001", "OTHER100"),
            ORIGIN,
            1,
            now
        ),
        AutoRead::WrongAccount
    );
    assert!(a.summary(now).is_err());
    assert!(a.begin(ORIGIN, now));
    for k in Section::ALL {
        let raw = if k == Section::Attendance {
            String::new()
        } else {
            fixture(k).to_string()
        };
        let status = a.stage(k, &raw, ORIGIN, 1, now);
        assert_eq!(
            status,
            if k == Section::Attendance {
                AutoRead::Unavailable
            } else {
                AutoRead::Ready
            }
        );
    }
    let summary = a.summary(now).unwrap();
    assert_eq!(summary.iter().filter(|g| !g.collected).count(), 1);
    let identity = json!({"ok":true,"studentUid":"TEST001","origin":ORIGIN}).to_string();
    let r = a.confirm(&identity, ORIGIN, 1, &f.0, 200, now).unwrap();
    assert_eq!(r.groups.iter().filter(|(_, r)| r.is_some()).count(), 11);
    let b = existing_binding(&f.0, "TEST001").unwrap().unwrap();
    assert_eq!(
        ScopedStore::open_cuims_read_only(&f.0, b)
            .unwrap()
            .section_observation(b, StoreSection::Attendance)
            .unwrap(),
        SectionObservation::Never
    );
}

#[test]
fn same_named_assessments_keep_their_visible_ids_and_semesters_across_reopen_and_correction() {
    let f = Fixture::new();
    let now = Instant::now();
    let raw = |term: &str, rows: &[(&str, &str, &str)]| {
        let mut v = fixture(Section::Marks);
        v["selectedSemester"] = json!(term);
        v["tables"] = json!([{"headers":["Subject","Course Code","Exam Name","Exam ID","Marks Obtained","Max Marks"],
            "rows":rows.iter().map(|(exam,id,score)|vec!["Synthetic Physics","P101",*exam,*id,*score,"10"]).collect::<Vec<_>>()}]);
        v.to_string()
    };
    let mut session = SectionReviewSession::default();
    for (epoch, term, entries) in [
        (1, "1", vec![("Quiz", "7", "0"), ("Quiz", "8", "9")]),
        (2, "2", vec![("Quiz", "7", "2")]),
        (3, "1", vec![("Quiz revised", "7", "6")]),
    ] {
        let text = raw(term, &entries);
        let review = session
            .begin(Section::Marks, ORIGIN, epoch, &text, now)
            .unwrap();
        assert_eq!(review.lines.len(), entries.len());
        assert!(review
            .lines
            .iter()
            .all(|l| l.iter().any(|field| field.contains("Assessment ID"))));
        let receipt = session
            .confirm(
                Section::Marks,
                ORIGIN,
                epoch,
                &text,
                &f.0,
                100 + epoch as i64,
                now,
            )
            .unwrap();
        assert_eq!(receipt.saved, entries.len());
    }
    let alias = existing_binding(&f.0, "TEST001").unwrap().unwrap();
    let db = ScopedStore::open_cuims_read_only(&f.0, alias).unwrap();
    let marks = db.marks(alias).unwrap();
    assert_eq!(marks.len(), 3);
    let score = |n: &str| {
        marks
            .iter()
            .find(|r| r.assessment == n)
            .and_then(|r| r.earned)
    };
    assert_eq!(score("Quiz revised · Semester 1 · Assessment 7"), Some(6.));
    assert_eq!(score("Quiz · Semester 1 · Assessment 8"), Some(9.));
    assert_eq!(score("Quiz · Semester 2 · Assessment 7"), Some(2.));
    assert!(marks.iter().all(|m| m.kind == "Exam" && m.date.is_empty()));
}

#[test]
fn weaker_unscoped_mark_cannot_overwrite_or_double_count_a_scoped_observation() {
    let f = Fixture::new();
    let now = Instant::now();
    let mut s = SectionReviewSession::default();
    let mut v = fixture(Section::Marks);
    v["selectedSemester"] = json!("1");
    let raw = v.to_string();
    s.begin(Section::Marks, ORIGIN, 1, &raw, now).unwrap();
    assert_eq!(
        s.confirm(Section::Marks, ORIGIN, 1, &raw, &f.0, 30, now)
            .unwrap()
            .saved,
        1
    );
    v["selectedSemester"] = Value::Null;
    v["tables"][0]["rows"][0][1] = json!("4");
    let weaker = v.to_string();
    s.begin(Section::Marks, ORIGIN, 2, &weaker, now).unwrap();
    assert!(matches!(
        s.confirm(Section::Marks, ORIGIN, 2, &weaker, &f.0, 31, now),
        Err(Error::NotSaved)
    ));
    let a = existing_binding(&f.0, "TEST001").unwrap().unwrap();
    let store = ScopedStore::open_cuims_read_only(&f.0, a).unwrap();
    let rows = store.marks(a).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].earned, Some(0.));
    assert_eq!(
        store.section_observation(a, StoreSection::Marks).unwrap(),
        SectionObservation::Saved {
            at: 30,
            rows: Some(1)
        }
    );
}


#[test]
fn no_empty_or_untyped_sections_are_offered_as_success() {
    let f = Fixture::new();
    let now = Instant::now();
    let mut review = SectionReviewSession::default();
    for (i, section) in Section::ALL.into_iter().enumerate() {
        let mut payload = fixture(section);
        payload["tables"] = json!([]);
        payload["profile"] = json!([]);
        payload["officialCgpa"] = Value::Null;
        assert!(matches!(
            review.begin(section, ORIGIN, i as u64 + 1, &payload.to_string(), now),
            Err(Error::Unavailable)
        ));
    }
    assert!(std::fs::read_dir(&f.0).unwrap().next().is_none());
}
