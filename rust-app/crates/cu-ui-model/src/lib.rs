//! Portable presentation contract for the isolated CU Portal rewrite.
//! This crate does not collect credentials, unlock devices, open network sessions,
//! read student data, or persist settings. The platform handles those boundaries.
#![forbid(unsafe_code)]
mod route;
mod shell;
mod view;
pub use route::*;
pub use shell::*;
pub use view::*;
mod filters;
pub use filters::*;

mod records;
pub use records::*;

mod paths;
pub use paths::*;
mod photo;
pub use photo::LocalPhoto;
