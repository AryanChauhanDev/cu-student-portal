use cu_store::{AcademicInput as Input, ScopedStore, SectionObservation as O, StoreSection as S};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
static N: AtomicU64 = AtomicU64::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "cu-sections-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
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
const B: [u8; 16] = [7; 16];
fn slot<'a>(title: &'a str, code: &'a str, room: &'a str) -> Input<'a> {
    Input::Slot {
        subject: title,
        code,
        day: 2,
        start: 545,
        end: 605,
        teacher: "Fixture",
        teacher_code: "T1",
        room,
        group: "G-B",
        kind: "Lab",
    }
}
fn mark<'a>(subject: &'a str, code: &'a str, exam: &'a str, score: f64) -> Input<'a> {
    Input::Mark {
        subject,
        code,
        exam,
        earned: score,
        maximum: 20.0,
        date: "",
    }
}
fn result<'a>(
    title: &'a str,
    code: &'a str,
    points: Option<f64>,
    credits: Option<i64>,
) -> Input<'a> {
    Input::Result {
        subject: title,
        code,
        semester: 2,
        grade: Some("F"),
        points,
        credits,
    }
}
fn notice<'a>(t: &'a str, a: Option<f64>, p: Option<f64>) -> Input<'a> {
    Input::Module {
        title: t,
        body: "fixture",
        date: "2026-05-03",
        amount: a,
        paid: p,
        status: "Payment status unavailable",
    }
}

#[test]
fn scoped_timetable_commit_reopen_and_change_preserves_identity() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    assert_eq!(db.section_observation(B, S::Timetable).unwrap(), O::Never);
    db.commit_rows(
        B,
        S::Timetable,
        &[
            ("A", slot("Lab", "A", "101")),
            ("B", slot("Lab", "B", "102")),
        ],
        10,
    )
    .unwrap();
    let before = db.timetable(B).unwrap();
    assert_eq!(before.len(), 2);
    assert_ne!(before[0].subject_id, before[1].subject_id);
    assert_eq!(
        db.section_observation(B, S::Timetable).unwrap(),
        O::Saved {
            at: 10,
            rows: Some(2)
        }
    );
    drop(db);
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    db.commit_rows(B, S::Timetable, &[("A", slot("Lab", "A", "104"))], 20)
        .unwrap();
    let later = db.timetable(B).unwrap();
    assert_eq!(later.len(), 2);
    let x = later.iter().find(|v| v.subject_code == "A").unwrap();
    assert_eq!(
        x.id,
        before.iter().find(|v| v.subject_code == "A").unwrap().id
    );
    assert_eq!((x.room.as_str(), x.teacher_code.as_str()), ("104", "T1"));
}
#[test]
fn marks_that_collapse_to_one_db_row_cannot_report_both_as_saved() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    db.commit_rows(B, S::Marks, &[("q", mark("Stats", "M", "Quiz", 0.0))], 10)
        .unwrap();
    let r = db.commit_rows(
        B,
        S::Marks,
        &[
            ("independent", mark("Stats", "M", "Lab", 8.0)),
            ("q1", mark("Stats", "M", "Quiz", 12.0)),
            ("q2", mark("Stats", "M", "Quiz", 18.0)),
        ],
        11,
    );
    assert!(r.is_err());
    let rows = db.marks(B).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].earned, Some(0.0));
    assert_eq!(
        db.section_observation(B, S::Marks).unwrap(),
        O::Saved {
            at: 10,
            rows: Some(1)
        }
    );
}
#[test]
fn blank_page_is_not_empty_and_only_confirmed_empty_has_empty_receipt() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    db.commit_rows(B, S::Marks, &[], 2).unwrap();
    assert_eq!(db.section_observation(B, S::Marks).unwrap(), O::Never);
    db.commit_rows(B, S::Marks, &[("x", mark("Stats", "M", "A", 3.0))], 11)
        .unwrap();
    db.confirm_observed_empty(B, S::Marks, 12).unwrap();
    assert_eq!(
        db.section_observation(B, S::Marks).unwrap(),
        O::ConfirmedEmpty { at: 12 }
    );
    assert_eq!(db.marks(B).unwrap().len(), 1);
    assert_eq!(db.section_observation(B, S::Timetable).unwrap(), O::Never);
}
#[test]
fn invalid_account_wrong_section_or_bad_score_roll_back_the_batch() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    assert!(db
        .commit_rows(
            [1; 16],
            S::Marks,
            &[("s", mark("Stats", "", "Quiz", 1.0))],
            1
        )
        .is_err());
    assert!(db
        .commit_rows(B, S::Marks, &[("s", slot("Stats", "", "101"))], 1)
        .is_err());
    assert!(db
        .commit_rows(
            B,
            S::Marks,
            &[
                ("one", mark("Stats", "A", "First", 2.0)),
                ("bad", mark("Stats", "A", "Second", f64::NAN))
            ],
            1
        )
        .is_err());
    assert!(db.marks(B).unwrap().is_empty());
    assert!(db.summaries(B).unwrap().is_empty());
    assert!(db.marks([1; 16]).is_err());
    assert!(db.confirm_observed_empty([1; 16], S::Fees, 4).is_err());
}
#[test]
fn partial_grades_are_distinct_from_real_zero_and_never_erase_known_grade() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    db.commit_rows(
        B,
        S::Result,
        &[
            ("A", result("Math", "A", None, None)),
            ("B", result("Math", "B", Some(0.), Some(0))),
        ],
        1,
    )
    .unwrap();
    let rs = db.results(B).unwrap();
    assert_eq!(rs.len(), 2);
    let a = rs.iter().find(|r| r.code == "A").unwrap();
    let b = rs.iter().find(|r| r.code == "B").unwrap();
    assert_eq!((a.points, a.credits), (None, None));
    assert_eq!((b.points, b.credits), (Some(0.0), Some(0)));
    assert!(db
        .commit_rows(B, S::Result, &[("B", result("Math", "B", None, None))], 2)
        .is_err());
    assert_eq!(
        db.section_observation(B, S::Result).unwrap(),
        O::Saved {
            at: 1,
            rows: Some(2)
        }
    );
}
#[test]
fn each_module_kind_has_independent_receipts_and_missing_fee_is_not_zero() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    for (s, kind) in [
        (S::DateSheet, "datesheet"),
        (S::Syllabus, "syllabus"),
        (S::Notices, "notices"),
        (S::Messages, "messages"),
        (S::Fees, "fees"),
        (S::Leaves, "leaves"),
        (S::HostelMess, "hostel"),
    ] {
        db.commit_rows(B, s, &[("same", notice("Thing", None, None))], 4)
            .unwrap();
        let r = db.module_items(B, kind).unwrap();
        assert_eq!((r[0].amount, r[0].paid), (None, None));
        assert_eq!(
            db.section_observation(B, s).unwrap(),
            O::Saved {
                at: 4,
                rows: Some(1)
            }
        );
    }
    db.commit_rows(
        B,
        S::Fees,
        &[("same", notice("Thing", Some(50.), Some(0.)))],
        6,
    )
    .unwrap();
    db.commit_rows(B, S::Fees, &[("same", notice("Thing", None, None))], 7)
        .unwrap();
    drop(db);
    let db = ScopedStore::open_private(&t.0, B).unwrap();
    let r = db.module_items(B, "fees").unwrap();
    assert_eq!((r[0].amount, r[0].paid), (Some(50.0), Some(0.0)));
    assert_eq!(r.len(), 1);
}

#[test]
fn legacy_zero_is_unknown_until_that_fee_field_was_really_observed() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    let path = fs::read_dir(&t.0)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "db"))
        .unwrap();
    let legacy = rusqlite::Connection::open(path).unwrap();
    for (title, due, paid, source) in [
        ("Legacy", 0., 0., "cuims-webview"),
        ("Positive", 19., 0., "json-import"),
        ("Other", 0., 9., "cuims-webview:fee-observed:v1:invalid"),
    ] {
        legacy.execute("INSERT INTO module_items(kind,title,body,date,amount,paid,status,extra,source,updatedAt) VALUES('fees',?1,'legacy details','2026-05-03',?2,?3,'old status','metadata:keep',?4,2)",rusqlite::params![title,due,paid,source]).unwrap();
    }
    drop(legacy);
    let fee = |s: &ScopedStore, title: &str| {
        s.module_items(B, "fees")
            .unwrap()
            .into_iter()
            .find(|r| r.title == title)
            .unwrap()
    };
    let a = fee(&db, "Legacy");
    let b = fee(&db, "Positive");
    let c = fee(&db, "Other");
    assert_eq!(
        (a.amount, a.paid, b.amount, b.paid, c.amount, c.paid),
        (None, None, Some(19.), None, None, Some(9.))
    );
    let input = |a, p| Input::Module {
        title: "Legacy",
        body: " \n ",
        date: "2026-05-03",
        amount: a,
        paid: p,
        status: "\t",
    };
    db.commit_rows(B, S::Fees, &[("x", input(None, Some(0.)))], 3)
        .unwrap();
    drop(db);
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    let a = fee(&db, "Legacy");
    assert_eq!((a.amount, a.paid), (None, Some(0.)));
    assert_eq!(
        (a.extra.as_str(), a.body.as_str(), a.status.as_str()),
        ("metadata:keep", "legacy details", "old status")
    );
    db.commit_rows(B, S::Fees, &[("x", input(Some(0.), None))], 4)
        .unwrap();
    db.commit_rows(B, S::Fees, &[("x", input(None, None))], 5)
        .unwrap();
    let a = fee(&db, "Legacy");
    assert_eq!(
        (a.amount, a.paid, a.extra.as_str()),
        (Some(0.), Some(0.), "metadata:keep")
    );
}

#[test]
fn partial_timetable_refresh_preserves_every_missing_optional_field() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    db.commit_rows(B, S::Timetable, &[("a", slot("Biology", "BIO", "R20"))], 1)
        .unwrap();
    db.commit_rows(
        B,
        S::Timetable,
        &[(
            "a",
            Input::Slot {
                subject: "Biology",
                code: "BIO",
                day: 2,
                start: 545,
                end: 610,
                teacher: "",
                teacher_code: "\t",
                room: " ",
                group: "",
                kind: "",
            },
        )],
        2,
    )
    .unwrap();
    let rows = db.timetable(B).unwrap();
    let r = &rows[0];
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (
            r.end_min,
            r.teacher.as_str(),
            r.teacher_code.as_str(),
            r.room.as_str(),
            r.group_name.as_str(),
            r.kind.as_str()
        ),
        (610, "Fixture", "T1", "R20", "G-B", "Lab")
    );
}
#[test]
fn dateless_assessment_does_not_duplicate_or_overwrite_richer_cached_assessment() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    let dated = Input::Mark {
        subject: "Physics",
        code: "P",
        exam: "Quiz",
        earned: 15.,
        maximum: 20.,
        date: "2026-01-21",
    };
    db.commit_rows(B, S::Marks, &[("quiz", dated)], 1).unwrap();
    assert!(db
        .commit_rows(
            B,
            S::Marks,
            &[
                ("independent", mark("Physics", "P", "Final", 12.)),
                ("unknown", mark("Physics", "P", "Quiz", 5.))
            ],
            2
        )
        .is_err());
    let rows = db.marks(B).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].date.as_str(), rows[0].earned),
        ("2026-01-21", Some(15.))
    );
    assert_eq!(
        db.section_observation(B, S::Marks).unwrap(),
        O::Saved {
            at: 1,
            rows: Some(1)
        }
    );
}
#[test]
fn known_grade_is_not_erased_by_a_later_points_only_result() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    db.commit_rows(
        B,
        S::Result,
        &[("x", result("Science", "X", Some(0.), Some(3)))],
        1,
    )
    .unwrap();
    db.commit_rows(
        B,
        S::Result,
        &[(
            "x",
            Input::Result {
                subject: "Science",
                code: "X",
                semester: 2,
                grade: None,
                points: Some(1.),
                credits: Some(3),
            },
        )],
        2,
    )
    .unwrap();
    let rows = db.results(B).unwrap();
    assert_eq!(
        (rows[0].grade.as_deref(), rows[0].points),
        (Some("F"), Some(1.))
    );
}

fn fee<'a>(name: &'a str, total: Option<f64>, paid: Option<f64>, due: Option<f64>) -> Input<'a> {
    Input::Fee {
        title: name,
        body: "",
        date: "",
        amount: total,
        paid,
        due,
        status: "",
    }
}
#[test]
fn fee_snapshot_preserves_opaque_extra_but_never_promotes_old_money_or_dates() {
    let t = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    db.commit_rows(
        B,
        S::Fees,
        &[
            ("a", fee("A", Some(50.), Some(30.), Some(20.))),
            ("b", fee("B", Some(1.), Some(0.), Some(1.))),
        ],
        10,
    )
    .unwrap();
    let rows = db.module_items(B, "fees").unwrap();
    assert!(rows[0].current_fee_snapshot.is_some());
    assert_eq!(rows[0].current_fee_snapshot, rows[1].current_fee_snapshot);
    let old = rows[0].current_fee_snapshot;
    let path = fs::read_dir(&t.0)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "db"))
        .unwrap();
    let con = rusqlite::Connection::open(&path).unwrap();
    let extra = "unknown legacy\0application metadata  कृपया";
    con.execute("UPDATE module_items SET extra=? WHERE title='A'", [extra])
        .unwrap();
    db.commit_rows(B, S::Fees, &[("a", fee("A", None, None, Some(0.)))], 10)
        .unwrap();
    drop(db);
    let db = ScopedStore::open_existing_read_only(&t.0, B).unwrap();
    let rows = db.module_items(B, "fees").unwrap();
    let r = rows.iter().find(|v| v.title == "A").unwrap();
    assert_eq!(
        (r.amount, r.paid, r.reported_due_paise, r.extra.as_str()),
        (None, None, Some(0), extra)
    );
    assert!(rows.iter().all(|r| r.current_fee_snapshot.is_none()));
    assert_eq!(
        con.query_row(
            "SELECT amount,paid FROM module_items WHERE title='A'",
            [],
            |r| Ok((r.get::<_, f64>(0)?, r.get::<_, f64>(1)?))
        )
        .unwrap(),
        (50., 30.)
    );
    assert!(db.module_items([9; 16], "fees").is_err());
    drop(db);
    let mut db = ScopedStore::open_existing_read_write(&t.0, B).unwrap();
    let input = || {
        vec![
            ("a", fee("A", Some(20.), None, Some(4.12))),
            ("b", fee("B", None, Some(3.), Some(10.))),
        ]
    };
    assert!(db.commit_rows(B, S::Fees, &input(), 9).is_err());
    db.commit_rows(B, S::Fees, &input(), 15).unwrap();
    let rs = db.module_items(B, "fees").unwrap();
    assert!(rs[0].current_fee_snapshot.is_some() && rs[1].current_fee_snapshot != old);
    assert_eq!(
        rs.iter()
            .find(|r| r.title == "A")
            .map(|r| (r.amount, r.paid, r.reported_due_paise)),
        Some((Some(20.), None, Some(412)))
    );
    assert_eq!(
        rs.iter()
            .find(|r| r.title == "B")
            .map(|r| (r.amount, r.paid, r.reported_due_paise)),
        Some((None, Some(3.), Some(1000)))
    );
    let mut invalid = input();
    invalid.push(("bad", fee("Bad", Some(5.), Some(2.), Some(3.01))));
    assert!(db.commit_rows(B, S::Fees, &invalid, 20).is_err());
    assert_eq!(rs, db.module_items(B, "fees").unwrap());
    db.confirm_observed_empty(B, S::Fees, 30).unwrap();
    assert!(db
        .module_items(B, "fees")
        .unwrap()
        .iter()
        .all(|r| r.current_fee_snapshot.is_none()));
}
#[test]
fn encrypted_fee_roundtrip_retains_reported_zero_without_importing_official_provenance() {
    let t = Temp::new();
    let t2 = Temp::new();
    let mut db = ScopedStore::open_private(&t.0, B).unwrap();
    db.commit_rows(
        B,
        S::Fees,
        &[("q", fee("Synthetic Fee", None, None, Some(0.)))],
        10,
    )
    .unwrap();
    let packet = db
        .export_encrypted_backup(B, "A fixture password", 11)
        .unwrap();
    let mut dest = ScopedStore::open_private(&t2.0, B).unwrap();
    assert_eq!(
        dest.merge_backup(B, &packet, "A fixture password", 12)
            .unwrap()
            .added,
        1
    );
    let r = dest.module_items(B, "fees").unwrap().remove(0);
    assert_eq!(
        (
            r.amount,
            r.paid,
            r.reported_due_paise,
            r.current_fee_snapshot
        ),
        (None, None, Some(0), None)
    );
    assert!(r.source.starts_with("import:"));
    assert_eq!(dest.section_observation(B, S::Fees).unwrap(), O::Never);
    assert_eq!(
        dest.merge_backup(B, &packet, "A fixture password", 13)
            .unwrap()
            .existing,
        1
    );
}
