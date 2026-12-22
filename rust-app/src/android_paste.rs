//! Explicit native paste dialog only. No WebView interface, clipboard,
//! account input, embedded URL content, background reads, or first-tap writes.
use super::{android_offline::session, android_reset::operation_guard, doc, string};
use crate::local_paste::{LocalPasteError, LocalPasteSession, PasteReviewToken, MAX_PASTE_BYTES};
use crate::sync::Section;
use jni::{
    objects::{JClass, JString},
    sys::{jlong, jstring},
    JNIEnv,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Mutex, OnceLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const MAX_HANDLES: usize = 16;
const MAX_OUTPUT: usize = 192 * 1024;
struct Held {
    token: PasteReviewToken,
    review: LocalPasteSession,
}
fn pending() -> &'static Mutex<BTreeMap<i64, Held>> {
    static REVIEWS: OnceLock<Mutex<BTreeMap<i64, Held>>> = OnceLock::new();
    REVIEWS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// Called on native lock, end, unlock/replacement, and explicit dialog dismissal.
pub(super) fn discard(handle: i64) {
    if let Ok(mut table) = pending().lock() {
        table.remove(&handle);
    }
}

fn status(error: LocalPasteError) -> &'static str {
    match error {
        LocalPasteError::Locked => "locked",
        LocalPasteError::StaleReview => "stale-review",
        LocalPasteError::UnknownSection => "unknown-section",
        LocalPasteError::TooLarge => "too-large",
        LocalPasteError::Unrecognized => "unrecognized-table",
        LocalPasteError::CredentialsNotAccepted => "credential-columns-not-accepted",
        LocalPasteError::StorageUnavailable => "unavailable",
    }
}
fn error_doc(env: &JNIEnv, error: LocalPasteError) -> jstring {
    doc(
        env,
        &json!({"status":status(error),"source":"local-paste"}).to_string(),
    )
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_PasteNative_review(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    root: JString,
    section: JString,
    text: JString,
) -> jstring {
    let (Some(_reset), Some(arc)) = (operation_guard(), session(handle)) else {
        return error_doc(&env, LocalPasteError::Locked);
    };
    let Ok(mut lease) = arc.lock() else {
        return error_doc(&env, LocalPasteError::Locked);
    };
    discard(handle);
    let (Some(root), Some(section)) = (
        string(&mut env, &root, 4096),
        string(&mut env, &section, 24),
    ) else {
        return error_doc(&env, LocalPasteError::Unrecognized);
    };
    let root = Path::new(&root);
    let Ok(bound) = lease.authorized_action(root, Instant::now()) else {
        return error_doc(&env, LocalPasteError::Locked);
    };
    let Some(section) = Section::ALL
        .into_iter()
        .find(|candidate| *candidate != Section::Profile && candidate.capture_key() == section)
    else {
        return error_doc(&env, LocalPasteError::UnknownSection);
    };
    let Some(text) = string(&mut env, &text, MAX_PASTE_BYTES) else {
        return error_doc(&env, LocalPasteError::TooLarge);
    };
    let mut review = LocalPasteSession::new();
    let decoded = match review.review(&mut lease, root, Instant::now(), section, &text) {
        Ok(value) => value,
        Err(error) => return error_doc(&env, error),
    };
    let message = json!({
        "status":"review","source":"local-paste","section":decoded.section.label(),
        "ticket":decoded.token.native_value(),"rows":decoded.rows,
        "rejected":decoded.rejected,"duplicates":decoded.duplicate_rows,
    })
    .to_string();
    if message.len() > MAX_OUTPUT {
        return error_doc(&env, LocalPasteError::TooLarge);
    }
    if lease.authorized_action(root, Instant::now()).ok() != Some(bound) {
        return error_doc(&env, LocalPasteError::Locked);
    }
    let rendered = doc(&env, &message);
    if rendered.is_null() {
        return rendered;
    }
    let Ok(mut table) = pending().lock() else {
        return error_doc(&env, LocalPasteError::StorageUnavailable);
    };
    if table.len() >= MAX_HANDLES {
        return error_doc(&env, LocalPasteError::StorageUnavailable);
    }
    table.insert(
        handle,
        Held {
            token: decoded.token,
            review,
        },
    );
    rendered
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_PasteNative_confirm(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    root: JString,
    ticket: jlong,
) -> jstring {
    let (Some(_reset), Some(arc)) = (operation_guard(), session(handle)) else {
        return error_doc(&env, LocalPasteError::Locked);
    };
    let Ok(mut lease) = arc.lock() else {
        return error_doc(&env, LocalPasteError::Locked);
    };
    let Some(root) = string(&mut env, &root, 4096) else {
        return error_doc(&env, LocalPasteError::Locked);
    };
    let root = Path::new(&root);
    let Ok(bound) = lease.authorized_action(root, Instant::now()) else {
        discard(handle);
        return error_doc(&env, LocalPasteError::Locked);
    };
    let Some(token) = u64::try_from(ticket)
        .ok()
        .and_then(PasteReviewToken::from_native)
    else {
        return error_doc(&env, LocalPasteError::StaleReview);
    };
    let Some(mut held) = take_matching(handle, token) else {
        return error_doc(&env, LocalPasteError::StaleReview);
    };
    let Some(timestamp) = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|time| i64::try_from(time.as_millis()).ok())
    else {
        return error_doc(&env, LocalPasteError::StorageUnavailable);
    };
    let outcome = match held
        .review
        .confirm(&mut lease, root, Instant::now(), token, timestamp)
    {
        Ok(value) => value,
        Err(error) => return error_doc(&env, error),
    };
    if lease.authorized_action(root, Instant::now()).ok() != Some(bound) {
        // A write already authorized under the old lease might have committed.
        // Do not deliver its receipt into a now-locked or changed pane.
        return std::ptr::null_mut();
    }
    let state = if outcome.added == 0 {
        "nothing-added"
    } else if outcome.preserved != 0 || outcome.missing_subject != 0 || outcome.rejected != 0 {
        "partial"
    } else {
        "saved"
    };
    doc(
        &env,
        &json!({"status":state,"source":"local-paste","offered":outcome.offered,
        "added":outcome.added,"preserved":outcome.preserved,
        "missingSubject":outcome.missing_subject,"rejected":outcome.rejected})
        .to_string(),
    )
}

fn take_matching(handle: i64, token: PasteReviewToken) -> Option<Held> {
    let mut table = pending().lock().ok()?;
    if table.get(&handle)?.token != token {
        return None;
    }
    table.remove(&handle)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_PasteNative_cancel(
    _: JNIEnv,
    _: JClass,
    handle: jlong,
    ticket: jlong,
) {
    if let Some(token) = u64::try_from(ticket)
        .ok()
        .and_then(PasteReviewToken::from_native)
    {
        let _ = take_matching(handle, token);
    }
}
