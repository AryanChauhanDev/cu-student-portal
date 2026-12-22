//! Host-only acceptance of the real explicit review API and reopened SQLite.
//! All captured rows and UID-like labels are synthetic. No browser/network/device.
use cu_portal::account_alias::{existing_binding, AliasError};
use cu_portal::manual_review::AttendanceReviewSession;
use cu_store::{ScopedStore, SectionObservation, StoreSection};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const A: &str = "QA0000001";
const B: &str = "QA0000002";
const ORIGIN: &str = "https://students.cuchd.in";
const OTHER_OFFICIAL_ORIGIN: &str = "https://uims.cuchd.in";
const REV: u64 = 17;
const FIRST: i64 = 1_760_000_000;
const LATER: i64 = FIRST + 100;
static NEXT: AtomicU64 = AtomicU64::new(1);

struct FixtureDir(PathBuf);
impl FixtureDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "cu-review-acceptance-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut dir = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            dir.mode(0o700);
        }
        dir.create(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for FixtureDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(uid: &str, attended: &str, include_unverifiable: bool) -> String {
    let percentage = if attended == "8" { "80%" } else { "90%" };
    let mut rows = vec![
        vec!["Synthetic Art", attended, "10", percentage],
        vec!["Synthetic Science", "0", "5", "0%"],
    ];
    if include_unverifiable {
        rows.push(vec!["Synthetic Unverified", "7", "10", "90%"]);
    }
    serde_json::json!({
        "ok": true,
        "origin": ORIGIN,
        "studentUid": uid,
        "tables": [{"headers": ["Subject", "Present", "Total", "Attendance %"], "rows": rows}],
        "truncated": false,
        "rejectedRows": 0
    })
    .to_string()
}

fn snapshot(root: &Path, uid: &str) -> Option<(Vec<(String, i64, i64)>, SectionObservation)> {
    let alias = match existing_binding(root, uid) {
        Ok(Some(alias)) => alias,
        Ok(None) | Err(AliasError::DifferentAccount) => return None,
        Err(error) => panic!("synthetic alias lookup failed: {error:?}"),
    };
    let reopened = ScopedStore::open_cuims_read_only(root, alias).unwrap();
    let mut values: Vec<_> = reopened
        .summaries(alias)
        .unwrap()
        .into_iter()
        .map(|row| (row.name, row.attended, row.total))
        .collect();
    values.sort();
    let observation = reopened
        .section_observation(alias, StoreSection::Attendance)
        .unwrap();
    Some((values, observation))
}

fn begin_and_assert_review(session: &mut AttendanceReviewSession, fixture: &str, rows: usize) {
    let review = session.begin(fixture, ORIGIN, REV).unwrap();
    assert_eq!(
        review.rows.len(),
        rows,
        "only reviewable summaries should be shown"
    );
}

fn seed(scope: &Path) {
    let normal = fixture(A, "8", false);
    let mut session = AttendanceReviewSession::new();
    begin_and_assert_review(&mut session, &normal, 2);
    let result = session.confirm(&normal, ORIGIN, REV, scope, FIRST).unwrap();
    assert_eq!((result.saved, result.offered, result.withheld), (2, 2, 0));
}
fn expected_saved() -> Option<(Vec<(String, i64, i64)>, SectionObservation)> {
    Some((
        vec![
            ("Synthetic Art".into(), 8, 10),
            ("Synthetic Science".into(), 0, 5),
        ],
        SectionObservation::Saved {
            at: FIRST,
            rows: Some(2),
        },
    ))
}

#[test]
fn review_precedes_write_and_fresh_confirmation_persists_exact_rows_and_count() {
    let temp = FixtureDir::new();
    let root = temp.path();
    let reviewed = fixture(A, "8", true);
    let mut session = AttendanceReviewSession::new();
    let review = session.begin(&reviewed, ORIGIN, REV).unwrap();
    assert_eq!(review.rows.len(), 2);
    assert_eq!(review.withheld, 1);
    assert!(
        snapshot(root, A).is_none(),
        "review created an account or wrote before confirmation"
    );
    let wrapped = serde_json::to_string(&reviewed).unwrap();
    let receipt = session.confirm(&wrapped, ORIGIN, REV, root, FIRST).unwrap();
    assert_eq!(
        (receipt.saved, receipt.offered, receipt.withheld),
        (2, 2, 1)
    );
    assert!(
        snapshot(root, A) == expected_saved(),
        "reopened database has wrong rows or observation"
    );
    assert!(snapshot(root, B).is_none());
    assert!(
        session
            .confirm(&reviewed, ORIGIN, REV, root, LATER)
            .is_err(),
        "confirmation replay wrote again"
    );
    assert!(
        snapshot(root, A) == expected_saved(),
        "confirmation replay changed data or observation"
    );
}

#[test]
fn changed_student_document_origin_or_visible_payload_never_modifies_disk() {
    let reviewed = fixture(A, "8", false);
    let cases = [
        ("changed student", fixture(B, "8", false), ORIGIN, REV),
        ("next document", reviewed.clone(), ORIGIN, REV + 1),
        (
            "other official origin",
            reviewed.replace(ORIGIN, OTHER_OFFICIAL_ORIGIN),
            OTHER_OFFICIAL_ORIGIN,
            REV,
        ),
        (
            "changed valid row on same document",
            fixture(A, "9", false),
            ORIGIN,
            REV,
        ),
        ("changed withheld rows", fixture(A, "8", true), ORIGIN, REV),
    ];
    for (why, fresh, origin, rev) in cases {
        let temp = FixtureDir::new();
        let root = temp.path();
        seed(root);
        let mut session = AttendanceReviewSession::new();
        begin_and_assert_review(&mut session, &reviewed, 2);
        assert!(
            session.confirm(&fresh, origin, rev, root, LATER).is_err(),
            "{why}"
        );
        assert!(snapshot(root, A) == expected_saved(), "{why} changed disk");
        assert!(snapshot(root, B).is_none(), "{why} created another account");
        assert!(
            session
                .confirm(&reviewed, ORIGIN, REV, root, LATER)
                .is_err(),
            "{why} left old authorization consumable"
        );
        assert!(
            snapshot(root, A) == expected_saved(),
            "{why} replay changed disk"
        );
    }
}

#[test]
fn ambiguous_row_mapping_does_not_partially_update_existing_records() {
    let temp = FixtureDir::new();
    let root = temp.path();
    seed(root);
    // Both rows have different wire identities, but would resolve to the
    // same legacy database subject. Either refusing review or rejecting the
    // whole save is safe; partial persistence or a false receipt is not.
    let duplicated = serde_json::json!({
        "ok": true, "origin": ORIGIN, "studentUid": A, "truncated": false, "rejectedRows": 0,
        "tables": [{
            "headers": ["Subject", "Course Code", "Present", "Total"],
            "rows": [["Synthetic Art", "", "6", "10"], ["Synthetic Art", "QA01", "8", "10"]]
        }]
    })
    .to_string();
    let mut session = AttendanceReviewSession::new();
    if session.begin(&duplicated, ORIGIN, REV).is_ok() {
        assert!(session
            .confirm(&duplicated, ORIGIN, REV, root, LATER)
            .is_err());
    }
    assert!(
        snapshot(root, A) == expected_saved(),
        "ambiguous row mapping partly updated database"
    );
    assert!(session
        .confirm(&duplicated, ORIGIN, REV, root, LATER)
        .is_err());
}

#[test]
fn truncated_or_missing_capture_does_not_become_a_partial_save() {
    let temp = FixtureDir::new();
    let root = temp.path();
    let reviewed = fixture(A, "8", false);
    let mut truncated: serde_json::Value = serde_json::from_str(&reviewed).unwrap();
    truncated["truncated"] = serde_json::Value::Bool(true);
    let truncated = truncated.to_string();
    let no_result = r#"{"ok":false}"#;
    for incomplete in [&truncated, no_result] {
        let mut session = AttendanceReviewSession::new();
        assert!(session.begin(incomplete, ORIGIN, REV).is_err());
        assert!(snapshot(root, A).is_none());
        begin_and_assert_review(&mut session, &reviewed, 2);
        assert!(session
            .confirm(incomplete, ORIGIN, REV, root, FIRST)
            .is_err());
        assert!(snapshot(root, A).is_none());
        assert!(session
            .confirm(&reviewed, ORIGIN, REV, root, FIRST)
            .is_err());
    }
}

#[test]
fn cancel_lock_and_activity_teardown_leave_no_rows_or_alias() {
    let temp = FixtureDir::new();
    let reviewed = fixture(A, "8", false);
    for _scenario in ["cancel", "lock"] {
        let mute = FixtureDir::new();
        let mut live = AttendanceReviewSession::new();
        begin_and_assert_review(&mut live, &reviewed, 2);
        // Both UI actions take the same explicit invalidation boundary.
        live.invalidate();
        assert!(live
            .confirm(&reviewed, ORIGIN, REV, mute.path(), FIRST)
            .is_err());
        assert!(snapshot(mute.path(), A).is_none());
    }
    {
        let mut destroyed = AttendanceReviewSession::new();
        begin_and_assert_review(&mut destroyed, &reviewed, 2);
    }
    let mut recreated = AttendanceReviewSession::new();
    assert!(recreated
        .confirm(&reviewed, ORIGIN, REV, temp.path(), FIRST)
        .is_err());
    assert!(snapshot(temp.path(), A).is_none());
}

#[test]
fn withheld_absent_only_and_real_zero_of_zero_do_not_generate_a_percentage() {
    let temp = FixtureDir::new();
    let root = temp.path();
    let mut review = AttendanceReviewSession::new();
    let payload = |columns: &[&str], values: &[&str]| {
        serde_json::json!({
            "ok": true,
            "origin": ORIGIN,
            "studentUid": A,
            "tables": [{"headers": columns, "rows": [values]}],
            "truncated": false,
            "rejectedRows": 0
        })
        .to_string()
    };
    let absent_only = payload(
        &["Subject", "Total", "Absent"],
        &["Synthetic subject", "14", "1"],
    );
    assert!(review.begin(&absent_only, ORIGIN, REV).is_err());
    assert!(existing_binding(root, A).unwrap().is_none());

    let zero = payload(
        &["Subject", "Present", "Total"],
        &["Synthetic subject", "0", "0"],
    );
    assert_eq!(review.begin(&zero, ORIGIN, REV).unwrap().rows[0].2, 0);
    assert_eq!(review.confirm(&zero, ORIGIN, REV, root, FIRST).unwrap().saved, 1);
    assert_eq!(
        snapshot(root, A).unwrap().0,
        vec![("Synthetic subject".to_owned(), 0, 0)]
    );
    assert_eq!(cu_portal::academics::Attendance::new(0, 0).unwrap().percentage(), None);
}
