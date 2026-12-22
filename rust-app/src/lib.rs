//! Rust-first CU Portal. No original Kotlin or Compose application is linked.
pub mod academics;
pub mod sync;

#[cfg(any(target_os = "android", feature = "host-jni-qa"))]
mod android;

pub mod attendance_review;

#[cfg(all(test, not(target_os = "android")))]
#[path = "../android/render.rs"]
mod android_render_tests;
pub mod persistence;

pub mod account_view;

pub mod course_targets;

pub mod account_alias;
pub mod manual_review;

#[cfg(unix)]
pub mod offline_session;
pub mod section_review;
pub mod manual_editor;
pub mod note_editor;
pub mod civil_day;

pub mod profile_editor;

#[cfg(unix)]
pub mod app_pin;

pub mod auto_sections;
pub(crate) mod profile_chain;

pub mod private_services;
pub mod local_paste;
mod portrait;
pub mod receipt_text;
