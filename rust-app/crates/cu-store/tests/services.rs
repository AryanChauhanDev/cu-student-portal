use cu_store::{
    AcademicInput, AttendanceInput, ManualKind as Kind, ManualRecord as Rec, ProfileSettings,
    RowVersion, ScopedPreferences, ScopedStore, StoreSection,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
const B: [u8; 16] = [0x45; 16];
const OTHER: [u8; 16] = [0x41; 16];
static TEMP: AtomicU64 = AtomicU64::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "cu-services-synthetic-{}-{}",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn s(x: &str) -> String {
    x.to_owned()
}
fn subject(name: &str, code: &str) -> Rec {
    Rec::Subject {
        name: s(name),
        code: s(code),
        credits: 3,
        teacher: s("local"),
        leaves: 1,
        target: Some(78),
        attended: 2,
        total: 4,
    }
}
fn forms(id: i64) -> Vec<Rec> {
    vec![
        Rec::Slot {
            subject_id: id,
            day: 1,
            start: 480,
            end: 525,
            room: s("1"),
            teacher: s("T"),
            teacher_code: s("T001"),
            group: s("G"),
            kind: s("Lab"),
        },
        Rec::Assessment {
            subject_id: id,
            name: s("Quiz"),
            earned: 0.,
            maximum: 12.,
            date: s("2026-03-01"),
            kind: s("Lab"),
        },
        Rec::Result {
            semester: 1,
            name: s("Local"),
            code: s("C"),
            grade: Some(s("F")),
            points: Some(0.),
            credits: None,
        },
        Rec::Module {
            kind: s("fees"),
            title: s("Tuition"),
            body: s("synthetic"),
            date: s(""),
            amount: None,
            paid: Some(0.),
            status: s("unconfirmed"),
            extra: s("local"),
        },
    ]
}
fn official(db: &mut ScopedStore) {
    db.commit_attendance(
        B,
        &[(
            "official",
            AttendanceInput {
                name: "Official",
                code: "O",
                attended: 4,
                total: 5,
            },
        )],
        1,
    )
    .unwrap();
}
#[test]
fn all_editors_create_update_reopen_delete_without_false_portal_receipts() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    let mut rows = Vec::new();
    let sub = subject("Local", "L");
    let v = db.save_manual(B, None, &sub, 10).unwrap();
    rows.push((sub, v));
    for r in forms(v.id) {
        let v = db.save_manual(B, None, &r, 10).unwrap();
        rows.push((r, v));
    }
    drop(db);
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    for (r, v) in &mut rows {
        let got = db.manual_rows(B, r.kind()).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].record, *r);
        assert_eq!(got[0].version, *v);
        let previous = *v;
        *v = db.save_manual(B, Some(previous), r, 12).unwrap();
        assert_eq!(v.id, previous.id);
        assert!(db.delete_manual(B, r.kind(), previous).is_err());
    }
    let fee = db.module_items(B, "fees").unwrap();
    assert_eq!((fee[0].amount, fee[0].paid), (None, Some(0.0)));
    assert_eq!(
        db.section_observation(B, StoreSection::Fees).unwrap(),
        cu_store::SectionObservation::Never
    );
    for (r, v) in rows.iter().rev() {
        db.delete_manual(B, r.kind(), *v).unwrap();
        assert!(db.manual_rows(B, r.kind()).unwrap().is_empty());
    }
}
#[test]
fn editors_fail_on_foreign_scope_collisions_invalid_field_and_protected_cascade() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    official(&mut db);
    let protected = db.summaries(B).unwrap()[0].id;
    let v = RowVersion {
        id: protected,
        updated_at: 1,
    };
    assert!(db
        .save_manual(B, None, &subject("Changed", "O"), 3)
        .is_err());
    assert!(db
        .save_manual(B, Some(v), &subject("Changed", "O"), 3)
        .is_err());
    assert!(db.delete_manual(B, Kind::Subject, v).is_err());
    assert!(db
        .save_manual(OTHER, None, &subject("Other", "O2"), 3)
        .is_err());
    let local = db.save_manual(B, None, &subject("Local", "L"), 5).unwrap();
    db.commit_rows(
        B,
        StoreSection::Marks,
        &[(
            "officialchild",
            AcademicInput::Mark {
                subject: "Local",
                code: "L",
                exam: "Official",
                earned: 4.,
                maximum: 5.,
                date: "",
            },
        )],
        6,
    )
    .unwrap();
    assert!(db.delete_manual(B, Kind::Subject, local).is_err());
    assert!(db
        .save_manual(B, Some(local), &subject("Relabel", "L"), 7)
        .is_err());
    let bad = Rec::Assessment {
        subject_id: local.id,
        name: s("Bad"),
        earned: f64::NAN,
        maximum: 5.,
        date: s("2026-02-30"),
        kind: s("Exam"),
    };
    assert!(db.save_manual(B, None, &bad, 7).is_err());
    assert_eq!(db.marks(B).unwrap().len(), 1);
    assert_eq!(db.summaries(B).unwrap().len(), 2);
}
#[test]
fn scoped_preferences_refuse_stale_edits_unsafe_photos_and_rollback() {
    let t = Temp::new();
    let mut db = ScopedPreferences::open_private(&t.0, B).unwrap();
    let initial = db.read(B).unwrap();
    assert_eq!(initial.settings, ProfileSettings::default());
    let mut p = initial.settings.clone();
    p.name = s("Synthetic");
    p.photo_ref = Some(s("local001.webp"));
    p.cgpa_hidden = true;
    p.local_profile_ready = true;
    db.save(B, 0, &p, 5).unwrap();
    drop(db);
    let mut db = ScopedPreferences::open_private(&t.0, B).unwrap();
    assert_eq!(db.read(B).unwrap().settings, p);
    assert!(db.save(OTHER, 5, &p, 6).is_err());
    assert!(db.save(B, 0, &p, 6).is_err());
    let mut bad = p.clone();
    bad.photo_ref = Some(s("../other.jpg"));
    assert!(db.save(B, 5, &bad, 6).is_err());
    bad.photo_ref = Some(s("https://x.invalid/avatar.jpg"));
    assert!(db.save(B, 5, &bad, 6).is_err());
    assert_eq!(db.read(B).unwrap().revision, 5);
    assert_eq!(
        ScopedPreferences::open_private(&t.0, OTHER)
            .unwrap()
            .read(OTHER)
            .unwrap()
            .settings,
        ProfileSettings::default()
    );
}
#[test]
fn separate_jca_known_input_restores_as_local_and_preserves_newer_official_data() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    let packet = include_str!("fixtures/jca_backup_v1.json");
    let phrase = "Synthetic fixture 🔐 only";
    assert!(db.merge_backup(OTHER, packet, phrase, 5).is_err());
    assert!(db.merge_backup(B, packet, "wrong fixture pass", 5).is_err());
    assert!(db.summaries(B).unwrap().is_empty());
    let got = db.merge_backup(B, packet, phrase, 5).unwrap();
    assert_eq!((got.added, got.existing, got.skipped), (1, 0, 0));
    assert_eq!(db.summaries(B).unwrap()[0].source, "import");
    db.commit_attendance(
        B,
        &[(
            "r",
            AttendanceInput {
                name: "Official",
                code: "JCA1",
                attended: 9,
                total: 10,
            },
        )],
        10,
    )
    .unwrap();
    let got = db.merge_backup(B, packet, phrase, 11).unwrap();
    assert_eq!((got.added, got.existing), (0, 1));
    assert_eq!(
        (
            db.summaries(B).unwrap()[0].attended,
            db.summaries(B).unwrap()[0].total
        ),
        (9, 10)
    );
}
#[test]
fn encrypted_five_array_roundtrip_reopens_and_rejects_modified_data() {
    let src = Temp::new();
    let dest = Temp::new();
    let mut db = ScopedStore::open_private(&src.0, B).unwrap();
    let v = db.save_manual(B, None, &subject("Local", "L"), 10).unwrap();
    for r in forms(v.id) {
        db.save_manual(B, None, &r, 10).unwrap();
    }
    assert!(db.export_encrypted_backup(B, "short", 11).is_err());
    let phrase = "unit-test sample secret";
    let packet = db.export_encrypted_backup(B, phrase, 11).unwrap();
    assert!(!packet.contains("Tuition"));
    let mut target = ScopedStore::open_private(&dest.0, OTHER).unwrap();
    use base64::{engine::general_purpose::STANDARD, Engine};
    let mut value: serde_json::Value = serde_json::from_str(&packet).unwrap();
    let mut bytes = STANDARD
        .decode(value["cuEncryptedV1"].as_str().unwrap())
        .unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    value["cuEncryptedV1"] = serde_json::Value::String(STANDARD.encode(&bytes));
    assert!(target
        .merge_backup(OTHER, &value.to_string(), phrase, 12)
        .is_err());
    assert!(target.summaries(OTHER).unwrap().is_empty());
    assert_eq!(
        target
            .merge_backup(OTHER, &packet, phrase, 12)
            .unwrap()
            .added,
        5
    );
    drop(target);
    let target = ScopedStore::open_private(&dest.0, OTHER).unwrap();
    assert_eq!(target.summaries(OTHER).unwrap()[0].source, "import");
    assert_eq!(target.marks(OTHER).unwrap()[0].earned, Some(0.));
    let f = target.module_items(OTHER, "fees").unwrap();
    assert_eq!((f[0].amount, f[0].paid), (None, Some(0.)));
    assert!(target.results(OTHER).unwrap()[0].credits.is_none());
}
#[test]
fn unknown_backup_empty_wrong_version_and_ambiguous_legacy_fee_do_not_attest_to_official_values() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    assert!(db
        .merge_backup(B, r#"{"app":"other","version":1}"#, "", 9)
        .is_err());
    assert!(db
        .merge_backup(B, r#"{"app":"cu-student-portal","version":2}"#, "", 9)
        .is_err());
    let p = r#"{"app":"cu-student-portal","version":1,"modules":[{"kind":"fees","title":"Legacy","amount":0,"paid":0}]}"#;
    assert_eq!(db.merge_backup(B, p, "", 1).unwrap().added, 1);
    let r = db.module_items(B, "fees").unwrap();
    assert_eq!((r[0].paid, r[0].amount), (None, None));
    assert_eq!(
        db.section_observation(B, StoreSection::Fees).unwrap(),
        cu_store::SectionObservation::Never
    );
}
#[test]
fn local_event_revisions_and_portal_profile_merge_keep_source_boundaries() {
    use cu_store::{AttendanceMark as M, ObservedProfile};
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    official(&mut db);
    let protected = db.summaries(B).unwrap()[0].id;
    assert!(db
        .save_local_attendance(B, protected, "2026-03-04", M::Present, None, 2)
        .is_err());
    let v = db.save_manual(B, None, &subject("Local", "L"), 2).unwrap();
    db.save_local_attendance(B, v.id, "2026-03-04", M::Present, None, 3)
        .unwrap();
    assert!(db
        .save_local_attendance(B, v.id, "2026-03-04", M::Absent, None, 4)
        .is_err());
    db.save_local_attendance(B, v.id, "2026-03-04", M::Cancelled, Some(3), 5)
        .unwrap();
    assert_eq!(db.local_attendance(B).unwrap()[0].mark, M::Cancelled);
    let mut p = ScopedPreferences::open_private(&t.0, B).unwrap();
    let mut old = ProfileSettings::default();
    old.name = s("Mentor");
    old.mentor = s("Mentor");
    old.course = s("course code");
    old.photo_ref = Some(s("local.png"));
    p.save(B, 0, &old, 2).unwrap();
    let scope =
        cu_store::ConfirmedProfileScope::from_verified_page("SYNTH1", "SYNTH1", |_| Some(B))
            .unwrap();
    p.merge_verified_profile(
        &scope,
        &ObservedProfile {
            student_name: s("Student"),
            mentor_name: s("Mentor"),
            course: s("Design"),
            section: s("A"),
        },
        3,
    )
    .unwrap();
    let v = p.profile_snapshot(B).unwrap();
    assert_eq!(v.manual.settings.name, "Mentor");
    assert_eq!(
        (
            &v.displayed.name,
            &v.displayed.mentor,
            &v.displayed.course,
            v.displayed.photo_ref.as_deref()
        ),
        (&s("Student"), &s("Mentor"), &s("Design"), Some("local.png"))
    );
    assert!(p.read(OTHER).is_err());
}
#[test]
fn subject_metadata_distinguishes_pinned_defaults_from_explicit_local_preferences() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    official(&mut db);
    let id = db.summaries(B).unwrap()[0].id;
    let old = db.subject_info(B, id).unwrap().unwrap();
    assert_eq!((old.credits, old.leaves, old.target), (None, None, None));
    let v = db.save_manual(B, None, &subject("Local", "L"), 2).unwrap();
    let now = db.subject_info(B, v.id).unwrap().unwrap();
    assert_eq!(
        (now.credits, now.leaves, now.target),
        (Some(3), Some(1), Some(78))
    );
    assert!(db.subject_info(OTHER, v.id).is_err());
    assert!(db.subject_info(B, 9999).unwrap().is_none());
}
#[test]
fn explicit_profile_identity_and_fresh_field_receipts_are_independent_of_preferences() {
    use cu_store::{ConfirmedProfileScope as C, ObservedProfile};
    assert!(C::from_verified_page("SYNTH1", "SYNTH2", |_| panic!(
        "must not look up another student"
    ))
    .is_err());
    assert!(C::from_verified_page("SYNTH1", "SYNTH1", |_| None).is_err());
    let scope = C::from_verified_page("SYNTH1", "SYNTH1", |_| Some(B)).unwrap();
    let wrong = C::from_verified_page("SYNTH2", "SYNTH2", |_| Some(OTHER)).unwrap();
    let t = Temp::new();
    let mut p = ScopedPreferences::open_private(&t.0, B).unwrap();
    let row = ObservedProfile {
        student_name: "Student".into(),
        mentor_name: "Mentor".into(),
        course: "Design".into(),
        section: String::new(),
    };
    assert!(p.merge_verified_profile(&wrong, &row, 10).is_err());
    let receipt = p.merge_verified_profile(&scope, &row, 10).unwrap();
    assert_eq!(receipt.fields, ["student_name", "mentor_name", "course"]);
    assert!(p.merge_verified_profile(&scope, &row, 9).is_err());
    assert!(p
        .merge_verified_profile(&scope, &ObservedProfile::default(), 11)
        .is_err());
    let partial = ObservedProfile {
        student_name: "Mentor".into(),
        section: "C".into(),
        ..Default::default()
    };
    assert_eq!(
        p.merge_verified_profile(&scope, &partial, 12)
            .unwrap()
            .fields,
        ["section"]
    );
    drop(p);
    let p = ScopedPreferences::open_private(&t.0, B).unwrap();
    let snap = p.profile_snapshot(B).unwrap();
    assert_eq!(snap.manual.revision, 0);
    assert_eq!(snap.official.student_name.unwrap().observed_at, 10);
    assert_eq!(snap.official.section.unwrap().observed_at, 12);
    assert_eq!(snap.displayed.name, "Student");
    assert_eq!(snap.displayed.section, "C");
    assert!(p.profile_snapshot(OTHER).is_err());
}
#[test]
fn malformed_or_null_envelopes_never_fall_back_to_an_unauthenticated_document() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    for payload in [
        r#"{"app":"cu-student-portal","version":1,"cuEncryptedV1":null}"#,
        r#"{"app":"cu-student-portal","version":1,"cuEncryptedV1":"AA=="}"#,
        r#"{"app":"cu-student-portal","version":1,"cuEncryptedV1":null,"cuEncryptedV1":"AA=="}"#,
    ] {
        assert!(db.merge_backup(B, payload, "synthetic fixture", 1).is_err());
    }
    assert!(db.summaries(B).unwrap().is_empty());
}
#[test]
fn observed_cgpa_is_account_bound_independent_metadata_never_a_fake_result_row() {
    use cu_store::ConfirmedProfileScope as C;
    let t = Temp::new();
    let mut p = ScopedPreferences::open_private(&t.0, B).unwrap();
    let me = C::from_verified_page("SYNTH1", "SYNTH1", |_| Some(B)).unwrap();
    let other = C::from_verified_page("SYNTH2", "SYNTH2", |_| Some(OTHER)).unwrap();
    assert_eq!(p.verified_cgpa(B).unwrap(), None);
    assert!(p.merge_verified_cgpa(&other, 9.0, 1).is_err());
    for n in [f64::NAN, f64::INFINITY, -0.1, 10.01] {
        assert!(p.merge_verified_cgpa(&me, n, 1).is_err());
    }
    p.merge_verified_cgpa(&me, 0.0, 2).unwrap();
    assert_eq!(p.verified_cgpa(B).unwrap(), Some((0.0, 2)));
    assert!(p.merge_verified_cgpa(&me, 7., 2).is_err());
    p.merge_verified_cgpa(&me, 10.0, 3).unwrap();
    drop(p);
    let p = ScopedPreferences::open_private(&t.0, B).unwrap();
    assert_eq!(p.verified_cgpa(B).unwrap(), Some((10., 3)));
    assert!(p.verified_cgpa(OTHER).is_err());
    let a = ScopedStore::open_private(&t.0, B).unwrap();
    assert!(a.results(B).unwrap().is_empty());
    assert_eq!(
        a.section_observation(B, StoreSection::Result).unwrap(),
        cu_store::SectionObservation::Never
    );
}
#[test]
fn passive_preferences_open_never_creates_upgrades_or_repairs() {
    let root = Temp::new();
    assert!(ScopedPreferences::open_existing_read_only(&root.0, B)
        .unwrap()
        .is_none());
    assert_eq!(fs::read_dir(&root.0).unwrap().count(), 0);
    let mut p = ScopedPreferences::open_private(&root.0, B).unwrap();
    p.save(B, 0, &ProfileSettings::default(), 1).unwrap();
    drop(p);
    let path = fs::read_dir(&root.0)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let before = fs::read(&path).unwrap();
    let mut view = ScopedPreferences::open_existing_read_only(&root.0, B)
        .unwrap()
        .unwrap();
    assert_eq!(view.read(B).unwrap().revision, 1);
    assert!(view.save(B, 1, &ProfileSettings::default(), 2).is_err());
    drop(view);
    assert_eq!(fs::read(&path).unwrap(), before);
    fs::write(&path, b"foreign fixture").unwrap();
    assert!(ScopedPreferences::open_existing_read_only(&root.0, B).is_err());
    assert!(ScopedPreferences::open_private(&root.0, B).is_err());
    assert_eq!(fs::read(path).unwrap(), b"foreign fixture");
}
#[test]
fn backup_record_limit_rejects_before_merge_without_receipts() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    let rows = std::iter::repeat_n(r#"{"name":"Synthetic"}"#, 50_001)
        .collect::<Vec<_>>()
        .join(",");
    let text = format!(r#"{{"app":"cu-student-portal","version":1,"subjects":[{rows}]}}"#);
    assert!(db.merge_backup(B, &text, "", 2).is_err());
    assert!(db.summaries(B).unwrap().is_empty());
    assert_eq!(
        db.section_observation(B, StoreSection::Attendance).unwrap(),
        cu_store::SectionObservation::Never
    );
}
