//! Retired Android import ABI. Do not read or retain the submitted strings.
use super::doc;
use jni::{
    objects::{JClass, JString},
    sys::{jlong, jstring},
    JNIEnv,
};

pub(super) fn discard(_: i64) {}

fn declined(env: &JNIEnv) -> jstring {
    doc(env, r#"{"status":"cuims-only","source":"disabled"}"#)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_PasteNative_review(
    env: JNIEnv,
    _: JClass,
    _: jlong,
    _: JString,
    _: JString,
    _: JString,
) -> jstring {
    declined(&env)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_PasteNative_confirm(
    env: JNIEnv,
    _: JClass,
    _: jlong,
    _: JString,
    _: jlong,
) -> jstring {
    declined(&env)
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_PasteNative_cancel(
    _: JNIEnv,
    _: JClass,
    _: jlong,
    _: jlong,
) {
}
