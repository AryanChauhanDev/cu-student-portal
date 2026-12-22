//! Activity-only confirmation. The official portal has no JNI bridge.
use super::{android_offline::session, android_reset::operation_guard, string};
use cu_store::AcademicClearPlan;
use jni::{
    objects::{JClass, JString},
    sys::{jlong, jlongArray},
    JNIEnv,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
struct Pending {
    h: i64,
    root: PathBuf,
    binding: [u8; 16],
    epoch: u64,
    until: Instant,
    plan: AcademicClearPlan,
}
fn pending() -> &'static Mutex<BTreeMap<i64, Pending>> {
    static M: OnceLock<Mutex<BTreeMap<i64, Pending>>> = OnceLock::new();
    M.get_or_init(Default::default)
}
pub(super) fn discard(h: i64) {
    if let Ok(mut m) = pending().lock() {
        m.retain(|_, p| p.h != h);
    }
}
fn output(env: &JNIEnv, items: &[i64]) -> jlongArray {
    let Ok(array) = env.new_long_array(items.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_long_array_region(&array, 0, items).is_err() {
        return std::ptr::null_mut();
    }
    array.into_raw()
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativePrepareAcademicClear(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
) -> jlongArray {
    let mut prepare = || -> Option<[i64; 8]> {
        let _fence = operation_guard()?;
        let a = session(h)?;
        let mut st = a.lock().ok()?;
        let root = PathBuf::from(string(&mut env, &root, 4096)?);
        let (alias, epoch) = st.authorized_action(&root, Instant::now()).ok()?;
        let plan = AcademicClearPlan::prepare_cuims(&root, alias).ok()?;
        let stamp = Instant::now();
        if st.picker_stamp(stamp) != Some((root.clone(), alias, epoch)) {
            return None;
        }
        let ticket = i64::try_from(crate::offline_session::next_nonce()?).ok()?;
        let mut reply = [0; 8];
        reply[0] = ticket;
        reply[1..].copy_from_slice(&plan.summary());
        let mut m = pending().lock().ok()?;
        m.retain(|_, p| p.h != h && stamp < p.until);
        if m.len() >= 16 {
            return None;
        }
        m.insert(
            ticket,
            Pending {
                h,
                root,
                binding: alias,
                epoch,
                until: stamp + Duration::from_secs(50),
                plan,
            },
        );
        Some(reply)
    };
    prepare()
        .map(|r| output(&env, &r))
        .unwrap_or(std::ptr::null_mut())
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeConfirmAcademicClear(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    ticket: jlong,
) -> jlongArray {
    let mut run = || -> Option<[i64; 7]> {
        let _fence = operation_guard()?;
        let a = session(h)?;
        let mut st = a.lock().ok()?;
        let mut m = pending().lock().ok()?;
        if m.get(&ticket)?.h != h {
            return None;
        }
        let p = m.remove(&ticket)?;
        drop(m);
        let root = string(&mut env, &root, 4096)?;
        if p.root != Path::new(&root)
            || Instant::now() >= p.until
            || st.authorized_action(&p.root, Instant::now()).ok()? != (p.binding, p.epoch)
        {
            return None;
        }
        p.plan
            .confirm(p.binding, || {
                let t = Instant::now();
                t < p.until
                    && st
                        .picker_stamp(t)
                        .is_some_and(|(r, b, e)| r == p.root && b == p.binding && e == p.epoch)
            })
            .ok()
    };
    run()
        .map(|r| output(&env, &r))
        .unwrap_or(std::ptr::null_mut())
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeCancelAcademicClear(
    _: JNIEnv,
    _: JClass,
    h: jlong,
    ticket: jlong,
) {
    if let Ok(mut m) = pending().lock() {
        if m.get(&ticket).is_some_and(|p| p.h == h) {
            m.remove(&ticket);
        }
    }
}
