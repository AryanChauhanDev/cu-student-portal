//! Read only the two public Android properties checked by the pinned legacy
//! app. No hidden Java APIs, property enumeration, shell, or modification.

use jni::{objects::JClass, sys::jint, JNIEnv};
use std::ffi::{c_char, c_void, CStr};

unsafe extern "C" {
    fn __system_property_find(name: *const c_char) -> *const c_void;
    fn __system_property_read_callback(
        property: *const c_void,
        callback: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, u32),
        cookie: *mut c_void,
    );
}

unsafe extern "C" fn read_binary_property(
    cookie: *mut c_void,
    _name: *const c_char,
    value: *const c_char,
    _serial: u32,
) {
    if cookie.is_null() || value.is_null() {
        return;
    }
    // Bionic supplies a complete NUL-terminated value for this synchronous
    // callback. The cookie points to our caller's one-byte local result.
    let bytes = unsafe { CStr::from_ptr(value) }.to_bytes();
    unsafe {
        *cookie.cast::<i8>() = match bytes {
            b"0" => 0,
            b"1" => 1,
            _ => -1,
        };
    }
}

fn binary(name: &CStr) -> i8 {
    // These are fixed public names. Missing/inaccessible properties denote
    // unknown rather than evidence of a safe device.
    let property = unsafe { __system_property_find(name.as_ptr()) };
    if property.is_null() {
        return -1;
    }
    let mut result = -1_i8;
    // The callback completes before property_read_callback returns; it only
    // updates result and does not retain the cookie or property value.
    unsafe {
        __system_property_read_callback(
            property,
            read_binary_property,
            (&mut result as *mut i8).cast(),
        );
    }
    result
}

#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_AndroidDeviceAdmission_nativeBaselineSystemProperties(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    match (binary(c"ro.debuggable"), binary(c"ro.secure")) {
        (1, _) | (_, 0) => 1,
        (0, 1) => 0,
        _ => -1,
    }
}
