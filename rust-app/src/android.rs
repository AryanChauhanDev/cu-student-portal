//! JNI boundary for local UI and manually reviewed attendance. The official WebView
//! has no native bridge; Android calls these only from its explicit UI controls.

use jni::{
    objects::{JClass, JString},
    sys::jstring,
    JNIEnv,
};

#[path = "../android/render.rs"]
mod render;

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeHtml(
    mut env: JNIEnv,
    _class: JClass,
    requested: JString,
) -> jstring {
    let Some(requested) = string(&mut env, &requested, 48) else {
        return std::ptr::null_mut();
    };
    // A stale link/direct JNI caller cannot expose a local academic input form.
    if !matches!(
        requested.as_str(),
        "startup" | "returning" | "startup-unavailable" | "login" | "offline-sections"
            | "preview-status" | "portal-blocked" | "portal-unavailable"
    ) {
        return std::ptr::null_mut();
    }
    let Some(document) = render::document(&requested) else {
        return std::ptr::null_mut();
    };
    env.new_string(document)
        .map(|document| document.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

use crate::manual_review::{AttendanceReviewSession, ReviewError};
use jni::sys::jlong;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
#[path = "../android/attendance_panel.rs"]
mod attendance_panel;

type Sessions = BTreeMap<i64, Arc<Mutex<AttendanceReviewSession>>>;
fn sessions() -> &'static Mutex<Sessions> {
    static TABLE: OnceLock<Mutex<Sessions>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(BTreeMap::new()))
}
fn get(id: jlong) -> Option<Arc<Mutex<AttendanceReviewSession>>> {
    (id > 0).then_some(())?;
    sessions().lock().ok()?.get(&id).cloned()
}
fn string(env: &mut JNIEnv, s: &JString<'_>, cap: usize) -> Option<String> {
    if s.is_null() {
        return None;
    }
    // Measure UTF-16 length before copying from Java into native memory. Java
    // strings are final: length() cannot execute page code or expose properties.
    let units = env.call_method(s, "length", "()I", &[]).ok()?.i().ok()?;
    if units < 0 || units as usize > cap {
        return None;
    }
    let text: String = env.get_string(s).ok()?.into();
    (text.len() <= cap).then_some(text)
}
fn doc(env: &JNIEnv, text: &str) -> jstring {
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeNewAttendanceSession(
    _env: JNIEnv,
    _class: JClass,
) -> jlong {
    let Some(_reset_admission)=android_reset::operation_guard() else{return 0};
    static NEXT: AtomicI64 = AtomicI64::new(1);
    let Ok(mut map) = sessions().lock() else {
        return 0;
    };
    if map.len() >= 16 {
        return 0;
    }
    let id = NEXT.load(Ordering::Relaxed);
    let Some(next) = id.checked_add(1) else {
        return 0;
    };
    // The table mutex serializes allocation, including overflow refusal.
    NEXT.store(next, Ordering::Relaxed);
    map.insert(id, Arc::new(Mutex::new(AttendanceReviewSession::new())));
    id
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeEndAttendanceSession(
    _env: JNIEnv,
    _class: JClass,
    id: jlong,
) {
    let Some(_reset_admission)=android_reset::operation_guard() else{return};
    let removed = sessions()
        .lock()
        .ok()
        .and_then(|mut table| table.remove(&id));
    if let Some(s) = removed {
        if let Ok(mut state) = s.lock() {
            state.invalidate()
        }
    }
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeInvalidateAttendanceReview(
    _env: JNIEnv,
    _class: JClass,
    id: jlong,
) {
    if let Some(s) = get(id) {
        if let Ok(mut state) = s.lock() {
            state.invalidate()
        }
    }
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeReviewAttendance(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    raw: JString,
    origin: JString,
    generation: jlong,
) -> jstring {
    let Some(shared) = get(id) else {
        return std::ptr::null_mut();
    };
    let Ok(mut state) = shared.lock() else {
        return std::ptr::null_mut();
    };
    // Any failed new preview supersedes the previous one.
    state.invalidate();
    let (Some(wire), Some(origin), Ok(epoch)) = (
        string(&mut env, &raw, 192 * 1024),
        string(&mut env, &origin, 64),
        u64::try_from(generation),
    ) else {
        return std::ptr::null_mut();
    };
    let Ok(r) = state.begin(&wire, &origin, epoch) else {
        return std::ptr::null_mut();
    };
    if !attendance_panel::reviewable_capture(&r.rows, r.withheld) {
        state.invalidate();
        return std::ptr::null_mut();
    }
    let html = attendance_panel::review_html(&r.rows, r.withheld);
    let out = doc(&env, &html);
    if out.is_null() {
        state.invalidate()
    }
    out
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeCommitAttendance(
    env: JNIEnv,
    _: JClass,
    id: jlong,
    fresh: JString,
    origin: JString,
    no_backup_dir: JString,
    generation: jlong,
) -> jstring {
    commit_attendance(env, id, fresh, origin, no_backup_dir, generation, 0)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeCommitAttendanceWithOfflineSession(
    env: JNIEnv,
    _: JClass,
    id: jlong,
    fresh: JString,
    origin: JString,
    no_backup_dir: JString,
    generation: jlong,
    offline_handle: jlong,
) -> jstring {
    commit_attendance(
        env,
        id,
        fresh,
        origin,
        no_backup_dir,
        generation,
        offline_handle,
    )
}
fn commit_attendance(
    mut env: JNIEnv,
    id: jlong,
    fresh: JString,
    origin: JString,
    no_backup_dir: JString,
    generation: jlong,
    offline_handle: jlong,
) -> jstring {
    let Some(shared) = get(id) else {
        return std::ptr::null_mut();
    };
    let Ok(mut state) = shared.lock() else {
        return std::ptr::null_mut();
    };
    let (Some(wire), Some(origin), Some(root), Ok(epoch), Some(at)) = (
        string(&mut env, &fresh, 192 * 1024),
        string(&mut env, &origin, 64),
        string(&mut env, &no_backup_dir, 4096),
        u64::try_from(generation),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|t| i64::try_from(t.as_millis()).ok()),
    ) else {
        state.invalidate();
        return std::ptr::null_mut();
    };
    // Java uses only application Context.getNoBackupFilesDir(); page content
    // supplies no filesystem path. Any confirm attempt consumes the pending review.
    let root = Path::new(&root);
    let confirmed = android_pin::with_official_write(offline_handle, root, || {
        state.confirm(&wire, &origin, epoch, root, at)
    });
    let Some(confirmed) = confirmed else {
        state.invalidate();
        return doc(&env, &attendance_panel::outcome_html("stale", 0, 0, 0));
    };
    let html = match confirmed {
        Ok(r) => attendance_panel::outcome_html(
            if r.saved == r.offered && r.withheld == 0 {
                "saved"
            } else {
                "partial"
            },
            r.saved,
            r.offered,
            r.withheld,
        ),
        Err(ReviewError::Stale) => attendance_panel::outcome_html("stale", 0, 0, 0),
        Err(_) => attendance_panel::outcome_html("unavailable", 0, 0, 0),
    };
    doc(&env, &html)
}

#[cfg(target_os = "android")]
#[path = "android_device.rs"]
mod android_device;

#[path = "android_offline.rs"]
mod android_offline;
#[path="android_sections.rs"]
mod android_sections;
#[path="android_private.rs"]
mod android_private;
#[path="android_reset.rs"]
mod android_reset;
#[path="android_editor.rs"]
mod android_editor;
#[path="android_pin.rs"]
mod android_pin;


#[path="android_picker.rs"] mod android_picker;

#[path = "android_paste.rs"]
mod android_paste;

#[path="android_academic_clear.rs"] mod android_academic_clear;
