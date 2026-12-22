use cu_portal::{account_view::read_current, sync::StudentScope};
use cu_store::{AttendanceInput, ScopedStore};
use cu_ui_model::{Route, SecuritySettings, Shell};
#[test]
fn real_persisted_course_requires_same_account_and_visible_unlocked_view() {
    let temp = std::env::temp_dir().join(format!(
        "cu-preview-view-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&temp).unwrap();
    let bind = [42; 16];
    let same = StudentScope::from_local_binding(bind).unwrap();
    let other = StudentScope::from_local_binding([7; 16]).unwrap();
    let mut store = ScopedStore::open_cuims_private(&temp, bind).unwrap();
    store
        .commit_attendance(
            bind,
            &[(
                "one",
                AttendanceInput {
                    name: "Synthetic networks",
                    code: "T1",
                    attended: 0,
                    total: 4,
                },
            )],
            100,
        )
        .unwrap();
    let mut legacy = ScopedStore::open_private(&temp, bind).unwrap();
    let local = cu_store::ManualRecord::Module {
        kind: "syllabus".into(),
        title: "T1: Local syllabus entry".into(),
        body: "An actual saved legacy fixture row".into(),
        date: "".into(),
        amount: None,
        paid: None,
        status: "".into(),
        extra: "".into(),
    };
    legacy.save_manual(bind, None, &local, 101).unwrap();
    drop(store);
    let store = ScopedStore::open_cuims_read_only(&temp, bind).unwrap();
    let mut shell = Shell::new();
    assert!(read_current(&store, &shell, same).is_err());
    shell.set_rooted(false);
    shell.hydrate(
        SecuritySettings {
            pin_enabled: true,
            setup_prompted: true,
            ..Default::default()
        },
        true,
    );
    assert!(read_current(&store, &shell, same).is_err());
    assert!(shell.unlock_verified());
    assert!(read_current(&store, &shell, other).is_err());
    let v = read_current(&store, &shell, same).unwrap();
    assert_eq!(v.subjects.unwrap()[0].attendance, Some((0, 4)));
    assert!(v.cgpa.is_none());
    assert!(v.marks.is_none());
    assert!(shell.go(Route::Marks));
    let m = read_current(&store, &shell, same).unwrap();
    assert!(m.subjects.is_none());
    assert!(m.marks.is_none());
    assert_eq!(
        m.local.marks_roster,
        Some(vec![(1, "Synthetic networks".into(), "T1".into())])
    );
    assert_eq!(m.local.saved_assessments, Some(0)); // local count, no invented official empty receipt
    assert_eq!(m.local.marks_syllabus, Some(Vec::new()));
    assert!(read_current(&legacy, &shell, same).is_err());
    assert_eq!(legacy.module_items(bind, "syllabus").unwrap().len(), 1);
    assert!(read_current(&store, &shell, other).is_err());
    shell.signed_out();
    assert!(read_current(&store, &shell, same).is_err());
    drop(store);
    drop(legacy);
    std::fs::remove_dir_all(temp).unwrap();
}
