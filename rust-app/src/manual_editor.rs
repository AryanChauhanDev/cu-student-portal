//! Retired academic editor API. Only display metadata types are still used
//! by display preferences; no caller can mint an academic write ticket.
use cu_store::{ManualKind as K, RowVersion, ScopedStore};
use serde::Serialize;

#[derive(Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}
#[derive(Serialize)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub widget: &'static str,
    pub required: bool,
    pub value: String,
    pub choices: Vec<Choice>,
}
#[derive(Serialize)]
pub struct EditorSheet {
    pub title: String,
    pub fields: Vec<Field>,
    pub can_delete: bool,
}
pub struct Editor {
    sheet: EditorSheet,
}
pub struct DeleteConfirmation {
    _sealed: (),
}
#[derive(Debug, PartialEq, Eq)]
pub enum EditorError {
    Invalid(&'static str),
    Unavailable,
    ChangedOrProtected,
    CuimsOnly,
}

pub type Result<T> = std::result::Result<T, EditorError>;

impl Editor {
    pub fn sheet(&self) -> &EditorSheet {
        &self.sheet
    }

    pub fn cancel(self) {}
}

pub fn open(
    _store: &ScopedStore,
    _binding: [u8; 16],
    _kind: K,
    _id: Option<i64>,
    _module_kind: Option<&str>,
) -> Result<Editor> {
    Err(EditorError::CuimsOnly)
}

pub fn submit(
    _store: &mut ScopedStore,
    _binding: [u8; 16],
    _editor: &mut Editor,
    _input: &[(String, String)],
    _at: i64,
) -> Result<RowVersion> {
    Err(EditorError::CuimsOnly)
}

pub fn request_delete(_editor: &Editor) -> Result<DeleteConfirmation> {
    Err(EditorError::CuimsOnly)
}

pub fn confirm_delete(
    _store: &mut ScopedStore,
    _binding: [u8; 16],
    _ticket: DeleteConfirmation,
) -> Result<()> {
    Err(EditorError::CuimsOnly)
}
