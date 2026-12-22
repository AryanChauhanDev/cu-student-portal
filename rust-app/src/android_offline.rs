//! System-credential-gated navigation for the isolated app-private database.
//! These methods are invoked by native Android handlers, never exposed to
//! either WebView. The opaque handle is an index, not a pointer or credential.
use super::{doc, render, string};
use crate::{app_pin::PlatformProof, offline_session::OfflineSession};
use cu_ui_model::StoreStatus;
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jlong, jstring},
    JNIEnv,
};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex, OnceLock},
    time::Instant,
};

#[derive(Default)]
struct Registry {
    counter: i64,
    map: BTreeMap<i64, Arc<Mutex<OfflineSession>>>,
}
fn table() -> &'static Mutex<Registry> {
    static R: OnceLock<Mutex<Registry>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Registry::default()))
}
pub(super) fn try_session(handle: i64) -> Option<Arc<Mutex<OfflineSession>>> {
    table().try_lock().ok()?.map.get(&handle).cloned()
}
pub(super) fn session(handle: i64) -> Option<Arc<Mutex<OfflineSession>>> {
    table().lock().ok()?.map.get(&handle).cloned()
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeNewOfflineSession(
    _: JNIEnv,
    _: JClass,
) -> jlong {
    let Some(_reset_admission) = super::android_reset::operation_guard() else {
        return 0;
    };
    let Ok(mut t) = table().lock() else { return 0 };
    if t.map.len() >= 16 {
        return 0;
    }
    let Some(n) = t.counter.checked_add(1) else {
        return 0;
    };
    t.counter = n;
    t.map.insert(n, Arc::new(Mutex::new(OfflineSession::new())));
    n
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeEndOfflineSession(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) {
    let Some(_reset_admission) = super::android_reset::operation_guard() else {
        return;
    };
    let s = table().lock().ok().and_then(|mut t| t.map.remove(&h));
    if let Some(s) = s {
        if let Ok(mut st) = s.lock() {
            st.lock();
            super::android_editor::discard(h);
            super::android_academic_clear::discard(h);
            super::android_paste::discard(h);
        }
    }
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeRequestOfflineUnlock(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) -> jlong {
    session(h)
        .and_then(|s| {
            let mut guard = s.lock().ok()?;
            let v = guard.request(Instant::now());
            super::android_editor::discard(h);
            super::android_academic_clear::discard(h);
            super::android_paste::discard(h);
            v
        })
        .and_then(|n| i64::try_from(n).ok())
        .unwrap_or(0)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeRequestPortalUnlock(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) -> jlong {
    session(h)
        .and_then(|s| {
            let mut lease=s.lock().ok()?;
            let result=lease.request_portal(Instant::now());
            super::android_paste::discard(h);
            result
        })
        .and_then(|n| i64::try_from(n).ok())
        .unwrap_or(0)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeAcceptVerifiedUnlock(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    challenge: jlong,
    root: JString,
) -> jboolean {
    accept_os_result(&mut env, h, challenge, root, 1)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeAcceptVerifiedUnlockWithProof(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    challenge: jlong,
    root: JString,
    proof: i32,
) -> jboolean {
    accept_os_result(&mut env, h, challenge, root, proof)
}

fn accept_os_result(
    env: &mut JNIEnv,
    h: jlong,
    challenge: jlong,
    root: JString,
    proof: i32,
) -> jboolean {
    let Some(s) = session(h) else { return 0 };
    let Ok(mut st) = s.lock() else { return 0 };
    // Only the app's trusted Java verifier calls this export. Neither WebView
    // can reach it. Reject unexpected values and consume the pending challenge.
    let proof = match proof {
        1 => PlatformProof::SystemCredential,
        2 => PlatformProof::VerifiedStrongBiometric,
        _ => {
            st.lock();
            return 0;
        }
    };
    let Some(root) = string(env, &root, 4096) else {
        st.lock();
        super::android_paste::discard(h);
        return 0;
    };
    let Ok(token) = u64::try_from(challenge) else {
        st.lock();
        return 0;
    };
    u8::from(
        st.accept_platform(token, Path::new(&root), Instant::now(), proof)
            .is_ok(),
    )
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeLockOffline(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) {
    if let Some(s) = session(h) {
        if let Ok(mut st) = s.lock() {
            st.lock();
            super::android_editor::discard(h);
            super::android_academic_clear::discard(h);
            super::android_paste::discard(h);
        }
    }
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeOfflineLeaseRemainingMillis(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) -> jlong {
    session(h)
        .and_then(|s| {
            let mut lease=s.lock().ok()?;
            let remaining=lease.remaining_millis(Instant::now()) as i64;
            if remaining==0 { super::android_paste::discard(h); }
            Some(remaining)
        })
        .unwrap_or(0)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeOfflineHtml(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    route: JString,
    root: JString,
) -> jstring {
    render_private(env, h, route, root, None, false, None)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeOfflineHtmlAt(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    route: JString,
    root: JString,
    iso_day: i32,
    minute: i32,
) -> jstring {
    let clock = u8::try_from(iso_day)
        .ok()
        .and_then(cu_ui_model::Weekday::new)
        .map(|day| cu_ui_model::DayClock {
            day,
            minute: u16::try_from(minute).ok().filter(|m| *m <= 1439),
        });
    render_private(env, h, route, root, clock, false, None)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_DateSheetClock_documentAt(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    iso: i32,
    minute: i32,
    epoch_day: jlong,
) -> jstring {
    let Some(day) = u8::try_from(iso).ok().and_then(cu_ui_model::Weekday::new) else {
        return std::ptr::null_mut();
    };
    let Some(min) = u16::try_from(minute).ok().filter(|x| *x < 1440) else {
        return std::ptr::null_mut();
    };
    if !crate::civil_day::agrees_with_weekday(epoch_day, day.iso()) {
        return std::ptr::null_mut();
    }
    let Ok(route) = env.new_string("datesheet") else {
        return std::ptr::null_mut();
    };
    render_private(
        env,
        h,
        route,
        root,
        Some(cu_ui_model::DayClock {
            day,
            minute: Some(min),
        }),
        false,
        Some(epoch_day),
    )
}

fn render_private(
    mut env: JNIEnv,
    h: i64,
    route: JString,
    root: JString,
    clock: Option<cu_ui_model::DayClock>,
    reveal_uid: bool,
    today: Option<i64>,
) -> jstring {
    let (Some(s), Some(route), Some(root)) = (
        session(h),
        string(&mut env, &route, 90),
        string(&mut env, &root, 4096),
    ) else {
        return std::ptr::null_mut();
    };
    let Ok(mut st) = s.lock() else {
        return std::ptr::null_mut();
    };
    let Ok(mut view) = st.snapshot(&route, Path::new(&root), Instant::now()) else {
        return std::ptr::null_mut();
    };
    view.local.native.sync_tools = matches!(route.as_str(), "settings" | "sync" | "autosync");
    if route == "settings" {
        view.local.native.privacy = true;
        view.local.native.backup = true;
        view.local.native.photo = true;
    }
    if matches!(route.as_str(), "home" | "idcard" | "id-card") {
        let Ok((alias, epoch)) = st.authorized_action(Path::new(&root), Instant::now()) else {
            return std::ptr::null_mut();
        };
        if matches!(route.as_str(), "idcard" | "id-card") {
            view.local.native.uid = true;
            view.local.native.photo = true;
            if reveal_uid {
                view.local.revealed_uid =
                    crate::account_alias::revealed_uid_for_verified_alias(Path::new(&root), alias)
                        .ok();
            }
        }
        // The raw app-selected photo is never accepted as HTML or a URL.
        // Read only the normalized per-account cache and retain at most 96 px.
        let path = Path::new(&root);
        let until = st.remaining_millis(Instant::now());
        let deadline = Instant::now() + std::time::Duration::from_millis(until);
        let live = || Instant::now() < deadline;
        if let Ok(ctx) =
            crate::private_services::PrivateContext::from_exclusive_lease(path, alias, epoch, &live)
        {
            if let Ok(Some(png)) = ctx.read_photo() {
                view.local.photo = crate::portrait::preview_pixels(&png)
            }
        }
    }
    view.clock = clock;
    if route == "datesheet" {
        view.local.today_epoch_day = today;
    }
    let html_route = if route == "result" { "results" } else { &route };
    let Some(html) =
        render::document_with_store_status(html_route, Some(&view), StoreStatus::Ready)
    else {
        return std::ptr::null_mut();
    };
    if st.remaining_millis(Instant::now()) == 0 {
        return std::ptr::null_mut();
    }
    doc(&env, &html)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeRevealedIdCard(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    day: i32,
    min: i32,
) -> jstring {
    let Ok(route) = env.new_string("idcard") else {
        return std::ptr::null_mut();
    };
    let clock = u8::try_from(day)
        .ok()
        .and_then(cu_ui_model::Weekday::new)
        .map(|day| cu_ui_model::DayClock {
            day,
            minute: u16::try_from(min).ok().filter(|n| *n < 1440),
        });
    render_private(env, h, route, root, clock, true, None)
}

pub(super) fn any_handles() -> bool {
    table().lock().map_or(true, |t| !t.map.is_empty())
}
