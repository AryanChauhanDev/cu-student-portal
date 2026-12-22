//! Trusted native PIN dialogs only. Never register these methods with a WebView.
//! JNI stages are bound to a native Activity handle, challenged prompt and
//! confirmed no-backup directory; another caller cannot supply local scope.
use super::{android_offline::session, string};
use crate::{
    app_pin::Attempt,
    offline_session::{PinOperation, PinStage},
};
use jni::{
    objects::{JByteArray, JClass, JString},
    sys::{jint, jlong},
    JNIEnv,
};
use std::{path::Path, time::Instant};
use zeroize::Zeroizing;

const UNAVAILABLE: jint = 0;
const READY: jint = 1;
const SETUP: jint = 2;
const LOCKED_OUT: jint = 3;
const PIN_STATUS_BASE: jint = 100;
const WRONG_BASE: jint = 200;

pub(super) fn status_code(status: PinStage) -> jint {
    match status {
        PinStage::SetupRequired => SETUP,
        PinStage::LockedOut => LOCKED_OUT,
        PinStage::Required { length, remaining } => {
            PIN_STATUS_BASE + jint::from(remaining) * 10 + jint::from(length)
        }
    }
}
fn outcome(attempt: Attempt) -> jint {
    match attempt {
        Attempt::Verified => READY,
        Attempt::Wrong { remaining, .. } => WRONG_BASE + jint::from(remaining),
        Attempt::LockedOut => LOCKED_OUT,
        Attempt::NotEnrolled => UNAVAILABLE,
    }
}
struct Input {
    bytes: Zeroizing<[u8; 6]>,
    len: usize,
}
impl Input {
    fn data(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.len]
    }
}
fn read_input(env: &mut JNIEnv, array: &JByteArray) -> Option<Input> {
    if array.is_null() {
        return None;
    }
    let len = usize::try_from(env.get_array_length(array).ok()?).ok()?;
    let mut scratch = Zeroizing::new([0i8; 6]);
    if len > 6 {
        return None;
    }
    env.get_byte_array_region(array, 0, &mut scratch[..len])
        .ok()?;
    // Java controller independently clears its scratch buffers in finally.
    env.set_byte_array_region(array, 0, &[0i8; 6][..len]).ok()?;
    let mut bytes = Zeroizing::new([0u8; 6]);
    for i in 0..len {
        bytes[i] = scratch[i] as u8;
    }
    Some(Input { bytes, len })
}
fn exact_token(token: jlong) -> Option<u64> {
    u64::try_from(token).ok().filter(|n| *n > 0)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_NativePinPrompt_nativeStage(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    token: jlong,
    root: JString,
) -> jint {
    let (Some(session), Some(n), Some(p)) = (
        session(handle),
        exact_token(token),
        string(&mut env, &root, 4096),
    ) else {
        return UNAVAILABLE;
    };
    let Ok(mut st) = session.lock() else {
        return UNAVAILABLE;
    };
    st.pin_stage(Path::new(&p), n, Instant::now())
        .map_or(UNAVAILABLE, status_code)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_NativePinPrompt_nativeStageRemainingMillis(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    token: jlong,
    root: JString,
) -> jlong {
    let (Some(session), Some(n), Some(p)) = (
        session(handle),
        exact_token(token),
        string(&mut env, &root, 4096),
    ) else {
        return 0;
    };
    let Ok(mut st) = session.lock() else { return 0 };
    st.pin_remaining_millis(Path::new(&p), n, Instant::now()) as jlong
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_NativePinPrompt_nativeFinishUnlock(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    token: jlong,
    root: JString,
    operation: jint,
    first: JByteArray,
    repeat: JByteArray,
) -> jint {
    let first = read_input(&mut env, &first);
    let repeat = read_input(&mut env, &repeat);
    let (Some(session), Some(n), Some(p), Some(mut first), Some(mut repeat)) = (
        session(handle),
        exact_token(token),
        string(&mut env, &root, 4096),
        first,
        repeat,
    ) else {
        return UNAVAILABLE;
    };
    let Ok(mut st) = session.lock() else {
        return UNAVAILABLE;
    };
    let now = Instant::now();
    let root = Path::new(&p);
    match operation {
        1 if first.len == 0 && repeat.len == 0 => {
            if st.skip_pin_setup(root, n, now).is_ok() {
                READY
            } else {
                UNAVAILABLE
            }
        }
        2 => {
            if st
                .enroll_initial_pin(root, n, now, first.data(), repeat.data())
                .is_ok()
            {
                READY
            } else {
                UNAVAILABLE
            }
        }
        3 if repeat.len == 0 => st
            .submit_pin(root, n, now, first.data())
            .map_or(UNAVAILABLE, outcome),
        _ => UNAVAILABLE,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_NativePinPrompt_nativeRequestSetting(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    kind: jint,
    root: JString,
) -> jlong {
    let op = match kind {
        1 => PinOperation::Enroll,
        2 => PinOperation::Change,
        3 => PinOperation::Disarm,
        4 => PinOperation::BiometricOn,
        5 => PinOperation::BiometricOff,
        _ => return 0,
    };
    let (Some(session), Some(p)) = (session(handle), string(&mut env, &root, 4096)) else {
        return 0;
    };
    let Ok(mut st) = session.lock() else { return 0 };
    st.request_pin_setting(Path::new(&p), Instant::now(), op)
        .ok()
        .and_then(|x| jlong::try_from(x).ok())
        .unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_NativePinPrompt_nativeApplySetting(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    token: jlong,
    root: JString,
    current: JByteArray,
    proposed: JByteArray,
    repeat: JByteArray,
) -> jint {
    let current = read_input(&mut env, &current);
    let proposed = read_input(&mut env, &proposed);
    let repeat = read_input(&mut env, &repeat);
    let (Some(session), Some(n), Some(p), Some(mut current), Some(mut proposed), Some(mut repeat)) = (
        session(handle),
        exact_token(token),
        string(&mut env, &root, 4096),
        current,
        proposed,
        repeat,
    ) else {
        return UNAVAILABLE;
    };
    let Ok(mut st) = session.lock() else {
        return UNAVAILABLE;
    };
    st.apply_pin_setting(
        Path::new(&p),
        n,
        Instant::now(),
        current.data(),
        proposed.data(),
        repeat.data(),
    )
    .map_or(UNAVAILABLE, outcome)
}

/// Activity-only admission classification before opening an official pane. It
/// never reads WebView cookies or returns auth data. Unbound permits only the
/// first explicit official login; the returning case needs a current lease.
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_NativePinPrompt_nativePortalAccess(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    root: JString,
) -> jint {
    let Some(path) = string(&mut env, &root, 4096) else {
        return 0;
    };
    let root = Path::new(&path);
    match crate::account_alias::bound_after_system_unlock(root) {
        Ok(None) => 1,
        Ok(Some(expected)) => {
            if let Some(session) = session(handle) {
                if let Ok(mut state) = session.lock() {
                    if state
                        .authorized_portal_action(root, Instant::now())
                        .is_ok_and(|alias| alias == expected)
                    {
                        return 3;
                    }
                }
            }
            2
        }
        Err(_) => 0,
    }
}

/// Serialize official writes through the private registry decision so a second
/// first-login callback cannot inherit the before-first-bind admission. An
/// already-authorized write linearizes here; lifecycle revocation cannot undo
/// its transaction, but the host discards any result after its pane invalidates.
pub(super) fn with_official_write<T>(
    handle: jlong,
    root: &Path,
    f: impl FnOnce() -> T,
) -> Option<T> {
    static DISPATCH: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _dispatch = DISPATCH.lock().ok()?;
    match crate::account_alias::bound_after_system_unlock(root).ok()? {
        None if handle == 0 => Some(f()),
        Some(expected) => {
            let active = session(handle)?;
            let mut state = active.lock().ok()?;
            if state.authorized_portal_action(root, Instant::now()).ok()? != expected {
                return None;
            }
            // Keep the lease serialized through the explicit accepted store action.
            let result = f();
            drop(state);
            Some(result)
        }
        _ => None,
    }
}

#[cfg(test)]
mod portal_tests {
    use super::*;
    use crate::account_alias::bind_confirmed;
    #[test]
    fn old_and_handle_zero_commit_are_only_first_confirmed_bind_routes() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let path = std::env::temp_dir().join(format!(
            "cu-first-portal-grant-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        assert!(
            with_official_write(1, &path, || ()).is_none(),
            "unbound first flow cannot pass a fake handle"
        );
        assert!(
            with_official_write(0, &path, || bind_confirmed(&path, "QAPORTAL771"))
                .unwrap()
                .is_ok()
        );
        assert!(
            with_official_write(0, &path, || ()).is_none(),
            "legacy zero-handle path is refused after first account bind"
        );
        assert!(
            with_official_write(1, &path, || ()).is_none(),
            "unverified returning handle refused"
        );
        std::fs::remove_dir_all(path).unwrap();
    }
}
