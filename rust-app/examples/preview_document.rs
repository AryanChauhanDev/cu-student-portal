//! Offline QA driver for the exact Rust renderer used by the Android JNI entry.
//! It performs no network I/O and accepts only the renderer's closed set of routes.
use cu_portal::{academics, civil_day, course_targets, scenario};
#[path = "../android/render.rs"]
mod render;
fn main() {
    let mut args = std::env::args().skip(1);
    let Some(route) = args.next() else {
        std::process::exit(2)
    };
    if args.next().is_some() || route.len() > 256 {
        std::process::exit(2);
    }
    let Some(html) = render::document(&route) else {
        std::process::exit(3)
    };
    print!("{html}");
}
