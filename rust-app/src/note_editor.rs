//! Retired local academic annotations. Existing legacy notes remain on disk,
//! but no edit route or direct host caller can mutate or display them as CUIMS.
use crate::manual_editor::{EditorError, EditorSheet, Result};
use cu_store::ScopedStore;

pub fn command(_: &str) -> Option<(i64, bool)> {
    None
}

pub struct NoteEditor {
    pub sheet: EditorSheet,
    _sealed: (),
}

impl NoteEditor {
    pub fn open(_: &ScopedStore, _: [u8; 16], _: i64, _: bool) -> Result<Self> {
        Err(EditorError::CuimsOnly)
    }

    pub fn save(
        &mut self,
        _: &mut ScopedStore,
        _: [u8; 16],
        _: &[(String, String)],
        _: i64,
    ) -> Result<()> {
        Err(EditorError::CuimsOnly)
    }
}
