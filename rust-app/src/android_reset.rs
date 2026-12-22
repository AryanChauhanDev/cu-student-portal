//! Native two-consent, one-use preview reset. No real user data or device is
//! touched by the synthetic tests. The old private/portal handles must be closed
//! and pending work drained before the independently verified system callback.
use super::{android_private::scoped, doc, string};
use crate::private_services::{
    finish_full_reset_after_platform_confirmation, ResetChallenge, ResetFirst, ResetSecond,
};
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jlong, jstring},
    JNIEnv,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock, RwLock, RwLockReadGuard,
    },
    time::{Duration, Instant},
};
enum State {
    First(ResetFirst),
    Second(ResetSecond),
    Challenge(ResetChallenge),
}
struct Ticket {
    root: PathBuf,
    until: Instant,
    live: Arc<AtomicBool>,
    state: Option<State>,
}
#[derive(Default)]
struct Handles {
    counter: i64,
    map: BTreeMap<i64, Ticket>,
}
fn handles() -> &'static Mutex<Handles> {
    static H: OnceLock<Mutex<Handles>> = OnceLock::new();
    H.get_or_init(Default::default)
}
fn fence() -> &'static RwLock<()> {
    static G: RwLock<()> = RwLock::new(());
    &G
}
pub(super) fn operation_guard() -> Option<RwLockReadGuard<'static, ()>> {
    fence().try_read().ok()
}
fn ready(t: &Ticket) -> bool {
    t.live.load(Ordering::SeqCst) && Instant::now() < t.until
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeStartPreviewReset(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
) -> jlong {
    let Some(root) = string(&mut env, &root, 4096) else {
        return 0;
    };
    let Some(plan) = scoped(h, Path::new(&root), |c| {
        c.plan_full_preview_reset(Instant::now())
    }) else {
        return 0;
    };
    let Ok(mut reg) = handles().lock() else {
        return 0;
    };
    reg.map.retain(|_, v| ready(v));
    if !reg.map.is_empty() {
        return 0;
    }
    let Some(id) = reg.counter.checked_add(1) else {
        return 0;
    };
    reg.counter = id;
    reg.map.insert(
        id,
        Ticket {
            root: root.into(),
            until: Instant::now() + Duration::from_secs(120),
            live: Arc::new(AtomicBool::new(true)),
            state: Some(State::First(plan)),
        },
    );
    id
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeDescribePreviewReset(
    env: JNIEnv,
    _: JClass,
    h: jlong,
) -> jstring {
    let r = handles().lock().ok().and_then(|m| {
        let t = m.map.get(&h)?;
        if !ready(t) {
            return None;
        };
        let State::First(p) = t.state.as_ref()? else {
            return None;
        };
        Some(p.summary())
    });
    let Some(r) = r else {
        return std::ptr::null_mut();
    };
    doc(&env,&format!("This removes this preview's saved records ({} private academic files), settings ({} files), selected portraits ({} files), app PIN if enrolled, local account registration and this preview’s CUIMS site data. Exported backups and university records are not removed. This cannot be undone.",r.content.academic_files,r.content.preferences_files,r.content.photo_files))
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeAcceptResetFirst(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) -> jboolean {
    let Ok(mut m) = handles().lock() else {
        return 0;
    };
    let Some(t) = m.map.get_mut(&h) else { return 0 };
    if !ready(t) {
        return 0;
    };
    let Some(State::First(p)) = t.state.take() else {
        return 0;
    };
    t.state = Some(State::Second(p.accept_first()));
    1
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeAcceptResetFinal(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) -> jlong {
    let Ok(mut m) = handles().lock() else {
        return 0;
    };
    let Some(t) = m.map.get_mut(&h) else { return 0 };
    if !ready(t) {
        return 0;
    };
    let Some(State::Second(p)) = t.state.take() else {
        return 0;
    };
    let challenge = p.accept_final();
    let n = i64::try_from(challenge.challenge()).unwrap_or(0);
    if n > 0 {
        t.state = Some(State::Challenge(challenge))
    };
    n
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeCancelPreviewReset(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) {
    if let Ok(mut m) = handles().lock() {
        if let Some(t) = m.map.remove(&h) {
            t.live.store(false, Ordering::SeqCst)
        }
    }
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeFinishPreviewReset(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    cb: jlong,
    root: JString,
    os: jboolean,
    web: jboolean,
    visible: jboolean,
) -> jstring {
    let Some(root) = string(&mut env, &root, 4096) else {
        return std::ptr::null_mut();
    };
    let Some((p, live, until)) = handles().lock().ok().and_then(|mut m| {
        let t = m.map.get_mut(&h)?;
        let State::Challenge(p) = t.state.take()? else {
            return None;
        };
        if !ready(t)
            || t.root != Path::new(&root)
            || !matches!((os, web, visible), (1, 1, 1))
            || i64::try_from(p.challenge()).ok() != Some(cb)
        {
            return None;
        };
        Some((p, Arc::clone(&t.live), t.until))
    }) else {
        return std::ptr::null_mut();
    };
    let outcome = (|| {
        let _guard = fence().try_write().ok()?;
        if super::android_offline::any_handles()
            || super::android_sections::any_handles()
            || !super::sessions().lock().ok()?.is_empty()
        {
            return None;
        }
        let epoch = crate::offline_session::next_nonce()?;
        let active = || live.load(Ordering::SeqCst) && Instant::now() < until;
        finish_full_reset_after_platform_confirmation(
            p,
            Path::new(&root),
            cb as u64,
            epoch,
            true,
            &active,
            Instant::now(),
        )
        .ok()
    })();
    if let Ok(mut m) = handles().lock() {
        m.map.remove(&h);
    }
    match outcome {
        Some(r) if r.content.complete && r.pin_cleared && r.registration_cleared => doc(
            &env,
            "Reset complete. Only this preview account was removed.",
        ),
        Some(_) => doc(
            &env,
            "Reset incomplete. Some local preview data may remain.",
        ),
        None => doc(
            &env,
            "Reset not confirmed. No successful reset is recorded.",
        ),
    }
}
