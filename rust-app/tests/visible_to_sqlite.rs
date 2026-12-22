use cu_portal::academics::Attendance;
use cu_portal::persistence::{capture_visible_attendance, AttendanceStore};
use cu_portal::sync::{Advance, Context, Coordinator, Mode, Outcome, Section, StudentScope};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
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
fn grid(lines: &[&[&str]]) -> Vec<Vec<String>> {
    lines
        .iter()
        .map(|r| r.iter().map(|s| s.to_string()).collect())
        .collect()
}
fn context(s: StudentScope, doc: u64) -> Context {
    Context::new(
        "https://students.cuchd.in",
        "https://students.cuchd.in",
        s,
        doc,
    )
    .unwrap()
}

#[test]
fn actual_commit_reopen_forecast_and_wrong_account_boundary() {
    let temp = Temp::new();
    let a = [1; 16];
    let b = [2; 16];
    let student = StudentScope::from_local_binding(a).unwrap();
    let other = StudentScope::from_local_binding(b).unwrap();
    let doc = context(student, 7);
    let mut coord = Coordinator::new(student, Mode::ReviewCurrentPage(Section::Attendance));
    let mut store = AttendanceStore::open(&temp.0, a, 1_000).unwrap();
    let req = coord.request(doc).unwrap();
    let table = grid(&[
        &[
            "Course Name",
            "Course Code",
            "Present",
            "Total",
            "Attendance %",
        ],
        &["Algorithms", "CS101", "8", "10", "80%"],
        &["Systems", "", "27", "34", "79.4%"],
        &["Unknown", "", "", "", "90%"],
    ]);
    let (origin, cap) = capture_visible_attendance(doc, &table);
    assert_eq!(coord.receive(req, origin, cap), Ok(Advance::ReadyToSave));
    assert!(store.summaries(student).unwrap().is_empty());
    assert_eq!(coord.review(Section::Attendance).unwrap().len(), 2);
    coord.commit(doc, &mut store).unwrap();
    assert_eq!(
        coord.outcome(Section::Attendance),
        Some(Outcome::Partial {
            saved: 2,
            offered: 2
        })
    );
    assert!(!coord.copyable_status().contains("Algorithms"));
    drop(store);
    let reopened = AttendanceStore::open(&temp.0, a, 1_001).unwrap();
    assert!(reopened.summaries(other).is_err());
    let data = reopened.summaries(student).unwrap();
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
    assert!(AttendanceStore::open(&temp.0, b, 1_002)
        .unwrap()
        .summaries(other)
        .unwrap()
        .is_empty());
}
#[test]
fn changed_document_never_writes_old_review_to_sqlite() {
    let temp = Temp::new();
    let binding = [3; 16];
    let s = StudentScope::from_local_binding(binding).unwrap();
    let mut db = AttendanceStore::open(&temp.0, binding, 100).unwrap();
    let mut c = Coordinator::new(s, Mode::ReviewCurrentPage(Section::Attendance));
    let d = context(s, 1);
    let req = c.request(d).unwrap();
    let (d, cap) = capture_visible_attendance(
        d,
        &grid(&[&["Subject", "Present", "Total"], &["Networks", "0", "10"]]),
    );
    c.receive(req, d, cap).unwrap();
    assert!(c.commit(context(s, 2), &mut db).is_err());
    assert!(db.summaries(s).unwrap().is_empty());
}
#[test]
fn structured_sections_commit_to_disk_and_visible_pages_read_only_the_current_account() {
    use cu_portal::account_view::read_current;
    use cu_portal::persistence::AcademicStore;
    use cu_portal::sync::{parse_structured_table, Capture};
    use cu_store::ScopedStore;
    use cu_ui_model::{Module, Route, SecuritySettings, Shell};
    let temp = Temp::new();
    let b = [5; 16];
    let s = StudentScope::from_local_binding(b).unwrap();
    let page = context(s, 19);
    let mut db = AcademicStore::open(&temp.0, b, 1234).unwrap();
    fn run(
        db: &mut AcademicStore,
        s: StudentScope,
        page: Context,
        sec: Section,
        data: Capture,
    ) -> Option<Outcome> {
        let mut c = Coordinator::new(s, Mode::ReviewCurrentPage(sec));
        let req = c.request(page).unwrap();
        c.receive(req, page, data).unwrap();
        c.commit(page, db).unwrap();
        c.outcome(sec)
    }
    let sets: &[(Section, Option<&str>, &[&str], &[&str])] = &[
        (
            Section::Marks,
            None,
            &["Max Marks", "Course Title", "Exam Name", "Marks Obtained"],
            &["20", "Synthetic Art", "Quiz", "0"],
        ),
        (
            Section::Timetable,
            None,
            &["Weekday", "Time Slot", "Course Name", "Room"],
            &["Sunday", "9:30 AM – 10:20 AM", "Synthetic Art", "B12"],
        ),
        (
            Section::Result,
            Some("Semester 3"),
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
    for (sec, sel, h, r) in sets {
        let cap = parse_structured_table(*sec, Some(*sec), *sel, h, &[*r]);
        assert_eq!(
            run(&mut db, s, page, *sec, cap),
            Some(Outcome::Saved { rows: 1 }),
            "{}",
            sec.label()
        );
    }
    // Semesters can't be silently discarded on a save to a schema without one.
    let cap = parse_structured_table(
        Section::Marks,
        Some(Section::Marks),
        Some("Semester 4"),
        sets[0].2,
        &[sets[0].3],
    );
    assert_eq!(
        run(&mut db, s, page, Section::Marks, cap),
        Some(Outcome::UnconfirmedSave)
    );
    drop(db);
    let reopened = ScopedStore::open_private(&temp.0, b).unwrap();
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
