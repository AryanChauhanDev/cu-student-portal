//! Android SAF and picker payloads only. Native receives bounded bytes, never
//! external file paths/URI handles. The application-owned noBackupFilesDir,
//! currently admitted session and fresh OS picker consent come from the host.
use super::{android_offline::session, string};
use crate::private_services::{
    PrivateContext, RestoreFormat, ServiceError, MAX_BACKUP_BYTES, MAX_PHOTO_BYTES,
};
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
fn bytes(env: &mut JNIEnv, a: &JByteArray, max: usize) -> Option<Zeroizing<Vec<u8>>> {
    if a.is_null() {
        return None;
    };
    let n = usize::try_from(env.get_array_length(a).ok()?).ok()?;
    if n == 0 || n > max {
        return None;
    };
    env.convert_byte_array(a).ok().map(Zeroizing::new)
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
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    file: JByteArray,
    pass: JCharArray,
    legacy: jboolean,
) -> jintArray {
    let (Some(root), Some(pass), Some(at)) =
        (string(&mut env, &root, 4096), chars(&mut env, &pass), now())
    else {
        return std::ptr::null_mut();
    };
    let format = match legacy {
        0 => RestoreFormat::EncryptedOnly,
        1 => RestoreFormat::ExplicitLegacyJson,
        _ => return std::ptr::null_mut(),
    };
    let Some(blob) = bytes(&mut env, &file, MAX_BACKUP_BYTES) else {
        return std::ptr::null_mut();
    };
    let Some(r) = scoped(h, Path::new(&root), |c| {
        c.restore_backup(&blob, &pass, format, at)
    }) else {
        return std::ptr::null_mut();
    };
    let (Ok(a), Ok(e), Ok(s)) = (
        i32::try_from(r.added),
        i32::try_from(r.existing),
        i32::try_from(r.skipped),
    ) else {
        return std::ptr::null_mut();
    };
    let Ok(out) = env.new_int_array(3) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&out, 0, &[a, e, s]).is_err() {
        return std::ptr::null_mut();
    }
    out.into_raw()
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeSaveReviewedPhoto(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    root: JString,
    png: JByteArray,
) -> jboolean {
    let (Some(root), Some(at)) = (string(&mut env, &root, 4096), now()) else {
        return 0;
    };
    let Some(pixels) = bytes(&mut env, &png, MAX_PHOTO_BYTES) else {
        return 0;
    };
    u8::from(scoped(h, Path::new(&root), |c| c.save_reviewed_png(&pixels, at)).is_some())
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
