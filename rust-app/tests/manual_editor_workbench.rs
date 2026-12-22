//! Disposable both-provenance fixtures. Verify former editors and projections fail closed.
#![cfg(unix)]
use cu_portal::{account_view, manual_editor as e, note_editor, profile_editor, sync::StudentScope};
use cu_store::{
    AttendanceInput, ConfirmedProfileScope, ManualKind as K, ObservedProfile, ScopedPreferences,
    ScopedStore,
};
use cu_ui_model::{destination, path_for_route, LocalPhoto, Route, SecuritySettings, Shell};
use std::{os::unix::fs::DirBuilderExt, path::PathBuf, sync::atomic::{AtomicUsize, Ordering}};

const B: [u8; 16] = [17; 16];
struct Demo(PathBuf);

impl Demo {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(1);
        let p = std::env::temp_dir().join(format!(
            "cu-ui-synthetic-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::DirBuilder::new().mode(0o700).create(&p).unwrap();
        Self(p)
    }
}

impl Drop for Demo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn unlocked_shell() -> Shell {
    let mut shell = Shell::new();
    shell.set_rooted(false);
    shell.hydrate(
        SecuritySettings {
            setup_prompted: true,
            ..Default::default()
        },
        true,
    );
    shell
}

fn legacy_subject(store: &mut ScopedStore) -> i64 {
    store
        .commit_attendance(
            B,
            &[("old", AttendanceInput {
                name: "Legacy example",
                code: "OLD101",
                attended: 7,
                total: 8,
            })],
            1,
        )
        .unwrap();
    store.summaries(B).unwrap()[0].id
}

#[test]
fn all_manual_academic_creation_and_existing_edit_routes_are_closed_without_writes() {
    let root = Demo::new();
    let mut store = ScopedStore::open_private(&root.0, B).unwrap();
    let existing = legacy_subject(&mut store);
    let before = store.summaries(B).unwrap();
    for kind in [K::Subject, K::Slot, K::Assessment, K::Result, K::Module] {
        let module = (kind == K::Module).then_some("fees");
        for id in [None, Some(existing), Some(existing + 1)] {
            for binding in [B, [4; 16]] {
                assert!(matches!(
                    e::open(&store, binding, kind, id, module),
                    Err(e::EditorError::CuimsOnly)
                ));
            }
        }
        assert!(store.manual_rows(B, kind).unwrap().is_empty());
    }
    assert_eq!(store.summaries(B).unwrap(), before);
    assert!(!ScopedStore::validate_cuims_file_for_reset(&root.0, B).unwrap());
}

#[test]
fn legacy_store_and_profile_values_are_not_promoted_even_if_tagged_or_written_before_upgrade() {
    let root = Demo::new();
    let mut legacy = ScopedStore::open_private(&root.0, B).unwrap();
    let old = legacy_subject(&mut legacy);
    let mut prefs = ScopedPreferences::open_private(&root.0, B).unwrap();
    let mut local = prefs.read(B).unwrap().settings;
    local.name = "Legacy Name".into();
    local.course = "Legacy Programme".into();
    local.section = "Legacy Section".into();
    local.mentor = "Legacy Mentor".into();
    local.dark = false;
    local.target = 85;
    prefs.save(B, 0, &local, 2).unwrap();
    let scope = StudentScope::from_local_binding(B).unwrap();
    let mut shell = unlocked_shell();
    assert!(shell.go(Route::Subject(old)));
    assert!(account_view::read_current_with_settings(&legacy, &prefs, &shell, scope).is_err());

    let official_empty = ScopedStore::open_cuims_read_only(&root.0, B).unwrap();
    assert!(shell.go(Route::Home));
    let view = account_view::read_with_editors(&official_empty, &prefs, &shell, scope).unwrap();
    assert!(view.display_name.is_none() && view.course.is_none() && view.mentor.is_none());
    assert!(view.cgpa.is_none() && view.local.section.is_none());
    assert!(view.subjects.is_none() && view.local.target.is_none());
    assert!(view.local.attendance_targets.is_empty() && view.local.latest_local.is_empty());
    assert_eq!(view.local.dark_theme, Some(false));
    assert!(!view.local.native.editors && view.local.manual_ids.is_empty());
    assert!(!ScopedStore::validate_cuims_file_for_reset(&root.0, B).unwrap());

    let proof = ConfirmedProfileScope::from_verified_page("QA0001", "QA0001", |_| Some(B)).unwrap();
    let mut fresh = ScopedStore::open_cuims_private(&root.0, B).unwrap();
    fresh
        .merge_cuims_profile(
            &proof,
            &ObservedProfile {
                student_name: "Official Example".into(),
                mentor_name: "Confirmed Mentor".into(),
                course: "Verified Programme".into(),
                section: "Confirmed Section".into(),
            },
            10,
        )
        .unwrap();
    fresh.merge_cuims_cgpa(&proof, 0., 11).unwrap();
    fresh
        .commit_attendance(
            B,
            &[("fresh", AttendanceInput {
                name: "Official Course",
                code: "NEW101",
                attended: 0,
                total: 0,
            })],
            12,
        )
        .unwrap();
    let view = account_view::read_current_with_settings(&fresh, &prefs, &shell, scope).unwrap();
    assert_eq!(view.display_name.as_deref(), Some("Official Example"));
    assert_eq!(view.course.as_deref(), Some("Verified Programme"));
    assert_eq!(view.mentor.as_deref(), Some("Confirmed Mentor"));
    assert_eq!(view.local.section.as_deref(), Some("Confirmed Section"));
    assert_eq!(view.cgpa, Some(0.));
    let rows = view.subjects.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Official Course");
    assert_eq!(rows[0].attendance, Some((0, 0)));
    assert_eq!(legacy.summaries(B).unwrap()[0].name, "Legacy example");

    let mut editor = profile_editor::open(&prefs, B).unwrap();
    editor
        .submit(
            &mut prefs,
            B,
            &[("dark".into(), "true".into()), ("hidden".into(), "true".into())],
            13,
        )
        .unwrap();
    let hidden = account_view::read_current_with_settings(&fresh, &prefs, &shell, scope).unwrap();
    assert!(hidden.cgpa_hidden && hidden.cgpa.is_none());
}

#[test]
fn profile_editor_accepts_only_display_booleans_and_preserves_old_fields() {
    let dir = Demo::new();
    let mut p = ScopedPreferences::open_private(&dir.0, B).unwrap();
    let mut orig = p.read(B).unwrap().settings;
    orig.name = "Unpublished old local profile".into();
    orig.section = "Old section".into();
    orig.target = 85;
    p.save(B, 0, &orig, 1).unwrap();
    let mut form = profile_editor::open(&p, B).unwrap();
    let mut stale = profile_editor::open(&p, B).unwrap();
    assert!(!form.sheet.can_delete);
    assert_eq!(
        form.sheet.fields.iter().map(|f| (f.key, f.widget)).collect::<Vec<_>>(),
        [("dark", "choice"), ("hidden", "choice")]
    );
    let fields = |a: (&str, &str), b: (&str, &str)| {
        [(a.0.to_owned(), a.1.to_owned()), (b.0.to_owned(), b.1.to_owned())]
    };
    for key in ["name", "course", "section", "mentor", "target", "photo_ref", "local_profile_ready"] {
        assert!(form.submit(&mut p, B, &fields((key, "false"), ("hidden", "true")), 2).is_err());
    }
    for wrong in [
        fields(("dark", "true"), ("dark", "false")),
        fields(("dark", " true"), ("hidden", "true")),
        fields(("dark", "1"), ("hidden", "true")),
        fields(("dark", "true"), ("hidden", "FALSE")),
    ] {
        assert!(form.submit(&mut p, B, &wrong, 2).is_err());
    }
    let correct = fields(("dark", "false"), ("hidden", "true"));
    assert!(form.submit(&mut p, [8; 16], &correct, 2).is_err());
    assert_eq!(p.read(B).unwrap().revision, 1);
    form.submit(&mut p, B, &correct, 2).unwrap();
    assert!(stale.submit(&mut p, B, &correct, 3).is_err());
    assert!(form.submit(&mut p, B, &correct, 4).is_err());
    let v = p.read(B).unwrap().settings;
    assert_eq!(v.name, orig.name);
    assert_eq!(v.section, orig.section);
    assert_eq!(v.target, orig.target);
    assert_eq!(v.photo_ref, orig.photo_ref);
    assert!(!v.dark && v.cgpa_hidden && !v.local_profile_ready);
}

#[test]
fn obsolete_annotation_actions_are_closed_even_for_existing_course() {
    let root = Demo::new();
    let mut s = ScopedStore::open_private(&root.0, B).unwrap();
    let id = legacy_subject(&mut s);
    assert!(note_editor::command(&format!("new-attendance-note-{id}")).is_none());
    assert!(note_editor::command(&format!("correct-attendance-note-{id}")).is_none());
    for correction in [true, false] {
        assert!(matches!(
            note_editor::NoteEditor::open(&s, B, id, correction),
            Err(e::EditorError::CuimsOnly)
        ));
    }
    assert!(s.local_attendance_for(B, id).unwrap().is_empty());
}

#[test]
fn private_route_and_photo_inputs_reject_ambiguity() {
    for route in [
        "subject-0", "subject-01", "subject-+4", "subject-9223372036854775808",
        "timetable-0", "timetable-8", "prediction-91", "prediction-6", "subject-1?uid=x",
        "https://example.com", "module:fees", "edit-profile", "new-assessment", "import-backup",
        "new-attendance-note-1", "paste-table", "forecast?attended=1",
    ] {
        assert!(destination(route).is_none(), "{route}");
    }
    for route in ["subject-22", "prediction-7", "prediction-90", "timetable-7", "fees", "results", "settings"] {
        assert!(destination(route).is_some(), "{route}");
    }
    assert_eq!(path_for_route(Route::Subject(2)).as_deref(), Some("subject-2"));
    assert!(LocalPhoto::from_rgba(97, 1, &[0; 388]).is_none());
    assert!(LocalPhoto::from_rgba(1, 1, &[0; 3]).is_none());
    let old_photo_fixture = LocalPhoto::from_rgba(1, 1, &[255, 0, 0, 255]).unwrap();
    assert!(old_photo_fixture.data_uri().starts_with("data:image/bmp;base64,Qk"));
}
