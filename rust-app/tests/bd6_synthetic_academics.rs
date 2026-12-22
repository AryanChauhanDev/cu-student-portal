//! Differential against bd6bf45's two frozen synthetic source fixtures.
//! No old Kotlin invoked: these are source-fixture contract comparisons, not a
//! shared WebKit/WebView execution or actual portal/device parity claim.
use cu_portal::account_alias::existing_binding;
use cu_portal::account_view::read_current;
use cu_portal::persistence::{capture_visible_attendance, store_section};
use cu_portal::section_review::SectionReviewSession;
use cu_portal::sync::{
    parse_profile_grid, parse_structured_table, Capture, Context, Record, Section, StudentScope,
};
use cu_store::{AttendanceInput, ScopedStore, SectionObservation};
use cu_ui_model::{Module, Route, SecuritySettings, Shell};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

#[path = "support/reviewed_cuims.rs"]
mod reviewed_cuims;
use reviewed_cuims::{visible_fixture, ORIGIN as OFFICIAL, STUDENT};

const SOURCE_BUNDLE: &str = include_str!("../../app/src/test/resources/browser-responses.json");
const VISIBLE_PAGES: &str = include_str!("../../app/src/test/resources/portal-pages.json");
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "cu-bd6-fixture-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            b.mode(0o700);
        }
        b.create(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn nested(source: &Value) -> Value {
    let outer: Value = serde_json::from_str(source.as_str().unwrap()).unwrap();
    let decoded: Value = serde_json::from_str(outer.as_str().unwrap()).unwrap();
    assert!(!decoded["truncated"].as_bool().unwrap());
    // These are captured on localhost by the baseline's offline WebKit fixture,
    // not official-origin evidence. Only the visible table is fed to the host
    // parser under a separately simulated context.
    assert_eq!(decoded["url"], "http://localhost/");
    decoded
}
fn table(rows: &Value) -> Vec<Vec<&str>> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|r| {
            r.as_array()
                .unwrap()
                .iter()
                .map(|cell| cell.as_str().unwrap())
                .collect()
        })
        .collect()
}
fn parse(
    section: Section,
    context: Context,
    cells: &[Vec<&str>],
    semester: Option<&str>,
) -> Capture {
    let tab: Vec<&[&str]> = cells.iter().map(Vec::as_slice).collect();
    match section {
        Section::Profile => parse_profile_grid(Some(Section::Profile), Some("TEST001"), &tab),
        Section::Attendance => {
            let owned: Vec<Vec<String>> = cells
                .iter()
                .map(|r| r.iter().map(|s| (*s).into()).collect())
                .collect();
            capture_visible_attendance(context, &owned).1
        }
        _ => parse_structured_table(section, Some(section), semester, tab[0], &tab[1..]),
    }
}
fn assert_rows(
    capture: Capture,
    section: Section,
    expected: usize,
) -> Vec<cu_portal::sync::VisibleRow> {
    match capture {
        Capture::Rows {
            rows,
            rejected_rows,
            limited,
        } => {
            assert_eq!(
                rows.len(),
                expected,
                "{} recognized row count ({} rejected)",
                section.label(),
                rejected_rows
            );
            assert_eq!(
                rejected_rows,
                0,
                "{} rejected valid pinned fixture rows",
                section.label()
            );
            assert!(!limited);
            rows
        }
        _ => panic!(
            "{} has no recognized response from the pinned fixture",
            section.label()
        ),
    }
}
fn section_key(section: Section) -> &'static str {
    match section {
        Section::Profile => "profile",
        Section::Attendance => "attendance",
        Section::Timetable => "timetable",
        Section::Marks => "marks",
        Section::Result => "result",
        Section::Syllabus => "syllabus",
        Section::DateSheet => "datesheet",
        Section::Notices => "notices",
        Section::Messages => "messages",
        Section::Fees => "fees",
        Section::Leaves => "leaves",
        Section::HostelMess => "hostel",
    }
}
fn decode_response(section: Section, context: Context, frozen: &Value) -> Capture {
    let j = nested(&frozen[section.label()]);
    assert_eq!(j["tables"].as_array().unwrap().len(), 1);
    let title = j["page_title"].as_str().unwrap();
    assert!(!title.is_empty());
    let observed_semester = if section == Section::Result {
        assert_eq!(j["semester_filter"], true);
        Some(
            j["semester"]
                .as_u64()
                .expect("explicit fixture semester")
                .to_string(),
        )
    } else {
        None
    };
    parse(
        section,
        context,
        &table(&j["tables"][0]),
        observed_semester.as_deref(),
    )
}
/// These fixed aliases describe only the pinned synthetic fixture columns.
/// The strict wire still validates all headers, account and row values.
fn reviewed_browser_fixture(section: Section, frozen: &Value) -> String {
    let decoded = nested(&frozen[section.label()]);
    let cells = table(&decoded["tables"][0]);
    let headers: Vec<_> = cells[0]
        .iter()
        .map(|h| match (section, *h) {
            (_, "Course Name" | "Course Title") => "Subject",
            (Section::Timetable, "Faculty Name") => "Teacher",
            (Section::Timetable, "Type") => "Class Type",
            (Section::Marks, "Exam") => "Exam Name",
            (Section::Marks, "Obtained") => "Marks Obtained",
            (Section::DateSheet, "Time") => "Exam Time",
            (Section::Notices, "Date") => "Posted Date",
            (Section::HostelMess, "Hostel Name") => "Hostel",
            (Section::HostelMess, "Room No") => "Details",
            (Section::Fees, "Amount") => "Total Amount",
            (_, other) => other,
        })
        .collect();
    let data: Vec<_> = cells[1..].iter().map(Vec::as_slice).collect();
    let semester = (section == Section::Result).then(|| {
        assert_eq!(decoded["semester_filter"], true);
        decoded["semester"].as_u64().unwrap().to_string()
    });
    visible_fixture(section, &headers, &data, semester.as_deref())
}
fn context() -> (StudentScope, Context) {
    let binding = StudentScope::from_local_binding([56; 16]).unwrap();
    (
        binding,
        Context::new(OFFICIAL, OFFICIAL, binding, 1).unwrap(),
    )
}

#[test]
fn all_twelve_pinned_sections_match_frozen_browser_and_visible_page_records() {
    let wire: Value = serde_json::from_str(SOURCE_BUNDLE).unwrap();
    let pages: Value = serde_json::from_str(VISIBLE_PAGES).unwrap();
    assert_eq!(wire.as_object().unwrap().len(), 12);
    assert_eq!(pages.as_object().unwrap().len(), 12);
    let (_, context) = context();
    for section in Section::ALL {
        let expected = if section == Section::Marks { 2 } else { 1 };
        let browser = assert_rows(decode_response(section, context, &wire), section, expected);
        let visible = assert_rows(
            parse(section, context, &table(&pages[section_key(section)]), None),
            section,
            expected,
        );
        assert!(
            browser == visible,
            "{} browser and direct synthetic rows did not preserve same semantic recording",
            section.label()
        );
        assert!(browser.iter().all(|row| row.record.section() == section));
        match &browser[0].record {
            Record::Profile(p) => {
                assert_eq!(p.name.as_deref(), Some("Sample Student"));
                assert_eq!(p.mentor.as_deref(), Some("Dr Example"));
                assert_eq!(p.course.as_deref(), Some("BSc"));
                assert_eq!(p.section.as_deref(), Some("A"));
            }
            Record::Attendance {
                attended,
                held,
                estimated,
                ..
            } => {
                assert_eq!((*attended, *held, *estimated), (8, 10, false));
            }
            Record::Module {
                module: cu_portal::sync::Module::Fees,
                amount,
                paid,
                due_amount,
                ..
            } => {
                assert_eq!(*amount, Some(1200.));
                assert_eq!((*paid, *due_amount), (None, None));
            }
            _ => {}
        }
    }
}

#[test]
fn eleven_representable_browser_sections_reopen_with_independent_receipts_and_scoped_ui() {
    let wire: Value = serde_json::from_str(SOURCE_BUNDLE).unwrap();
    let (_, context) = context();
    let temp = Temp::new();
    let mut receipts = Vec::new();
    let now = Instant::now();
    let mut review = SectionReviewSession::default();
    for (index, section) in Section::ALL.into_iter().enumerate() {
        let Some(store_kind) = store_section(section) else {
            assert_eq!(
                section,
                Section::Profile,
                "only profile is deliberately excluded from durable table comparison"
            );
            continue;
        };
        let at = 1000 + index as i64;
        let generation = index as u64 + 1;
        let expected = if section == Section::Marks { 2 } else { 1 };
        assert_rows(decode_response(section, context, &wire), section, expected);
        let raw = reviewed_browser_fixture(section, &wire);
        let preview = review.begin(section, OFFICIAL, generation, &raw, now).unwrap();
        assert_eq!(preview.lines.len(), expected, "{}", section.label());
        assert_eq!(preview.withheld, 0);
        assert!(preview.lines.iter().flatten().all(|value| !value.contains(STUDENT)));
        let receipt = review.confirm(section, OFFICIAL, generation, &raw, &temp.0, at, now).unwrap();
        assert_eq!((receipt.saved, receipt.offered, receipt.withheld), (expected, expected, 0));
        assert!(!receipt.cgpa_saved);
        receipts.push((store_kind, at, expected));
    }
    assert_eq!(receipts.len(), 11);
    let alias = existing_binding(&temp.0, STUDENT).unwrap().unwrap();
    let binding = StudentScope::from_local_binding(alias).unwrap();
    let db = ScopedStore::open_cuims_read_only(&temp.0, alias).unwrap();
    for (kind, at, expected) in receipts {
        assert_eq!(
            db.section_observation(alias, kind).unwrap(),
            SectionObservation::Saved {
                at,
                rows: Some(expected)
            }
        );
    }
    let mut shell = Shell::new();
    shell.set_rooted(false);
    shell.hydrate(
        SecuritySettings {
            setup_prompted: true,
            ..Default::default()
        },
        true,
    );
    assert!(shell.go(Route::Subjects));
    // A legacy room file may even contain historical rows labelled as portal
    // data. The official-only view rejects it for the same student regardless.
    let mut mixed = ScopedStore::open_private(&temp.0, alias).unwrap();
    mixed.commit_attendance(alias, &[("legacy-only", AttendanceInput {
        name: "Legacy-only fixture", code: "L001", attended: 10, total: 10,
    })], 3000).unwrap();
    assert_eq!(mixed.summaries(alias).unwrap().len(), 1);
    assert!(read_current(&mixed, &shell, binding).is_err());
    let subjects = read_current(&db, &shell, binding).unwrap();
    let rows = subjects.subjects.unwrap();
    assert_eq!(rows.len(), 1, "mixed legacy subjects must never leak into the new store");
    assert_eq!(
        (rows[0].name.as_str(), rows[0].attendance),
        ("Algorithms", Some((8, 10)))
    );
    assert!(subjects.marks.is_none());
    assert!(shell.go(Route::Timetable));
    let timetable = read_current(&db, &shell, binding).unwrap();
    let slot = &timetable.timetable.unwrap()[0];
    assert_eq!((slot.day.iso(), slot.start, slot.end), (1, 540, 590));
    assert_eq!(
        (
            slot.teacher.as_str(),
            slot.room.as_str(),
            slot.group.as_str()
        ),
        ("Sample Teacher", "A-2", "B")
    );
    assert!(shell.go(Route::Marks));
    let marks = read_current(&db, &shell, binding).unwrap();
    let mut earned: Vec<_> = marks
        .marks
        .unwrap()
        .into_iter()
        .map(|m| m.earned.unwrap() as i64)
        .collect();
    earned.sort();
    assert_eq!(earned, vec![7, 9]);
    assert!(shell.go(Route::Result));
    let result = read_current(&db, &shell, binding).unwrap();
    let grades = result.results.unwrap();
    assert_eq!(
        (
            grades[0].semester,
            grades[0].grade.as_str(),
            grades[0].points,
            grades[0].credits
        ),
        (Some(4), "A", Some(8.), Some(3))
    );
    assert!(
        result.cgpa.is_none(),
        "a semester grade is not a matching official CGPA"
    );
    assert!(shell.go(Route::Module(Module::Fees)));
    let fees = read_current(&db, &shell, binding).unwrap().modules.unwrap();
    assert_eq!(
        (
            fees[0].title.as_str(),
            fees[0].amount_paise,
            fees[0].paid_paise
        ),
        ("Tuition", Some(120_000), None)
    );
    let foreign = StudentScope::from_local_binding([12; 16]).unwrap();
    assert!(read_current(&db, &shell, foreign).is_err());
    shell.signed_out();
    assert!(read_current(&db, &shell, binding).is_err());
}

#[test]
fn visible_fee_pairs_and_due_only_make_it_through_real_adapter_without_invention() {
    let t = Temp::new();
    let (_, ctx) = context();
    let grid = vec![
        vec!["Fee Type", "Total Amount", "Paid Amount", "Balance"],
        vec!["Fixture A", "", "", "0.00"],
        vec!["Fixture B", "125.00", "", "20.50"],
        vec!["Fixture C", "", "12.00", "0.00"],
    ];
    assert_rows(parse(Section::Fees, ctx, &grid, None), Section::Fees, 3);
    let rows: Vec<_> = grid[1..].iter().map(Vec::as_slice).collect();
    let raw = visible_fixture(
        Section::Fees,
        &["Fee Type", "Total Amount", "Paid Amount", "Due Amount"],
        &rows,
        None,
    );
    let mut review = SectionReviewSession::default();
    let now = Instant::now();
    let preview = review.begin(Section::Fees, OFFICIAL, 1, &raw, now).unwrap();
    assert_eq!(preview.lines.len(), 3);
    assert_eq!(existing_binding(&t.0, STUDENT).unwrap(), None);
    let receipt = review.confirm(Section::Fees, OFFICIAL, 1, &raw, &t.0, 1, now).unwrap();
    assert_eq!((receipt.saved, receipt.offered, receipt.withheld), (3, 3, 0));
    let alias = existing_binding(&t.0, STUDENT).unwrap().unwrap();
    let scope = StudentScope::from_local_binding(alias).unwrap();
    let db = ScopedStore::open_cuims_read_only(&t.0, alias).unwrap();
    let mut shell = Shell::new();
    shell.set_rooted(false);
    shell.hydrate(
        SecuritySettings {
            setup_prompted: true,
            ..Default::default()
        },
        true,
    );
    assert!(shell.go(Route::Module(Module::Fees)));
    let rows = read_current(&db, &shell, scope).unwrap().modules.unwrap();
    let look = |title: &str| {
        let r = rows.iter().find(|x| x.title == title).unwrap();
        (r.amount_paise, r.paid_paise, r.recorded_due_paise)
    };
    assert_eq!(look("Fixture A"), (None, None, Some(0)));
    assert_eq!(look("Fixture B"), (Some(12500), None, Some(2050)));
    assert_eq!(look("Fixture C"), (None, Some(1200), Some(0)));
}
