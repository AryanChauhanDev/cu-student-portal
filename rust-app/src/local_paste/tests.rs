#![cfg(unix)]
use super::*;
use crate::account_alias::bind_confirmed;
use cu_store::{AttendanceInput, ManualKind};
use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf, time::Duration};

const RAW: &str = "Course Name\tCourse Code\tPresent\tTotal\nSynthetic Physics\tPHY101\t4\t5";
struct Temp(PathBuf);
impl Temp {
    fn private() -> Self {
        let token = next_token().unwrap().native_value();
        let dir =
            std::env::temp_dir().join(format!("cu-local-paste-{}-{token}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn active(s: &mut OfflineSession, root: &Path, now: Instant) {
    let code = s.request(now).unwrap();
    s.accept_verified_unlock(code, root, now).unwrap();
}
fn fixture() -> (Temp, [u8; 16], OfflineSession, Instant) {
    let temp = Temp::private();
    let alias = bind_confirmed(&temp.0, "TEST001").unwrap();
    drop(ScopedStore::open_private(&temp.0, alias).unwrap());
    let now = Instant::now();
    let mut unlocked = OfflineSession::new();
    let challenge = unlocked.request(now).unwrap();
    assert_eq!(
        unlocked.accept_verified_unlock(challenge, &temp.0, now),
        Err(crate::offline_session::OfflineError::PinSetupRequired)
    );
    assert!(unlocked.snapshot("home", &temp.0, now).is_err());
    // Explicit synthetic user decision under same simulated OS proof.
    unlocked.skip_pin_setup(&temp.0, challenge, now).unwrap();
    (temp, alias, unlocked, now)
}

#[test]
fn exact_native_action_ids_never_take_payloads_or_user_identifiers() {
    assert_eq!(
        local_paste_action("https://cu-preview.invalid/action/manual-import"),
        Some(LocalPasteAction::Open)
    );
    assert_eq!(
        local_paste_action("https://cu-preview.invalid/action/manual-import-confirm"),
        Some(LocalPasteAction::Confirm)
    );
    for url in [
        "https://cu-preview.invalid/action/manual-import?data=ignored",
        "https://cu-preview.invalid/action/manual-import-confirm#note",
        "https://cu-preview.invalid/action/manual-import-review/else",
        "https://students.cuchd.in/action/manual-import",
        "https://private@cu-preview.invalid/action/manual-import",
        "javascript:manual-import",
    ] {
        assert_eq!(local_paste_action(url), None);
    }
}

#[test]
fn explicit_review_makes_no_writes_and_one_confirm_preserves_official_attendance() {
    let (temp, alias, mut unlocked, now) = fixture();
    let mut db = ScopedStore::open_private(&temp.0, alias).unwrap();
    db.commit_attendance(
        alias,
        &[(
            "PHY101",
            AttendanceInput {
                name: "Official Physics",
                code: "PHY101",
                attended: 8,
                total: 10,
            },
        )],
        170,
    )
    .unwrap();
    let before = db.summaries(alias).unwrap();
    let old_stamp = db
        .section_observation(alias, cu_store::StoreSection::Attendance)
        .ok();
    let raw = format!("{RAW}\nChemistry Fixture\tCHM202\t0\t2");
    let mut service = LocalPasteSession::new();
    let preview = service
        .review(&mut unlocked, &temp.0, now, Section::Attendance, &raw)
        .unwrap();
    assert_eq!(preview.rows.len(), 2);
    assert_eq!(db.summaries(alias).unwrap(), before);
    let receipt = service
        .confirm(&mut unlocked, &temp.0, now, preview.token, 172)
        .unwrap();
    assert_eq!(
        receipt,
        LocalPasteResult {
            offered: 2,
            added: 1,
            preserved: 1,
            missing_subject: 0,
            rejected: 0
        }
    );
    let after = db.summaries(alias).unwrap();
    assert_eq!(after.len(), 2);
    assert!(after.iter().any(|row| row.code == "PHY101"
        && row.attended == 8
        && row.total == 10
        && row.source.starts_with("cuims")));
    assert!(after.iter().any(|row| row.code == "CHM202"
        && row.attended == 0
        && row.total == 2
        && row.source == "paste:v1"));
    assert_eq!(
        db.section_observation(alias, cu_store::StoreSection::Attendance)
            .ok(),
        old_stamp
    );
    assert_eq!(
        service.confirm(&mut unlocked, &temp.0, now, preview.token, 173),
        Err(LocalPasteError::StaleReview)
    );
}

#[test]
fn lease_renewal_expiry_wrong_token_and_cancellation_never_write() {
    let (temp, alias, mut unlocked, now) = fixture();
    let db = ScopedStore::open_private(&temp.0, alias).unwrap();
    let mut service = LocalPasteSession::new();
    let preview = service
        .review(&mut unlocked, &temp.0, now, Section::Attendance, RAW)
        .unwrap();
    let extra = now + Duration::from_secs(1);
    unlocked.lock();
    active(&mut unlocked, &temp.0, extra);
    assert_eq!(
        service.confirm(&mut unlocked, &temp.0, extra, preview.token, 182),
        Err(LocalPasteError::StaleReview)
    );
    let preview = service
        .review(&mut unlocked, &temp.0, extra, Section::Attendance, RAW)
        .unwrap();
    assert_eq!(
        service.confirm(
            &mut unlocked,
            &temp.0,
            extra,
            PasteReviewToken(preview.token.0 + 1),
            183
        ),
        Err(LocalPasteError::StaleReview)
    );
    let preview = service
        .review(&mut unlocked, &temp.0, extra, Section::Attendance, RAW)
        .unwrap();
    service.invalidate();
    assert_eq!(
        service.confirm(&mut unlocked, &temp.0, extra, preview.token, 184),
        Err(LocalPasteError::StaleReview)
    );
    let preview = service
        .review(&mut unlocked, &temp.0, extra, Section::Attendance, RAW)
        .unwrap();
    assert_eq!(
        service.confirm(
            &mut unlocked,
            &temp.0,
            extra + Duration::from_secs(60),
            preview.token,
            185
        ),
        Err(LocalPasteError::Locked)
    );
    assert!(db.summaries(alias).unwrap().is_empty());
}

#[test]
fn paste_boundary_rejects_passwordlike_headers_and_percent_only_observation() {
    let suspicious = "Course Name\tPresent\tTotal\tPassword\nPhysics\t4\t5\tDO_NOT_READ";
    assert!(matches!(
        parse_paste(Section::Attendance, suspicious),
        Err(LocalPasteError::CredentialsNotAccepted)
    ));
    let (rows, rejected, _) =
        parse_paste(Section::Attendance, "Subject\tAttendance %\nPhysics\t80%").unwrap();
    assert!(rows.is_empty() && rejected == 1);
    assert!(matches!(
        parse_paste(Section::Attendance, &"X".repeat(MAX_PASTE_BYTES + 1)),
        Err(LocalPasteError::TooLarge)
    ));
    assert!(matches!(
        parse_paste(Section::Marks, "Course,Marks,Max\nSynthetic,9"),
        Err(LocalPasteError::Unrecognized)
    ));
}

#[test]
fn marks_require_existing_course_and_ambiguous_exam_values_are_not_imported() {
    let (temp, alias, mut unlocked, now) = fixture();
    let db = ScopedStore::open_private(&temp.0, alias).unwrap();
    let raw="Course Name,Course Code,Exam Name,Marks Obtained,Max Marks\nSynthetic Physics,PHY101,Quiz 1,0,5";
    let mut service = LocalPasteSession::new();
    let review = service
        .review(&mut unlocked, &temp.0, now, Section::Marks, raw)
        .unwrap();
    let miss = service
        .confirm(&mut unlocked, &temp.0, now, review.token, 190)
        .unwrap();
    assert_eq!((miss.added, miss.missing_subject), (0, 1));
    assert!(db
        .manual_rows(alias, ManualKind::Assessment)
        .unwrap()
        .is_empty());
    let attendance = service
        .review(&mut unlocked, &temp.0, now, Section::Attendance, RAW)
        .unwrap();
    service
        .confirm(&mut unlocked, &temp.0, now, attendance.token, 191)
        .unwrap();
    let ambiguous = format!("{raw}\nSynthetic Physics,PHY101,Quiz 1,2,5");
    assert!(matches!(
        service.review(&mut unlocked, &temp.0, now, Section::Marks, &ambiguous),
        Err(LocalPasteError::Unrecognized)
    ));
    let review = service
        .review(&mut unlocked, &temp.0, now, Section::Marks, raw)
        .unwrap();
    let saved = service
        .confirm(&mut unlocked, &temp.0, now, review.token, 192)
        .unwrap();
    assert_eq!(saved.added, 1);
    assert!(
        matches!(&db.manual_rows(alias,ManualKind::Assessment).unwrap()[0].record,
        cu_store::ManualRecord::Assessment {earned,date,..} if *earned==0.0 && date.is_empty())
    );
}

#[test]
fn quoted_fee_zero_is_distinct_from_unknown_and_duplicate_merge_preserves_row() {
    let (temp, alias, mut unlocked, now) = fixture();
    let db = ScopedStore::open_private(&temp.0, alias).unwrap();
    let local="Fee Type,Total Amount,Paid Amount,Due Date\n\"Fixture, Tuition\",\"1,200.00\",0,2027-01-01";
    let mut service = LocalPasteSession::new();
    let review = service
        .review(&mut unlocked, &temp.0, now, Section::Fees, local)
        .unwrap();
    let saved = service
        .confirm(&mut unlocked, &temp.0, now, review.token, 193)
        .unwrap();
    assert_eq!(saved.added, 1);
    assert!(
        matches!(&db.manual_rows(alias,ManualKind::Module).unwrap()[0].record,
        cu_store::ManualRecord::Module {title,amount,paid,..}
          if title=="Fixture, Tuition" && *amount==Some(1200.0) && *paid==Some(0.0))
    );
    let review = service
        .review(&mut unlocked, &temp.0, now, Section::Fees, local)
        .unwrap();
    let saved = service
        .confirm(&mut unlocked, &temp.0, now, review.token, 194)
        .unwrap();
    assert_eq!((saved.added, saved.preserved), (0, 1));
}

#[test]
fn reviewed_paste_store_rejects_wrong_binding_and_rolls_back_on_real_sql_failure() {
    let (temp, alias, _, _) = fixture();
    let held = vec![
        PasteRow::Module {
            kind: "notices".into(),
            title: "First Fixture".into(),
            date: "".into(),
            details: "".into(),
            amount: None,
            paid: None,
            due: None,
            status: "".into(),
        },
        PasteRow::Module {
            kind: "notices".into(),
            title: "Fault Fixture".into(),
            date: "".into(),
            details: "".into(),
            amount: None,
            paid: None,
            due: None,
            status: "".into(),
        },
    ];
    let db_name = alias
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let sqlite = rusqlite::Connection::open(temp.0.join(format!("academic-{db_name}.db"))).unwrap();
    let mut session = ScopedStore::open_existing_for_paste(&temp.0, alias).unwrap();
    sqlite
        .execute_batch(
            "CREATE TRIGGER fail_named_fixture BEFORE INSERT ON module_items
        WHEN NEW.title='Fault Fixture' BEGIN SELECT RAISE(ABORT,'fixture rollback'); END;",
        )
        .unwrap();
    assert!(session.merge_reviewed_paste([22; 16], &held, 300).is_err());
    assert!(session.merge_reviewed_paste(alias, &held, 300).is_err());
    assert!(session
        .manual_rows(alias, ManualKind::Module)
        .unwrap()
        .is_empty());
    assert!(ScopedStore::open_existing_for_paste(&temp.0, [22; 16]).is_err());
    assert!(ScopedStore::open_existing_for_paste(&temp.0, alias).is_err());
}

#[test]
fn pinned_combined_attendance_label_preserves_explicit_code_counts_and_zero() {
    let raw = "Subject Code and Name\tTotal Classes Conducted\tAbsent Lectures\tAttendance (%)\nCS101: Algorithms\t20\t4\t80%\nCS102: Physics\t0\t0\t0%";
    let (rows, rejected, _) = parse_paste(Section::Attendance, raw).unwrap();
    assert_eq!(rejected, 0);
    assert!(
        matches!(&rows[0],PasteRow::Attendance {subject,attended:16,total:20} if subject.code=="CS101" && subject.title=="Algorithms")
    );
    assert!(
        matches!(&rows[1],PasteRow::Attendance {subject,attended:0,total:0} if subject.code=="CS102")
    );
}
