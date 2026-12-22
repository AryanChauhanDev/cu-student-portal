//! Synthetic application-owned stores only; no actual account/profile or network.
use cu_store::{
    prepare_academic_backup, AcademicInput as Input, AttendanceInput,
    AttendanceMark, ConfirmedProfileScope, ManualKind, ManualRecord, ObservedProfile,
    OfficialProfile, PasteRow, ProfileSettings, RowVersion, ScopedPreferences, ScopedStore,
    SectionObservation, StoreSection as Section,
};
#[cfg(unix)]
use cu_store::AcademicClearPlan;
use rusqlite::Connection;
use std::{
    fs, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering},
};

const A: [u8; 16] = [14; 16];
const B: [u8; 16] = [15; 16];
const BACKUP: &str = r#"{"app":"cu-student-portal","version":1,"subjects":[{"name":"Synthetic spoofed source","code":"FIX-FALSE","credits":3,"baseAttended":2,"baseTotal":4,"source":"cuims-webview"}]}"#;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "cuims-authority-synthetic-{}-{}", std::process::id(),
            N.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn root(&self) -> &Path { &self.0 }
}
impl Drop for Fixture {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn key(b: [u8; 16]) -> String { b.iter().map(|n| format!("{n:02x}")).collect() }
fn mixed(root: &Path, b: [u8; 16]) -> PathBuf { root.join(format!("academic-{}.db", key(b))) }
fn verified(root: &Path, b: [u8; 16]) -> PathBuf { root.join(format!("cuims-{}.sqlite", key(b))) }
fn proof(b: [u8; 16]) -> ConfirmedProfileScope {
    ConfirmedProfileScope::from_verified_page("FIXTURE01", "FIXTURE01", |_| Some(b)).unwrap()
}
fn attendance<'a>(title: &'a str, code: &'a str, attended: i64, total: i64) -> AttendanceInput<'a> {
    AttendanceInput { name: title, code, attended, total }
}
fn profile() -> ObservedProfile {
    ObservedProfile {
        student_name: "Synthetic Verified Student".into(),
        mentor_name: "Synthetic Verified Mentor".into(),
        course: "Sample Programme".into(),
        section: "Sample Section".into(),
    }
}
fn record(kind: &str) -> ManualRecord {
    ManualRecord::Module {
        kind: kind.into(), title: "Synthetic manual record".into(),
        body: "Not CUIMS evidence".into(), date: "2026-01-03".into(),
        amount: None, paid: None, status: String::new(), extra: String::new(),
    }
}

#[test]
fn legacy_files_and_labels_never_become_authenticated_observations() {
    let f = Fixture::new();
    let r = f.root();
    let mut old = ScopedStore::open_private(r, A).unwrap();
    old.commit_attendance(A, &[("historical", attendance("Synthetic old tagged course", "OLD", 9, 10))], 10).unwrap();
    old.save_manual(A, None, &record("messages"), 11).unwrap();
    assert_eq!(old.merge_backup(A, BACKUP, "", 12).unwrap().added, 1);
    assert_eq!(old.summaries(A).unwrap().len(), 2);
    assert!(old.verify_cuims_scope(A).is_err());
    drop(old);
    let mut prefs = ScopedPreferences::open_private(r, A).unwrap();
    let p = ProfileSettings { name: "Synthetic local display".into(), ..Default::default() };
    prefs.save(A, 0, &p, 13).unwrap();
    prefs.merge_verified_profile(&proof(A), &profile(), 14).unwrap();
    prefs.merge_verified_cgpa(&proof(A), 9.5, 14).unwrap();
    drop(prefs);
    let old_rows = fs::read(mixed(r, A)).unwrap();
    let old_prefs = fs::read(r.join(format!("preferences-{}.sqlite", key(A)))).unwrap();
    let before_files = fs::read_dir(r).unwrap().count();
    let reader = ScopedStore::open_cuims_read_only(r, A).unwrap();
    reader.verify_cuims_scope(A).unwrap();
    assert_eq!(reader.cuims_profile(A).unwrap(), OfficialProfile::default());
    assert_eq!(reader.cuims_cgpa(A).unwrap(), None);
    assert!(reader.summaries(A).unwrap().is_empty());
    assert!(reader.module_items(A, "messages").unwrap().is_empty());
    assert!(reader.marks_roster(A).unwrap().is_empty());
    assert_eq!(reader.section_observation(A, Section::Attendance).unwrap(), SectionObservation::Never);
    assert!(!ScopedStore::validate_cuims_file_for_reset(r, A).unwrap());
    assert!(!verified(r, A).exists());
    assert_eq!(fs::read_dir(r).unwrap().count(), before_files);
    assert_eq!(fs::read(mixed(r, A)).unwrap(), old_rows);
    assert_eq!(fs::read(r.join(format!("preferences-{}.sqlite", key(A)))).unwrap(), old_prefs);

    // The same closed account key can carry a fresh, independent official
    // observation without merging the similarly named old course.
    let mut writer = ScopedStore::open_cuims_private(r, A).unwrap();
    writer.commit_attendance(A, &[("fresh", attendance("Synthetic old tagged course", "OLD", 0, 0))], 15).unwrap();
    let official = writer.summaries(A).unwrap();
    assert_eq!(official.len(), 1);
    assert_eq!((official[0].attended, official[0].total), (0, 0));
    assert_eq!(official[0].source, "cuims-webview");
    assert_eq!(fs::read(mixed(r, A)).unwrap(), old_rows);
}

#[test]
fn every_reviewed_section_reopens_with_missing_and_reported_zero_distinct() {
    let f = Fixture::new();
    let r = f.root();
    let mut store = ScopedStore::open_cuims_private(r, A).unwrap();
    assert_eq!(store.commit_attendance(A, &[("seen", attendance("Synthetic Verified Course", "FIX101", 0, 0))], 10).unwrap().len(), 1);
    store.commit_rows(A, Section::Timetable, &[("slot", Input::Slot {
        subject: "Synthetic Verified Course", code: "FIX101", day: 1, start: 540, end: 590,
        teacher: "", teacher_code: "", room: "Fixture room", group: "", kind: "Lab",
    })], 11).unwrap();
    store.commit_rows(A, Section::Timetable, &[("slot-two", Input::Slot {
        subject: "Synthetic Timetable Only", code: "FIX102", day: 1, start: 600, end: 650,
        teacher: "", teacher_code: "", room: "", group: "", kind: "",
    })], 12).unwrap();
    store.commit_rows(A, Section::Marks, &[("exam", Input::Mark {
        subject: "Synthetic Verified Course", code: "FIX101", exam: "Fixture assessment",
        earned: 0.0, maximum: 20.0, date: "",
    })], 13).unwrap();
    store.commit_rows(A, Section::Result, &[("result", Input::Result {
        subject: "Synthetic Verified Course", code: "FIX101", semester: 1,
        grade: Some("F"), points: Some(0.0), credits: None,
    })], 14).unwrap();
    store.commit_rows(A, Section::Fees, &[("fee", Input::Fee {
        title: "Fixture fee", body: "", date: "", amount: None, paid: Some(0.0), due: Some(0.0), status: "",
    })], 15).unwrap();
    let sections = [
        (Section::Syllabus, "syllabus"), (Section::DateSheet, "datesheet"),
        (Section::Notices, "notices"), (Section::Messages, "messages"),
        (Section::Leaves, "leaves"), (Section::HostelMess, "hostel"),
    ];
    for (i, (s, kind)) in sections.into_iter().enumerate() {
        store.commit_rows(A, s, &[(kind, Input::Module {
            title: "Synthetic portal item", body: "Observed sample details",
            date: "", amount: None, paid: None, status: "",
        })], 16 + i as i64).unwrap();
    }
    let receipt = store.merge_cuims_profile(&proof(A), &profile(), 22).unwrap();
    assert_eq!(receipt.fields, ["student_name", "mentor_name", "course", "section"]);
    store.merge_cuims_cgpa(&proof(A), 0.0, 23).unwrap();
    assert!(store.merge_cuims_cgpa(&proof(B), 9.0, 25).is_err());
    assert!(store.merge_cuims_profile(&proof(B), &ObservedProfile::default(), 25).is_err());
    drop(store);

    let disk = fs::read(verified(r, A)).unwrap();
    let reopened = ScopedStore::open_cuims_read_only(r, A).unwrap();
    assert!(ScopedStore::validate_cuims_file_for_reset(r, A).unwrap());
    let observed = reopened.cuims_profile(A).unwrap();
    assert_eq!(observed.student_name.unwrap().value, "Synthetic Verified Student");
    assert_eq!(observed.mentor_name.unwrap().value, "Synthetic Verified Mentor");
    assert_eq!(reopened.cuims_cgpa(A).unwrap(), Some((0.0, 23)));
    let subjects = reopened.summaries(A).unwrap();
    assert_eq!(subjects.len(), 2);
    assert!(subjects.iter().any(|s| s.code == "FIX101" && s.source == "cuims-webview"));
    assert!(subjects.iter().any(|s| s.code == "FIX102" && s.source == "portal-course-no-attendance"));
    assert!(subjects.iter().all(|s| (s.attended, s.total) == (0, 0)));
    for subject in &subjects {
        let info = reopened.subject_info(A, subject.id).unwrap().unwrap();
        assert_eq!((info.credits, info.leaves, info.target, info.teacher), (None, None, None, None));
    }
    assert!(reopened.local_attendance(A).unwrap().is_empty());
    let rows = reopened.timetable(A).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].room, "Fixture room");
    assert!(rows[0].teacher.is_empty());
    let marks = reopened.marks(A).unwrap();
    assert_eq!((marks[0].earned, marks[0].maximum), (Some(0.0), Some(20.0)));
    let results = reopened.results(A).unwrap();
    assert_eq!((results[0].points, results[0].credits), (Some(0.0), None));
    let fees = reopened.module_items(A, "fees").unwrap();
    assert_eq!((fees[0].amount, fees[0].paid, fees[0].reported_due_paise), (None, Some(0.0), Some(0)));
    assert_eq!(fees[0].current_fee_snapshot, None);
    for (s, kind) in sections {
        let rows = reopened.module_items(A, kind).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].date.is_empty() && rows[0].status.is_empty());
        assert_eq!((rows[0].amount, rows[0].paid), (None, None));
        assert!(matches!(reopened.section_observation(A, s).unwrap(), SectionObservation::Saved { rows: Some(1), .. }));
    }
    for section in [Section::Attendance, Section::Timetable, Section::Marks, Section::Result, Section::Fees] {
        assert!(matches!(reopened.section_observation(A, section).unwrap(), SectionObservation::Saved { rows: Some(1), .. }));
    }
    assert!(reopened.marks(B).is_err() && reopened.cuims_profile(B).is_err());
    assert!(ScopedStore::open_cuims_read_only(r, B).unwrap().summaries(B).unwrap().is_empty());
    assert!(!verified(r, B).exists() && !mixed(r, A).exists());
    assert_eq!(fs::read(verified(r, A)).unwrap(), disk);
}

#[test]
fn valid_manual_paste_and_labelled_backup_inputs_cannot_write_the_cuims_namespace() {
    let f = Fixture::new();
    let r = f.root();
    let mut store = ScopedStore::open_cuims_private(r, A).unwrap();
    let path = verified(r, A);
    let before = fs::read(&path).unwrap();
    assert!(store.save_manual(A, None, &record("notices"), 10).is_err());
    assert!(store.delete_manual(A, ManualKind::Module, RowVersion { id: 1, updated_at: 10 }).is_err());
    assert!(store.save_local_attendance(A, 1, "2026-01-04", AttendanceMark::Present, None, 12).is_err());
    let paste = PasteRow::Module {
        kind: "notices".into(), title: "Synthetic pasted item".into(), date: "2026-04-20".into(),
        details: "Never a synced notice".into(), amount: None, paid: None, due: None, status: "".into(),
    };
    assert!(store.merge_reviewed_paste(A, &[paste], 13).is_err());
    assert!(store.merge_backup(A, BACKUP, "", 14).is_err());
    let checked = prepare_academic_backup(BACKUP, "", true).unwrap();
    assert!(store.merge_prepared_backup(A, checked, 14).is_err());
    assert!(store.commit_rows(A, Section::Fees, &[("untyped", Input::Module {
        title: "Fixture legacy amount", body: "", date: "", amount: Some(0.0), paid: None, status: "",
    })], 15).is_err());
    assert_eq!(store.section_observation(A, Section::Fees).unwrap(), SectionObservation::Never);
    assert!(store.summaries(A).unwrap().is_empty());
    assert!(store.module_items(A, "notices").unwrap().is_empty());
    assert_eq!(fs::read(&path).unwrap(), before);
    let envelope = store.export_encrypted_backup(A, "only a synthetic phrase", 16).unwrap();
    assert!(envelope.contains("cuEncryptedV1"));
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[cfg(unix)]
fn private_copy(source: &Path, destination: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::copy(source, destination).unwrap();
    fs::set_permissions(destination, fs::Permissions::from_mode(0o600)).unwrap();
}

#[cfg(unix)]
#[test]
fn renaming_a_legacy_file_or_copying_another_owner_cannot_create_authority() {
    let f = Fixture::new();
    let r = f.root();
    let old = ScopedStore::open_private(r, A).unwrap();
    drop(old);
    private_copy(&mixed(r, A), &verified(r, A));
    let copied = fs::read(verified(r, A)).unwrap();
    assert!(ScopedStore::open_cuims_read_only(r, A).is_err());
    assert!(ScopedStore::open_cuims_private(r, A).is_err());
    assert!(ScopedStore::validate_cuims_file_for_reset(r, A).is_err());
    assert_eq!(fs::read(verified(r, A)).unwrap(), copied);
    fs::rename(verified(r, A), r.join("retained-mislabelled-fixture")).unwrap();
    let mut one = ScopedStore::open_cuims_private(r, A).unwrap();
    one.commit_attendance(A, &[("scoped", attendance("Synthetic first owner", "FIXA", 1, 3))], 20).unwrap();
    drop(one);
    private_copy(&verified(r, A), &verified(r, B));
    let copied = fs::read(verified(r, B)).unwrap();
    assert!(ScopedStore::open_cuims_read_only(r, B).is_err());
    assert!(ScopedStore::open_cuims_private(r, B).is_err());
    assert!(!ScopedStore::open_cuims_read_only(r, A).unwrap().summaries(A).unwrap().is_empty());
    assert_eq!(fs::read(verified(r, B)).unwrap(), copied);
}

#[test]
fn invalid_mixed_rows_in_this_namespace_fail_closed_without_mutation() {
    let f = Fixture::new();
    let r = f.root();
    let store = ScopedStore::open_cuims_private(r, A).unwrap();
    drop(store);
    let c = Connection::open(verified(r, A)).unwrap();
    c.execute(
        "INSERT INTO sync_log(at,source,detail,count) VALUES(1,'paste',',Attendance,',1)",
        [],
    ).unwrap();
    drop(c);
    let before = fs::read(verified(r, A)).unwrap();
    assert!(ScopedStore::open_cuims_read_only(r, A).is_err());
    assert!(ScopedStore::open_cuims_private(r, A).is_err());
    assert_eq!(fs::read(verified(r, A)).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn explicit_clear_drops_only_current_academics_and_cgpa_of_the_reviewed_namespace() {
    let f = Fixture::new();
    let r = f.root();
    let mut old = ScopedStore::open_private(r, A).unwrap();
    old.save_manual(A, None, &record("messages"), 1).unwrap();
    drop(old);
    let preserved = fs::read(mixed(r, A)).unwrap();

    let mut a = ScopedStore::open_cuims_private(r, A).unwrap();
    a.commit_attendance(A, &[("row", attendance("Synthetic to clear", "FIXC", 1, 2))], 10).unwrap();
    a.merge_cuims_profile(&proof(A), &profile(), 11).unwrap();
    a.merge_cuims_cgpa(&proof(A), 0.0, 12).unwrap();
    drop(a);
    let mut b = ScopedStore::open_cuims_private(r, B).unwrap();
    b.commit_attendance(B, &[("row", attendance("Synthetic other owner", "FIXD", 2, 2))], 13).unwrap();
    drop(b);
    let other = fs::read(verified(r, B)).unwrap();

    let p = AcademicClearPlan::prepare_cuims(r, A).unwrap();
    assert_eq!(p.summary(), [1, 0, 0, 0, 1, 0, 1]);
    assert!(p.confirm(B, || true).is_err());
    let p = AcademicClearPlan::prepare_cuims(r, A).unwrap();
    assert!(p.confirm(A, || false).is_err());
    let p = AcademicClearPlan::prepare_cuims(r, A).unwrap();
    assert_eq!(p.confirm(A, || true).unwrap(), [1, 0, 0, 0, 1, 0, 1]);
    let a = ScopedStore::open_cuims_read_only(r, A).unwrap();
    assert!(a.summaries(A).unwrap().is_empty());
    assert!(a.cuims_cgpa(A).unwrap().is_none());
    assert_eq!(a.cuims_profile(A).unwrap().student_name.unwrap().value, "Synthetic Verified Student");
    assert_eq!(fs::read(mixed(r, A)).unwrap(), preserved);
    assert_eq!(fs::read(verified(r, B)).unwrap(), other);
}
