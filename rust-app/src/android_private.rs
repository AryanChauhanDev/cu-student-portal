//! Private export and account utilities. The retired photo/import native ABI
//! cannot read a caller-supplied document or receive academic data.
use super::{android_offline::session, string};
use crate::private_services::{PrivateContext, ServiceError};
use jni::{
    objects::{JByteArray, JCharArray, JClass, JString},
    sys::{jboolean, jbyteArray, jintArray, jlong},
    JNIEnv,
};
use std::{
    path::Path,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;
fn now() -> Option<i64> {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis(),
    )
    .ok()
}
fn chars(env: &mut JNIEnv, a: &JCharArray) -> Option<Zeroizing<String>> {
    if a.is_null() {
        return None;
    };
    let n = env.get_array_length(a).ok()?;
    if !(0..=4096).contains(&n) {
        return None;
    };
    let mut b = Zeroizing::new(vec![0u16; n as usize]);
    env.get_char_array_region(a, 0, &mut b).ok()?;
    String::from_utf16(&b).ok().map(Zeroizing::new)
}
pub(super) fn scoped<R>(
    h: i64,
    root: &Path,
    work: impl FnOnce(&PrivateContext) -> Result<R, ServiceError>,
) -> Option<R> {
    let _guard = super::android_reset::operation_guard()?;
    let s = session(h)?;
    let (a, g) = s
        .lock()
        .ok()?
        .authorized_action(root, Instant::now())
        .ok()?;
    let live = || {
        s.lock()
            .ok()
            .and_then(|mut st| st.authorized_action(root, Instant::now()).ok())
            == Some((a, g))
    };
    let c = PrivateContext::from_exclusive_lease(root, a, g, &live).ok()?;
    work(&c).ok()
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeExportEncryptedBackup(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    pass: JCharArray,
) -> jbyteArray {
    let (Some(root), Some(pass), Some(at)) =
        (string(&mut env, &root, 4096), chars(&mut env, &pass), now())
    else {
        return std::ptr::null_mut();
    };
    let Some(file) = scoped(h, Path::new(&root), |c| c.export_backup(&pass, at)) else {
        return std::ptr::null_mut();
    };
    env.byte_array_from_slice(&file)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeImportAcademicBackup(
    _: JNIEnv,
    _: JClass,
    _: jlong,
    _: JString,
    _: JByteArray,
    _: JCharArray,
    _: jboolean,
) -> jintArray {
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeSaveReviewedPhoto(
    _: JNIEnv,
    _: JClass,
    _: jlong,
    _: JString,
    _: JByteArray,
) -> jboolean {
    0
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeCopyableSyncStatus(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
) -> jni::sys::jstring {
    let (Some(s), Some(root), Some(at)) = (session(h), string(&mut env, &root, 4096), now()) else {
        return std::ptr::null_mut();
    };
    let Ok(mut state) = s.lock() else {
        return std::ptr::null_mut();
    };
    let Ok(s) =
        crate::receipt_text::confirmed_status(&mut state, Path::new(&root), Instant::now(), at)
    else {
        return std::ptr::null_mut();
    };
    super::doc(&env, &s)
}
