//! Disposable SQLite and fictitious records. No app-private data or portal session used.
use cu_portal::{account_view, manual_editor as e, profile_editor, sync::StudentScope};
use cu_store::{ManualKind as K, ScopedPreferences, ScopedStore};
use cu_ui_model::{destination, path_for_route, LocalPhoto, Route, SecuritySettings, Shell};
use std::sync::atomic::{AtomicUsize, Ordering};
const B: [u8; 16] = [17; 16];
struct Demo(std::path::PathBuf);
impl Demo {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(1);
        let p = std::env::temp_dir().join(format!(
            "cu-ui-synthetic-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Demo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn values(s: &e::EditorSheet, changes: &[(&str, &str)]) -> Vec<(String, String)> {
    for (k, _) in changes {
        assert!(s.fields.iter().any(|f| f.key == *k), "missing {k}");
    }
    s.fields
        .iter()
        .map(|f| {
            (
                f.key.into(),
                changes
                    .iter()
                    .find(|(k, _)| *k == f.key)
                    .map(|(_, v)| (*v).into())
                    .unwrap_or_else(|| f.value.clone()),
            )
        })
        .collect()
}
#[test]
fn manual_subject_and_dependent_forms_commit_only_once_and_cancel_or_reject_stale_edits() {
    let root = Demo::new();
    let mut store = ScopedStore::open_private(&root.0, B).unwrap();
    let mut ed = e::open(&store, B, K::Subject, None, None).unwrap();
    let input = values(
        ed.sheet(),
        &[
            ("name", "Test subject"),
            ("code", "FIX101"),
            ("attended", "8"),
            ("total", "10"),
            ("target", "80"),
        ],
    );
    assert!(e::submit(&mut store, [4; 16], &mut ed, &input, 1).is_err());
    let mut bad = input.clone();
    bad[1] = bad[0].clone();
    assert!(e::submit(&mut store, B, &mut ed, &bad, 1).is_err());
    assert!(store.manual_rows(B, K::Subject).unwrap().is_empty());
    let sub = e::submit(&mut store, B, &mut ed, &input, 1).unwrap();
    assert!(e::submit(&mut store, B, &mut ed, &input, 2).is_err());
    let id = sub.id.to_string();
    let now = std::cell::Cell::new(2i64);
    let mut add = |k: K, module: Option<&str>, v: &[(&str, &str)]| {
        let mut form = e::open(&store, B, k, None, module).unwrap();
        let fields = values(form.sheet(), v);
        let n = now.get();
        now.set(n + 1);
        e::submit(&mut store, B, &mut form, &fields, n).unwrap()
    };
    let slot = add(
        K::Slot,
        None,
        &[
            ("subject_id", &id),
            ("day", "1"),
            ("start", "09:00"),
            ("end", "09:50"),
            ("room", "Room 1"),
        ],
    );
    add(
        K::Assessment,
        None,
        &[
            ("subject_id", &id),
            ("name", "Quiz"),
            ("earned", "0"),
            ("maximum", "20"),
            ("date", "2024-02-29"),
        ],
    );
    add(
        K::Result,
        None,
        &[
            ("semester", "2"),
            ("name", "Course"),
            ("grade", "B"),
            ("credits", ""),
        ],
    );
    add(
        K::Module,
        Some("fees"),
        &[("title", "Fixture receipt"), ("amount", "0"), ("paid", "0")],
    );
    add(
        K::Module,
        Some("syllabus"),
        &[("title", "FIX101 • Unit 2"), ("body", "Fixture body")],
    );
    add(
        K::Module,
        Some("syllabus"),
        &[("title", "FIX101B • Other unit"), ("body", "Must not link")],
    );
    let mut form = e::open(&store, B, K::Slot, Some(slot.id), None).unwrap();
    let t = e::request_delete(&form).unwrap();
    let input = values(form.sheet(), &[("end", "09:00")]);
    assert!(e::submit(&mut store, B, &mut form, &input, 11).is_err());
    let input = values(form.sheet(), &[("end", "10:00")]);
    e::submit(&mut store, B, &mut form, &input, 12).unwrap();
    assert!(e::confirm_delete(&mut store, B, t).is_err());
    assert_eq!(store.manual_rows(B, K::Slot).unwrap().len(), 1);
    let prefs = ScopedPreferences::open_private(&root.0, B).unwrap();
    let scope = StudentScope::from_local_binding(B).unwrap();
    let mut shell = Shell::new();
    assert!(account_view::read_current_with_settings(&store, &prefs, &shell, scope).is_err());
    shell.set_rooted(false);
    shell.hydrate(
        SecuritySettings {
            setup_prompted: true,
            ..Default::default()
        },
        true,
    );
    assert!(shell.go(Route::Subject(sub.id)));
    let view = account_view::read_current_with_settings(&store, &prefs, &shell, scope).unwrap();
    assert_eq!(view.local.subject_slots[&sub.id][0].2, 600);
    assert_eq!(view.local.course_plan.unwrap().len(), 1);
    assert_eq!(view.local.attendance_targets[&sub.id], 80);
    assert_eq!(view.subjects.unwrap()[0].attendance, Some((8, 10)));
    assert_eq!(view.marks.unwrap()[0].earned, Some(0.0));
    assert!(shell.go(Route::Timetable));
    let view = account_view::read_with_editors(&store, &prefs, &shell, scope).unwrap();
    assert!(view.local.native.editors);
    assert_eq!(view.local.manual_ids.len(), 1);
    e::open(&store, B, K::Slot, Some(slot.id), None)
        .unwrap()
        .cancel();
    assert_eq!(store.manual_rows(B, K::Slot).unwrap().len(), 1);
    let ticket =
        e::request_delete(&e::open(&store, B, K::Slot, Some(slot.id), None).unwrap()).unwrap();
    e::confirm_delete(&mut store, B, ticket).unwrap();
    assert!(store.manual_rows(B, K::Slot).unwrap().is_empty());
}
#[test]
fn invalid_optional_values_are_not_normalized_to_real_dates_or_fees() {
    let dir = Demo::new();
    let mut s = ScopedStore::open_private(&dir.0, B).unwrap();
    let mut f = e::open(&s, B, K::Module, None, Some("fees")).unwrap();
    for fields in [
        vec![("title", "T"), ("amount", "10.001")],
        vec![("title", "T"), ("date", "2025-02-29")],
        vec![("title", "T"), ("paid", "9"), ("amount", "7")],
    ] {
        let args = values(f.sheet(), &fields);
        assert!(e::submit(&mut s, B, &mut f, &args, 1).is_err());
    }
    assert!(s.manual_rows(B, K::Module).unwrap().is_empty());
}
#[test]
fn profile_editor_is_scoped_revisioned_and_cannot_modify_identity_or_file_refs() {
    let dir = Demo::new();
    let mut p = ScopedPreferences::open_private(&dir.0, B).unwrap();
    let mut f = profile_editor::open(&p, B).unwrap();
    let mut stale = profile_editor::open(&p, B).unwrap();
    let options = values(
        &f.sheet,
        &[
            ("name", "Example"),
            ("section", "A"),
            ("target", "75"),
            ("hidden", "true"),
        ],
    );
    let mut wrong = options.clone();
    wrong[0].0 = "photo_ref".into();
    assert!(f.submit(&mut p, B, &wrong, 1).is_err());
    assert!(f.submit(&mut p, [8; 16], &options, 1).is_err());
    f.submit(&mut p, B, &options, 1).unwrap();
    assert!(stale.submit(&mut p, B, &options, 2).is_err());
    assert!(f.submit(&mut p, B, &options, 3).is_err());
    let v = p.read(B).unwrap();
    assert_eq!(v.settings.name, "Example");
    assert!(v.settings.cgpa_hidden);
    assert!(!v.settings.local_profile_ready);
    assert!(v.settings.photo_ref.is_none());
}
#[test]
fn private_route_and_photo_inputs_reject_ambiguity() {
    for route in [
        "subject-0",
        "subject-01",
        "subject-+4",
        "subject-9223372036854775808",
        "timetable-0",
        "timetable-8",
        "prediction-91",
        "prediction-6",
        "subject-1?uid=x",
        "https://example.com",
        "module:fees",
    ] {
        assert!(destination(route).is_none(), "{route}");
    }
    for route in [
        "subject-22",
        "prediction-7",
        "prediction-90",
        "timetable-7",
        "fees",
        "results",
        "settings",
    ] {
        assert!(destination(route).is_some(), "{route}");
    }
    assert_eq!(
        path_for_route(Route::Subject(2)).as_deref(),
        Some("subject-2")
    );
    assert!(LocalPhoto::from_rgba(97, 1, &[0; 388]).is_none());
    assert!(LocalPhoto::from_rgba(1, 1, &[0; 3]).is_none());
    let photo = LocalPhoto::from_rgba(1, 1, &[255, 0, 0, 255]).unwrap();
    assert!(photo.data_uri().starts_with("data:image/bmp;base64,Qk"));
}

#[test]
fn local_notes_require_original_account_parent_and_date_revision() {
    use cu_portal::note_editor::NoteEditor;
    let root = Demo::new();
    let mut s = ScopedStore::open_private(&root.0, B).unwrap();
    let mut subject = e::open(&s, B, K::Subject, None, None).unwrap();
    let input = values(
        subject.sheet(),
        &[
            ("name", "Local example"),
            ("code", "SYN101"),
            ("attended", "2"),
            ("total", "3"),
        ],
    );
    let r = e::submit(&mut s, B, &mut subject, &input, 10).unwrap();
    let rows = |m: &str| {
        vec![
            ("date".into(), "2024-02-29".into()),
            ("mark".into(), m.into()),
        ]
    };
    let mut first = NoteEditor::open(&s, B, r.id, false).unwrap();
    assert!(first.save(&mut s, [8; 16], &rows("P"), 15).is_err());
    first.save(&mut s, B, &rows("P"), 20).unwrap();
    assert!(first.save(&mut s, B, &rows("A"), 21).is_err());
    let mut newer = NoteEditor::open(&s, B, r.id, true).unwrap();
    let mut stale = NoteEditor::open(&s, B, r.id, true).unwrap();
    newer.save(&mut s, B, &rows("A"), 25).unwrap();
    assert!(stale.save(&mut s, B, &rows("P"), 26).is_err());
    let mut changed_parent = NoteEditor::open(&s, B, r.id, true).unwrap();
    let mut edit = e::open(&s, B, K::Subject, Some(r.id), None).unwrap();
    let update = values(edit.sheet(), &[("name", "Updated local example")]);
    e::submit(&mut s, B, &mut edit, &update, 30).unwrap();
    assert!(changed_parent.save(&mut s, B, &rows("P"), 35).is_err());
    let entry = &s.local_attendance_for(B, r.id).unwrap()[0];
    assert_eq!(entry.mark, cu_store::AttendanceMark::Absent);
    assert_eq!(entry.updated_at, 25);
    assert!(s.local_attendance_for(B, r.id + 1).unwrap().is_empty());
}
