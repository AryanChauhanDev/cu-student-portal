//! Native display preferences only. Former academic edit routes are not admitted.
//! No WebView JS interface, input routed through URLs, or caller-supplied account IDs.
use super::{android_offline::session, android_reset::operation_guard, doc, string};
use crate::{manual_editor as edit, profile_editor as prof};
use cu_store::ScopedPreferences;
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
struct Entry {
    epoch: u64,
    b: [u8; 16],
    ticket: i64,
    prefs: prof::LocalSettingsEditor,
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
    if action != "edit-preferences" {
        return None;
    }
    let _fence = operation_guard()?;
    let arc = session(handle)?;
    let mut lease = arc.lock().ok()?;
    let Ok((b, epoch)) = lease.authorized_action(root, Instant::now()) else {
        discard(handle);
        return None;
    };
    let prefs = match ScopedPreferences::open_existing_read_only(root, b).ok()? {
        Some(stored) => prof::open(&stored, b).ok()?,
        None => prof::open_defaults(b).ok()?,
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
    let json =
        serde_json::to_string(&serde_json::json!({"ticket":ticket,"sheet":&prefs.sheet})).ok()?;
    if json.len() > 256 * 1024 {
        return None;
    }
    r.entries.insert(
        handle,
        Entry {
            epoch,
            b,
            ticket,
            prefs,
        },
    );
    Some(json)
}
fn result(status: &str, field: Option<&str>) -> String {
    serde_json::json!({"status":status,"field":field}).to_string()
}
fn submit(handle: i64, root: &Path, ticket: i64, cmd: &str, input: &str) -> Option<String> {
    if !matches!(cmd, "save" | "cancel") || input.len() > 256 {
        return None;
    }
    let _fence = operation_guard()?;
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
    // Exact two display settings. Validate before creating a preferences file.
    let fields: Vec<(String, String)> = serde_json::from_str(input).ok()?;
    match prof::display_choices(&fields) {
        Ok(_) => {}
        Err(edit::EditorError::Invalid(field)) => return Some(result("invalid", Some(field))),
        Err(_) => return None,
    }
    let at = millis()?;
    if lease.authorized_action(root, Instant::now()).ok()? != (b, epoch) {
        return None;
    }
    let mut p = ScopedPreferences::open_private(root, b).ok()?;
    if lease.authorized_action(root, Instant::now()).ok()? != (b, epoch) {
        return None;
    }
    let outcome = e.prefs.submit(&mut p, b, &fields, at);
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
    let Some(action) = string(&mut env, &action, 96).filter(|s| s == "edit-preferences") else {
        return std::ptr::null_mut();
    };
    string(&mut env, &root, 4096)
        .and_then(|root| open(h, Path::new(&root), &action))
        .map_or(std::ptr::null_mut(), |s| doc(&env, &s))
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
    let Some(cmd) = string(&mut env, &cmd, 24).filter(|s| matches!(s.as_str(), "save" | "cancel")) else {
        return std::ptr::null_mut();
    };
    if let (Some(root), Some(input)) = (
        string(&mut env, &root, 4096),
        string(&mut env, &input, 256),
    ) {
        if let Some(s) = submit(h, Path::new(&root), ticket, &cmd, &input) {
            return doc(&env, &s);
        }
    }
    std::ptr::null_mut()
}

/// Retained ABI alias for the same authoritative read-only document.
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
    env: JNIEnv,
    h: jlong,
    root: JString,
    route: JString,
    clock: Option<cu_ui_model::DayClock>,
) -> jstring {
    super::android_offline::render_private(env, h, route, root, clock, false, None)
}
