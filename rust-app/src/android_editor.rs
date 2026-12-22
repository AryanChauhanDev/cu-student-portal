//! Native dialog/SQLite helper. No WebView JS interface, URLs with fields or
//! Activity-supplied account IDs. Each command rechecks the original OS lease.
use super::{android_offline::session, doc, string};
use crate::{manual_editor as edit, profile_editor as prof};
use cu_store::{ManualKind as K, ScopedPreferences, ScopedStore};
use jni::{
    objects::{JClass, JString},
    sys::{jlong, jstring},
    JNIEnv,
};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Mutex, OnceLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
enum Form {
    Record(edit::Editor),
    Note(crate::note_editor::NoteEditor),
    Prefs(prof::LocalSettingsEditor),
    Delete(edit::DeleteConfirmation),
}
struct Entry {
    epoch: u64,
    b: [u8; 16],
    ticket: i64,
    form: Form,
}
#[derive(Default)]
struct Forms {
    next: i64,
    entries: BTreeMap<i64, Entry>,
}
fn registry() -> &'static Mutex<Forms> {
    static R: OnceLock<Mutex<Forms>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Forms::default()))
}
pub(super) fn discard(handle: i64) {
    if let Ok(mut r) = registry().lock() {
        r.entries.remove(&handle);
    }
}
fn kind(s: &str) -> Option<K> {
    Some(match s {
        "subject" => K::Subject,
        "slot" => K::Slot,
        "assessment" => K::Assessment,
        "result" => K::Result,
        "module" => K::Module,
        _ => return None,
    })
}
fn slug(s: &str) -> bool {
    matches!(
        s,
        "messages" | "datesheet" | "leaves" | "notices" | "fees" | "hostel"
    )
}
fn record_action(s: &str) -> Option<(K, Option<i64>, Option<&str>)> {
    if let Some(m) = s.strip_prefix("new-module-") {
        return slug(m).then_some((K::Module, None, Some(m)));
    }
    if let Some(k) = s.strip_prefix("new-") {
        let k = kind(k)?;
        return (k != K::Module).then_some((k, None, None));
    }
    let (k, id) = s.strip_prefix("edit-")?.split_once('-')?;
    if id.is_empty()
        || id.len() > 19
        || id.starts_with('0')
        || !id.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some((kind(k)?, Some(id.parse::<i64>().ok()?), None))
}
fn millis() -> Option<i64> {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis(),
    )
    .ok()
}
fn open(handle: i64, root: &Path, action: &str) -> Option<String> {
    let arc = session(handle)?;
    let mut lease = arc.lock().ok()?;
    let Ok((b, epoch)) = lease.authorized_action(root, Instant::now()) else {
        discard(handle);
        return None;
    };
    let form = if matches!(action, "edit-profile" | "edit-preferences") {
        // A form may read default settings before first manual save without creating private state.
        let prefs = ScopedPreferences::open_existing_read_only(root, b).ok()?;
        Form::Prefs(match prefs {
            Some(s) => prof::open(&s, b).ok()?,
            None => prof::open_defaults(b).ok()?,
        })
    } else if let Some((subject, correction)) = crate::note_editor::command(action) {
        let store = ScopedStore::open_existing_read_only(root, b).ok()?;
        Form::Note(crate::note_editor::NoteEditor::open(&store, b, subject, correction).ok()?)
    } else {
        let (k, id, module) = record_action(action)?;
        let store = ScopedStore::open_existing_read_only(root, b).ok()?;
        Form::Record(edit::open(&store, b, k, id, module).ok()?)
    };
    let (now_b, now_epoch) = lease.authorized_action(root, Instant::now()).ok()?;
    if (b, epoch) != (now_b, now_epoch) {
        return None;
    }
    let mut r = registry().lock().ok()?;
    if r.entries.len() >= 16 && !r.entries.contains_key(&handle) {
        return None;
    }
    let ticket = r.next.checked_add(1)?;
    r.next = ticket;
    let sheet = match &form {
        Form::Record(v) => v.sheet(),
        Form::Note(v) => &v.sheet,
        Form::Prefs(v) => &v.sheet,
        _ => return None,
    };
    let json = serde_json::to_string(&serde_json::json!({"ticket":ticket,"sheet":sheet})).ok()?;
    if json.len() > 256 * 1024 {
        return None;
    }
    r.entries.insert(
        handle,
        Entry {
            epoch,
            b,
            ticket,
            form,
        },
    );
    Some(json)
}
fn result(status: &str, field: Option<&str>) -> String {
    serde_json::json!({"status":status,"field":field}).to_string()
}
fn submit(handle: i64, root: &Path, ticket: i64, cmd: &str, input: &str) -> Option<String> {
    let arc = session(handle)?;
    let mut lease = arc.lock().ok()?;
    let Ok((b, epoch)) = lease.authorized_action(root, Instant::now()) else {
        discard(handle);
        return None;
    };
    let mut r = registry().lock().ok()?;
    let e = r.entries.get_mut(&handle)?;
    if (e.b, e.epoch, e.ticket) != (b, epoch, ticket) {
        return None;
    }
    if cmd == "cancel" {
        r.entries.remove(&handle);
        return Some(result("cancelled", None));
    }
    if cmd == "request-delete" {
        let Form::Record(edit) = &e.form else {
            return None;
        };
        let t = edit::request_delete(edit).ok()?;
        e.form = Form::Delete(t);
        return Some(result("confirm-delete", None));
    }
    // Opening an existing path for mutation is only allowed after the original binding is verified.
    // A failed lease is never converted to offline demo data or a new account.
    if cmd == "confirm-delete" {
        if !matches!(&e.form, Form::Delete(_)) {
            return None;
        }
        let mut store = ScopedStore::open_existing_read_write(root, b).ok()?;
        if lease.authorized_action(root, Instant::now()).ok()? != (b, epoch) {
            return None;
        }
        let Form::Delete(ticket) = r.entries.remove(&handle)?.form else {
            return None;
        };
        return Some(result(
            if edit::confirm_delete(&mut store, b, ticket).is_ok() {
                "deleted"
            } else {
                "changed"
            },
            None,
        ));
    }
    if cmd != "save" || input.len() > 64 * 1024 {
        return None;
    }
    // JSON array of pairs (not a JSON object): duplicate keys remain detectable by the typed editor.
    let fields: Vec<(String, String)> = serde_json::from_str(input).ok()?;
    if fields.len() > 24 {
        return None;
    }
    let at = millis()?;
    let outcome = match &mut e.form {
        Form::Record(f) => {
            let mut store = ScopedStore::open_existing_read_write(root, b).ok()?;
            if lease.authorized_action(root, Instant::now()).ok()? != (b, epoch) {
                return None;
            }
            edit::submit(&mut store, b, f, &fields, at).map(|_| ())
        }
        Form::Note(f) => {
            let mut store = ScopedStore::open_existing_read_write(root, b).ok()?;
            if lease.authorized_action(root, Instant::now()).ok()? != (b, epoch) {
                return None;
            }
            f.save(&mut store, b, &fields, at)
        }
        Form::Prefs(f) => {
            let mut p = ScopedPreferences::open_private(root, b).ok()?;
            if lease.authorized_action(root, Instant::now()).ok()? != (b, epoch) {
                return None;
            }
            f.submit(&mut p, b, &fields, at)
        }
        Form::Delete(_) => return None,
    };
    match outcome {
        Ok(()) => {
            r.entries.remove(&handle);
            Some(result("saved", None))
        }
        Err(edit::EditorError::Invalid(field)) => Some(result("invalid", Some(field))),
        Err(_) => {
            r.entries.remove(&handle);
            Some(result("changed", None))
        }
    }
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_EditorNative_open(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    action: JString,
) -> jstring {
    if let (Some(root), Some(action)) =
        (string(&mut env, &root, 4096), string(&mut env, &action, 96))
    {
        if let Some(s) = open(h, Path::new(&root), &action) {
            return doc(&env, &s);
        }
    }
    std::ptr::null_mut()
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_EditorNative_apply(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    ticket: jlong,
    cmd: JString,
    input: JString,
) -> jstring {
    if let (Some(root), Some(cmd), Some(input)) = (
        string(&mut env, &root, 4096),
        string(&mut env, &cmd, 24),
        string(&mut env, &input, 64 * 1024),
    ) {
        if let Some(s) = submit(h, Path::new(&root), ticket, &cmd, &input) {
            return doc(&env, &s);
        }
    }
    std::ptr::null_mut()
}

/// Separate entry point: only the host that wires native actions receives these controls.
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_EditorNative_document(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    route: JString,
) -> jstring {
    document(env, h, root, route, None)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_EditorNative_documentAt(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    route: JString,
    day: i32,
    minute: i32,
) -> jstring {
    let Some(d) = u8::try_from(day).ok().and_then(cu_ui_model::Weekday::new) else {
        return std::ptr::null_mut();
    };
    let Ok(n) = u16::try_from(minute) else {
        return std::ptr::null_mut();
    };
    if n >= 1440 {
        return std::ptr::null_mut();
    }
    document(
        env,
        h,
        root,
        route,
        Some(cu_ui_model::DayClock {
            day: d,
            minute: Some(n),
        }),
    )
}
fn document(
    mut env: JNIEnv,
    h: jlong,
    root: JString,
    route: JString,
    clock: Option<cu_ui_model::DayClock>,
) -> jstring {
    let result = (|| {
        let root = string(&mut env, &root, 4096)?;
        let path = Path::new(&root);
        let route = string(&mut env, &route, 96)?;
        let canonical = if route == "result" {
            "results"
        } else {
            route.as_str()
        };
        let r = cu_ui_model::destination(canonical)?.route();
        let arc = session(h)?;
        let mut lease = arc.lock().ok()?;
        let (binding, epoch) = lease.authorized_action(path, Instant::now()).ok()?;
        let mut view = lease.snapshot(canonical, path, Instant::now()).ok()?;
        let store = ScopedStore::open_existing_read_only(path, binding).ok()?;
        let scope = crate::sync::StudentScope::from_local_binding(binding)?;
        crate::account_view::add_manual_controls(&store, scope, r, &mut view).ok()?;
        view.clock = clock;
        let page = super::render::document_with_store_status(
            canonical,
            Some(&view),
            cu_ui_model::StoreStatus::Ready,
        )?;
        if lease.authorized_action(path, Instant::now()).ok()? != (binding, epoch) {
            return None;
        }
        Some(page)
    })();
    result
        .map(|s| doc(&env, &s))
        .unwrap_or(std::ptr::null_mut())
}
