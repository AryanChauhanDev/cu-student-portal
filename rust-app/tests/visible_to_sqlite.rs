use cu_portal::{
    account_alias::existing_binding,
    academics::Attendance,
    section_review::{Error, SectionReviewSession},
    sync::{Section, StudentScope},
};
use cu_store::ScopedStore;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

#[path = "support/reviewed_cuims.rs"]
mod reviewed_cuims;
use reviewed_cuims::{visible_fixture, ORIGIN, STUDENT};

static ID: AtomicU64 = AtomicU64::new(1);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "cu-rust-workflow-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn actual_commit_reopen_forecast_and_wrong_account_boundary() {
    let temp = Temp::new();
    let other_binding = [2; 16];
    let other = StudentScope::from_local_binding(other_binding).unwrap();
    let now = Instant::now();
    let mut review = SectionReviewSession::default();
    let raw = visible_fixture(
        Section::Attendance,
        &["Subject", "Course Code", "Present", "Total", "Attendance %"],
        &[
            &["Algorithms", "CS101", "8", "10", "80%"],
            &["Systems", "", "27", "34", "79.4%"],
            &["Unknown", "", "", "", "90%"],
        ],
        None,
    );
    let staged = review.begin(Section::Attendance, ORIGIN, 7, &raw, now).unwrap();
    assert_eq!(existing_binding(&temp.0, STUDENT).unwrap(), None);
    assert!(staged.lines.iter().flatten().all(|v| !v.contains(STUDENT)));
    assert_eq!((staged.lines.len(), staged.withheld), (2, 1));
    let receipt = review.confirm(Section::Attendance, ORIGIN, 7, &raw, &temp.0, 1_000, now).unwrap();
    assert_eq!((receipt.saved, receipt.offered, receipt.withheld), (2, 2, 1));

    let alias = existing_binding(&temp.0, STUDENT).unwrap().unwrap();
    let reopened = ScopedStore::open_cuims_read_only(&temp.0, alias).unwrap();
    assert!(reopened.summaries(other.storage_binding()).is_err());
    let data = reopened.summaries(alias).unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(data[0].code, "CS101");
    assert_eq!(data[1].code, "");
    let predicted = Attendance::new(
        data[1].attended.try_into().unwrap(),
        data[1].total.try_into().unwrap(),
    )
    .unwrap()
    .forecast(75)
    .unwrap();
    assert_eq!(predicted.can_miss, 2);
    assert!(ScopedStore::open_cuims_read_only(&temp.0, other_binding)
        .unwrap()
        .summaries(other_binding)
        .unwrap()
        .is_empty());
}

#[test]
fn changed_document_never_writes_old_review_to_sqlite() {
    let temp = Temp::new();
    let mut review = SectionReviewSession::default();
    let now = Instant::now();
    let raw = visible_fixture(
        Section::Attendance,
        &["Subject", "Present", "Total"],
        &[&["Networks", "0", "10"]],
        None,
    );
    review.begin(Section::Attendance, ORIGIN, 1, &raw, now).unwrap();
    assert_eq!(
        review.confirm(Section::Attendance, ORIGIN, 2, &raw, &temp.0, 100, now),
        Err(Error::Stale)
    );
    assert_eq!(existing_binding(&temp.0, STUDENT).unwrap(), None);
    assert!(std::fs::read_dir(&temp.0).unwrap().next().is_none());
}

#[test]
fn structured_sections_commit_to_disk_and_visible_pages_read_only_the_current_account() {
    use cu_portal::account_view::read_current;
    use cu_ui_model::{Module, Route, SecuritySettings, Shell};
    let temp = Temp::new();
    let now = Instant::now();
    let mut review = SectionReviewSession::default();
    let sets: &[(Section, Option<&str>, &[&str], &[&str])] = &[
        (
            Section::Marks,
            None,
            &["Max Marks", "Subject", "Exam Name", "Marks Obtained"],
            &["20", "Synthetic Art", "Quiz", "0"],
        ),
        (
            Section::Timetable,
            None,
            &["Day", "Time Slot", "Subject", "Room"],
            &["Sunday", "9:30 AM – 10:20 AM", "Synthetic Art", "B12"],
        ),
        (
            Section::Result,
            Some("3"),
            &["Subject", "Grade", "Credits"],
            &["Synthetic Art", "B", "2"],
        ),
        (
            Section::Messages,
            None,
            &["Subject", "Message", "Received Date"],
            &["Synthetic reminder", "Bring notes", "2026-06-22"],
        ),
    ];
    for (i, (sec, sel, h, r)) in sets.iter().enumerate() {
        let generation = i as u64 + 1;
        let raw = visible_fixture(*sec, h, &[*r], *sel);
        let preview = review.begin(*sec, ORIGIN, generation, &raw, now).unwrap();
        assert_eq!(preview.lines.len(), 1, "{}", sec.label());
        let receipt = review.confirm(*sec, ORIGIN, generation, &raw, &temp.0, 1234 + i as i64, now).unwrap();
        assert_eq!((receipt.saved, receipt.offered, receipt.withheld), (1, 1, 0));
    }
    // A scoped assessment cannot silently merge with the earlier unscoped row.
    let raw = visible_fixture(Section::Marks, sets[0].2, &[sets[0].3], Some("4"));
    review.begin(Section::Marks, ORIGIN, 5, &raw, now).unwrap();
    assert_eq!(
        review.confirm(Section::Marks, ORIGIN, 5, &raw, &temp.0, 1239, now),
        Err(Error::NotSaved)
    );
    let b = existing_binding(&temp.0, STUDENT).unwrap().unwrap();
    let s = StudentScope::from_local_binding(b).unwrap();
    let reopened = ScopedStore::open_cuims_read_only(&temp.0, b).unwrap();
    let mut shell = Shell::new();
    shell.set_rooted(false);
    shell.hydrate(
        SecuritySettings {
            setup_prompted: true,
            ..Default::default()
        },
        true,
    );
    for route in [
        Route::Marks,
        Route::Timetable,
        Route::Result,
        Route::Module(Module::Messages),
    ] {
        assert!(shell.go(route));
        let v = read_current(&reopened, &shell, s).unwrap();
        match route {
            Route::Marks => {
                let marks = v.marks.unwrap();
                assert_eq!(marks.len(), 1);
                assert_eq!(marks[0].earned, Some(0.));
                assert!(v.modules.is_none())
            }
            Route::Timetable => {
                let t = v.timetable.unwrap();
                assert_eq!(t[0].day.iso(), 7);
                assert_eq!(t[0].start, 570)
            }
            Route::Result => {
                let r = v.results.unwrap();
                assert_eq!(r[0].semester, Some(3));
                assert_eq!(r[0].points, None);
                assert_eq!(r[0].credits, Some(2));
                assert!(v.cgpa.is_none())
            }
            _ => assert_eq!(v.modules.unwrap()[0].body, "Bring notes"),
        }
    }
}
