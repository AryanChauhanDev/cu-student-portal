//! Desktop test driver only. Refuses every nonempty directory; not packaged in the app.
use cu_store::{AcademicInput, AttendanceInput, ScopedStore, StoreSection};

fn main() {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    if a.len() != 2 || a[0] != "--synthetic-empty-root" {
        std::process::exit(2);
    }
    let p = std::path::Path::new(&a[1]);
    assert!(p.is_absolute() && p.is_dir() && p.read_dir().unwrap().next().is_none());
    let b = cu_portal::account_alias::bind_confirmed(p, "QAEDITORFIXTURE01").unwrap();
    let mut legacy = ScopedStore::open_private(p, b).unwrap();
    legacy.commit_attendance(b, &[("old", AttendanceInput {
        name: "Preserved legacy fixture",
        code: "OLD001",
        attended: 1,
        total: 3,
    })], 1).unwrap();
    let mut official = ScopedStore::open_cuims_private(p, b).unwrap();
    official.commit_attendance(b, &[("fixture", AttendanceInput {
        name: "Official fixture",
        code: "QAF001",
        attended: 9,
        total: 10,
    })], 1).unwrap();
    official.commit_rows(b, StoreSection::DateSheet, &[("exam", AcademicInput::Module {
        title: "Official fixture exam",
        body: "",
        date: "2024-03-01",
        amount: None,
        paid: None,
        status: "",
    })], 2).unwrap();
}
