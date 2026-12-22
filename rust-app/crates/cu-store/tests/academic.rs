use cu_store::{
    AttendanceInput as A, AttendanceMark as Mark, ImportMode as Mode, Store, ROOM_V1, ROOM_V2,
};
use rusqlite::Connection;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
static COUNTER: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        // create_dir is exclusive and fails instead of using an existing path.
        let dir = std::env::temp_dir().join(format!(
            "cu-store-fixture-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn db(&self) -> PathBuf {
        self.0.join("cu_portal.db")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn row<'a>(name: &'a str, code: &'a str, attended: i64, total: i64) -> A<'a> {
    A {
        name,
        code,
        attended,
        total,
    }
}
const INSERT:&str="INSERT INTO subjects(id,name,code,credits,teacher,leaves,baseAttended,baseTotal,source,updatedAt) VALUES(77,'Methods','',3,'',0,9,11,'cuims-webview',5)";
#[test]
fn empty_and_failed_batches_never_claim_sync() {
    let mut s = Store::memory().unwrap();
    assert_eq!(s.import_attendance(&[], Mode::Portal, 1).unwrap(), 0);
    assert!(s
        .import_attendance(
            &[row("valid", "A", 1, 1), row("invalid", "B", 2, 1)],
            Mode::Portal,
            2
        )
        .is_err());
    assert!(s.summaries().unwrap().is_empty());
    assert_eq!(s.last_attendance_sync().unwrap(), None);
}
#[test]
fn duplicate_rows_cannot_inflate_count_or_publish_partial_updates() {
    let mut s = Store::memory().unwrap();
    s.import_attendance(&[row("Math", "A", 8, 9)], Mode::Portal, 1)
        .unwrap();
    assert!(s
        .import_attendance(
            &[row("Math", "a", 2, 3), row("Other title", "A", 4, 5)],
            Mode::Portal,
            2
        )
        .is_err());
    assert_eq!(s.last_attendance_sync().unwrap(), Some((1, 1)));
    assert_eq!(s.summaries().unwrap()[0].attended, 8);
}
#[test]
fn file_reopen_keeps_corrected_portal_baseline_and_manual_history() {
    let f = Fixture::new();
    let mut s = Store::open(f.db()).unwrap();
    s.import_attendance(&[row("Methods", "", 9, 11)], Mode::Portal, 1)
        .unwrap();
    let id = s.summaries().unwrap()[0].id;
    assert!(s
        .set_local_mark(id, "2024-02-29", Mark::Present, 2)
        .is_err());
    s.import_attendance(&[row("Methods", "M01", 6, 7)], Mode::Portal, 3)
        .unwrap();
    drop(s);
    let s = Store::open(f.db()).unwrap();
    let rows = s.summaries().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (
            rows[0].id,
            rows[0].code.as_str(),
            rows[0].attended,
            rows[0].total
        ),
        (id, "M01", 6, 7)
    );
    assert_eq!(s.last_attendance_sync().unwrap(), Some((3, 1)));
}
#[test]
fn local_mark_edit_does_not_duplicate_and_cancelled_counts_neither() {
    let mut s = Store::memory().unwrap();
    s.import_attendance(&[row("A", "", 3, 5)], Mode::ManualMerge, 1)
        .unwrap();
    let id = s.summaries().unwrap()[0].id;
    for (mark, att, total) in [
        (Mark::Present, 4, 6),
        (Mark::Absent, 3, 6),
        (Mark::Cancelled, 3, 5),
    ] {
        s.set_local_mark(id, "2024-02-29", mark, 2).unwrap();
        let x = &s.summaries().unwrap()[0];
        assert_eq!((x.attended, x.total), (att, total));
    }
    assert!(s
        .set_local_mark(999, "2024-01-01", Mark::Present, 2)
        .is_err());
    for invalid in ["2025-02-29", "2025-06-31", "aaaa-02-02", "0️⃣", "2025-13-01"] {
        assert!(s.set_local_mark(id, invalid, Mark::Present, 2).is_err());
    }
}
#[test]
fn code_identity_and_ambiguous_name_do_not_mix_subjects() {
    let mut s = Store::memory().unwrap();
    s.import_attendance(
        &[row("Lab", "A", 1, 2), row("Lab", "B", 3, 4)],
        Mode::Portal,
        1,
    )
    .unwrap();
    assert!(s
        .import_attendance(&[row("Lab", "", 5, 5)], Mode::Portal, 2)
        .is_err());
    let rows = s.summaries().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(s.last_attendance_sync().unwrap(), Some((1, 2)));
}
#[test]
fn manual_merge_and_explicit_replace_are_distinct() {
    let mut s = Store::memory().unwrap();
    s.import_attendance(&[row("X", "A", 4, 5)], Mode::ManualMerge, 1)
        .unwrap();
    s.import_attendance(&[row("X", "A", 1, 2)], Mode::ManualMerge, 2)
        .unwrap();
    assert_eq!(s.summaries().unwrap()[0].attended, 4);
    s.import_attendance(&[row("X", "A", 1, 2)], Mode::ManualReplace, 3)
        .unwrap();
    assert_eq!(s.summaries().unwrap()[0].attended, 1);
}
#[test]
fn v1_migration_keeps_ids_and_records_allows_another_blank_code_and_reopens() {
    let f = Fixture::new();
    let c = Connection::open(f.db()).unwrap();
    c.execute_batch(ROOM_V1).unwrap();
    c.execute(INSERT, []).unwrap();
    c.execute("INSERT INTO attendance_records(subjectId,date,status,source,updatedAt) VALUES(77,'2026-04-01','P','manual',6)",[]).unwrap();
    drop(c);
    let mut s = Store::open(f.db()).unwrap();
    s.import_attendance(&[row("New subject", "", 0, 0)], Mode::Portal, 2)
        .unwrap();
    drop(s);
    let c = Connection::open(f.db()).unwrap();
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        c.query_row("SELECT count(*) FROM subjects WHERE code=''", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
    drop(c);
    let s = Store::open(f.db()).unwrap();
    let summary = s.summaries().unwrap();
    assert_eq!(
        (summary[0].id, summary[0].attended, summary[0].total),
        (77, 9, 11)
    );
}
#[test]
fn unsupported_db_not_reinitialized_or_migrated() {
    for init in [
        "CREATE TABLE mine(x);INSERT INTO mine VALUES(15)",
        "PRAGMA user_version=77; CREATE TABLE mine(x);INSERT INTO mine VALUES(15)",
    ] {
        let f = Fixture::new();
        let c = Connection::open(f.db()).unwrap();
        c.execute_batch(init).unwrap();
        drop(c);
        assert!(Store::open(f.db()).is_err());
        let c = Connection::open(f.db()).unwrap();
        assert_eq!(
            c.query_row("SELECT x FROM mine", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            15
        );
        assert_eq!(
            c.query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='subjects'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
    }
}
#[test]
fn invalid_room_hash_column_or_constraint_rejected() {
    for extra in [
        "UPDATE room_master_table SET identity_hash='wrong'",
        "DROP INDEX index_subjects_code",
        "ALTER TABLE subjects RENAME COLUMN baseAttended TO \"base Attended\"",
        "DROP INDEX index_subjects_code; CREATE UNIQUE INDEX index_subjects_code ON subjects(code)",
        "CREATE TRIGGER unrelated AFTER UPDATE ON subjects BEGIN SELECT 1; END",
    ] {
        let f = Fixture::new();
        let c = Connection::open(f.db()).unwrap();
        c.execute_batch(ROOM_V2).unwrap();
        c.execute(INSERT, []).unwrap();
        c.execute_batch(extra).unwrap();
        drop(c);
        assert!(Store::open(f.db()).is_err());
        let c = Connection::open(f.db()).unwrap();
        assert_eq!(
            c.query_row("SELECT id FROM subjects", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            77
        );
    }
}
#[test]
fn rejects_orphan_rows_in_legacy_db_without_deleting_them() {
    let f = Fixture::new();
    let c = Connection::open(f.db()).unwrap();
    c.execute_batch(ROOM_V2).unwrap();
    c.execute_batch("PRAGMA foreign_keys=OFF; INSERT INTO attendance_records(subjectId,date,status,source,updatedAt) VALUES(43,'2024-01-01','P','manual',1)").unwrap();
    drop(c);
    assert!(Store::open(f.db()).is_err());
    let c = Connection::open(f.db()).unwrap();
    assert_eq!(
        c.query_row("SELECT subjectId FROM attendance_records", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        43
    );
}

#[test]
fn manual_import_does_not_override_or_increment_official_rows() {
    let mut s = Store::memory().unwrap();
    s.import_attendance(&[row("X", "A", 8, 10)], Mode::Portal, 1)
        .unwrap();
    for m in [Mode::ManualMerge, Mode::ManualReplace] {
        assert!(s.import_attendance(&[row("X", "A", 1, 2)], m, 2).is_err());
    }
    let a = &s.summaries().unwrap()[0];
    assert_eq!((a.attended, a.total), (8, 10));
    assert_eq!(s.last_attendance_sync().unwrap(), Some((1, 1)));
}
#[test]
fn official_report_does_not_count_prior_local_predictions() {
    let mut s = Store::memory().unwrap();
    s.import_attendance(&[row("X", "A", 7, 10)], Mode::ManualMerge, 1)
        .unwrap();
    let id = s.summaries().unwrap()[0].id;
    s.set_local_mark(id, "2024-03-01", Mark::Present, 2)
        .unwrap();
    s.import_attendance(&[row("X", "A", 3, 4)], Mode::Portal, 3)
        .unwrap();
    let a = &s.summaries().unwrap()[0];
    assert_eq!(
        (a.attended, a.total, a.source.as_str()),
        (3, 4, "cuims-webview")
    );
}
#[test]
fn restart_and_account_change_never_reuse_another_students_attendance() {
    use cu_store::ScopedStore;
    let f = Fixture::new();
    let a = [1; 16];
    let b = [2; 16];
    assert!(ScopedStore::open_private(&f.0, [0; 16]).is_err());
    let mut s = ScopedStore::open_private(&f.0, a).unwrap();
    assert!(s
        .commit_attendance(b, &[("row", row("X", "A", 1, 1))], 2)
        .is_err());
    assert!(s.summaries(a).unwrap().is_empty());
    assert_eq!(
        s.commit_attendance(a, &[("row", row("X", "A", 1, 1))], 3)
            .unwrap()
            .len(),
        1
    );
    assert!(s
        .commit_attendance(
            a,
            &[("row", row("Y", "B", 1, 1)), ("row", row("Z", "C", 0, 1))],
            4
        )
        .is_err());
    assert!(s.summaries(b).is_err());
    drop(s);
    assert!(ScopedStore::open_private(&f.0, b)
        .unwrap()
        .summaries(b)
        .unwrap()
        .is_empty());
    assert_eq!(
        ScopedStore::open_private(&f.0, a)
            .unwrap()
            .summaries(a)
            .unwrap()
            .len(),
        1
    );
}
#[test]
fn dashboard_reads_joined_real_rows_only_and_keeps_unknown_result_values() {
    let f = Fixture::new();
    let c = Connection::open(f.db()).unwrap();
    c.execute_batch(ROOM_V2).unwrap();
    c.execute(INSERT, []).unwrap();
    c.execute_batch("INSERT INTO slots(subjectId,dayOfWeek,startMin,endMin,room,teacher,teacherCode,groupName,type,source,updatedAt) VALUES(77,1,600,660,'B01','Demo Teacher','T1','Group A','Lab','fixture',1);
 INSERT INTO assessments(subjectId,name,marks,maxMarks,date,type,source,updatedAt) VALUES(77,'Test',0,20,'2025-04-01','Lab','fixture',1);
 INSERT INTO semester_results(semester,subjectName,code,grade,gradePoint,credits,source,updatedAt) VALUES(2,'Methods','','',-1,-1,'fixture',1),(3,'Physics','PHY','F',0,2,'fixture',2);
 INSERT INTO module_items(kind,title,body,date,amount,paid,status,extra,source,updatedAt) VALUES('notices','A notice','Synthetic notice','2026-01-01',0,0,'','','fixture',2);").unwrap();
    drop(c);
    let s = Store::open(f.db()).unwrap();
    let t = s.timetable().unwrap();
    assert_eq!(
        (
            t[0].subject_id,
            t[0].room.as_str(),
            t[0].teacher_code.as_str()
        ),
        (77, "B01", "T1")
    );
    let m = s.marks().unwrap();
    assert_eq!((m[0].earned, m[0].maximum), (Some(0.0), Some(20.0)));
    let r = s.results().unwrap();
    assert_eq!(
        (r[0].grade.as_ref(), r[0].points, r[0].credits),
        (None, None, None)
    );
    assert_eq!(r[1].points, Some(0.0));
    assert_eq!(s.module_items("notices").unwrap().len(), 1);
    assert!(s.module_items("fees").unwrap().is_empty());
}

#[test]
fn two_same_number_but_unrecognized_databases_are_not_rewritten() {
    for init in [
        "CREATE TABLE other_service(id);PRAGMA user_version=2",
        "CREATE TABLE extra(id)",
    ] {
        let f = Fixture::new();
        let c = Connection::open(f.db()).unwrap();
        if init.contains("extra") {
            c.execute_batch(ROOM_V2).unwrap();
        }
        c.execute_batch(init).unwrap();
        drop(c);
        assert!(Store::open(f.db()).is_err());
        let c = Connection::open(f.db()).unwrap();
        assert_eq!(
            c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM sqlite_master WHERE name IN ('other_service','extra')",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
    }
}
#[test]
fn filename_per_bound_account_uses_seven_table_v2_not_an_upgrade_of_other_db() {
    let f = Fixture::new();
    let s = cu_store::ScopedStore::open_private(&f.0, [1; 16]).unwrap();
    drop(s);
    let path = fs::read_dir(&f.0)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|x| x.extension().is_some_and(|q| q == "db"))
        .unwrap();
    let db = Connection::open(path).unwrap();
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(db.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT IN ('room_master_table','sqlite_sequence')",[],|r|r.get::<_,i64>(0)).unwrap(),7);
    assert_eq!(
        db.query_row(
            "SELECT identity_hash FROM room_master_table WHERE id=42",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "85ca904adcb851df88441c6add0b0b5b"
    );
}
