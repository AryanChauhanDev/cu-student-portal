//! Retired local academic paste API. Compatibility signatures deliberately
//! reject before parsing text, opening a database or creating a review ticket.
use crate::{offline_session::OfflineSession, sync::Section};
use std::{path::Path, time::Instant};

pub const MAX_PASTE_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalPasteAction {
    Open,
    Review,
    Confirm,
    Cancel,
}

pub fn local_paste_action(_: &str) -> Option<LocalPasteAction> {
    None
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalPasteError {
    Locked,
    StaleReview,
    UnknownSection,
    TooLarge,
    Unrecognized,
    CredentialsNotAccepted,
    StorageUnavailable,
    CuimsOnly,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PasteReviewToken(u64);

impl PasteReviewToken {
    pub fn native_value(self) -> u64 {
        self.0
    }

    pub fn from_native(value: u64) -> Option<Self> {
        (value > 0 && value <= i64::MAX as u64).then_some(Self(value))
    }
}

pub struct LocalPastePreview {
    pub token: PasteReviewToken,
    pub section: Section,
    pub rows: Vec<(String, String)>,
    pub rejected: usize,
    pub duplicate_rows: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalPasteResult {
    pub offered: usize,
    pub added: usize,
    pub preserved: usize,
    pub missing_subject: usize,
    pub rejected: usize,
}

#[derive(Default)]
pub struct LocalPasteSession {
    _sealed: (),
}

impl LocalPasteSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate(&mut self) {}

    pub fn review(
        &mut self,
        _: &mut OfflineSession,
        _: &Path,
        _: Instant,
        _: Section,
        _: &str,
    ) -> Result<LocalPastePreview, LocalPasteError> {
        Err(LocalPasteError::CuimsOnly)
    }

    pub fn confirm(
        &mut self,
        _: &mut OfflineSession,
        _: &Path,
        _: Instant,
        _: PasteReviewToken,
        _: i64,
    ) -> Result<LocalPasteResult, LocalPasteError> {
        Err(LocalPasteError::CuimsOnly)
    }
}

#[cfg(test)]
mod tests;
