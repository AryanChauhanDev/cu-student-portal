//! Transport-independent CUIMS synchronization. The Android adapter only submits
//! records explicitly visible in an official, manually authenticated WebView.
//! No HTTP client, login input, raw DOM, cookies, or device persistence lives here.

mod grid;
mod tables;
pub mod wire;
pub use grid::{
    expand_visible_grid, parse_spanned_structured_table, GridError, VisibleCell, VisibleGrid,
};
pub(crate) use tables::parse_section_table;
pub use tables::{parse_profile_grid, parse_profile_labels, parse_structured_table};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Section {
    Profile,
    Attendance,
    Timetable,
    Marks,
    Syllabus,
    Result,
    DateSheet,
    Notices,
    Messages,
    Fees,
    Leaves,
    HostelMess,
}

impl Section {
    pub const ALL: [Self; 12] = [
        Self::Profile,
        Self::Attendance,
        Self::Timetable,
        Self::Marks,
        Self::Syllabus,
        Self::Result,
        Self::DateSheet,
        Self::Notices,
        Self::Messages,
        Self::Fees,
        Self::Leaves,
        Self::HostelMess,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Profile => "Profile",
            Self::Attendance => "Attendance",
            Self::Timetable => "Timetable",
            Self::Marks => "Marks",
            Self::Syllabus => "Syllabus",
            Self::Result => "Result",
            Self::DateSheet => "Date Sheet",
            Self::Notices => "Notices",
            Self::Messages => "Messages",
            Self::Fees => "Fees",
            Self::Leaves => "Leaves",
            Self::HostelMess => "Hostel & Mess",
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum OfficialOrigin {
    Uims,
    Students,
}

impl OfficialOrigin {
    /// Accepts only a canonical browser origin, never an arbitrary URL. The
    /// adapter uses the native WebView's committed origin, not text from the page.
    pub fn parse(origin: &str) -> Option<Self> {
        match origin {
            "https://uims.cuchd.in" => Some(Self::Uims),
            "https://students.cuchd.in" => Some(Self::Students),
            _ => None,
        }
    }
}

/// Locally assigned identifier for a *verified* student, stable in the bound
/// repository. Do not use unverified UID/form input, email, or name as identity.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct StudentScope([u8; 16]);

impl StudentScope {
    /// Storage namespace only; do not include in logs or copied summaries.
    pub const fn storage_binding(self) -> [u8; 16] {
        self.0
    }

    pub fn from_local_binding(value: [u8; 16]) -> Option<Self> {
        (value != [0; 16]).then_some(Self(value))
    }
}

/// The native adapter issues a new document ID on each visible navigation
/// (including a changed semester/client-side route) and invalidates callbacks on
/// logout, lock, or destruction. It must verify the student from the official
/// page before providing a scope. No form values are passed to this interface.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Context {
    origin: OfficialOrigin,
    scope: StudentScope,
    document: u64,
}

impl Context {
    pub fn new(
        top_origin: &str,
        frame_origin: &str,
        verified_scope: StudentScope,
        document: u64,
    ) -> Option<Self> {
        let origin = OfficialOrigin::parse(top_origin)?;
        if OfficialOrigin::parse(frame_origin)? != origin || document == 0 {
            return None;
        }
        Some(Self {
            origin,
            scope: verified_scope,
            document,
        })
    }
}

#[derive(Clone, PartialEq)]
pub struct Subject {
    pub code: Option<String>,
    pub title: String,
}

impl Subject {
    fn valid(&self) -> bool {
        visible_text(&self.title)
    }
}

#[derive(Clone, PartialEq)]
pub struct Profile {
    pub name: Option<String>,
    pub course: Option<String>,
    pub section: Option<String>,
    pub mentor: Option<String>,
}

impl Profile {
    fn usable(&self) -> bool {
        [&self.name, &self.course, &self.section, &self.mentor]
            .iter()
            .any(|value| value.as_deref().is_some_and(visible_text))
    }

    fn complete(&self) -> bool {
        [&self.name, &self.course, &self.section]
            .iter()
            .all(|value| value.as_deref().is_some_and(visible_text))
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Module {
    Syllabus,
    DateSheet,
    Notices,
    Messages,
    Fees,
    Leaves,
    HostelMess,
}

impl Module {
    fn section(self) -> Section {
        match self {
            Self::Syllabus => Section::Syllabus,
            Self::DateSheet => Section::DateSheet,
            Self::Notices => Section::Notices,
            Self::Messages => Section::Messages,
            Self::Fees => Section::Fees,
            Self::Leaves => Section::Leaves,
            Self::HostelMess => Section::HostelMess,
        }
    }
}

/// Values are explicit visible fields, not a DOM/HTML dump. Display strings
/// are plain text. Missing data remains missing; an estimate is not official.
#[derive(Clone, PartialEq)]
pub enum Record {
    Profile(Profile),
    Attendance {
        subject: Subject,
        attended: u32,
        held: u32,
        reported_percent: Option<f64>,
        estimated: bool,
    },
    Timetable {
        subject: Subject,
        day: u8,
        starts_at: u16,
        ends_at: u16,
        teacher: Option<String>,
        teacher_code: Option<String>,
        group: Option<String>,
        class_type: Option<String>,
        room: Option<String>,
    },
    Mark {
        subject: Subject,
        exam: String,
        assessment_id: Option<String>,
        earned: f64,
        maximum: f64,
        semester: Option<String>,
    },
    Result {
        subject: Subject,
        semester: String,
        grade: Option<String>,
        points: Option<f64>,
        credits: Option<f64>,
    },
    Module {
        module: Module,
        title: String,
        date: Option<String>,
        details: Option<String>,
        amount: Option<f64>,
        paid: Option<f64>,
        due_amount: Option<f64>,
        status: Option<String>,
    },
}

impl Record {
    pub fn section(&self) -> Section {
        match self {
            Self::Profile(_) => Section::Profile,
            Self::Attendance { .. } => Section::Attendance,
            Self::Timetable { .. } => Section::Timetable,
            Self::Mark { .. } => Section::Marks,
            Self::Result { .. } => Section::Result,
            Self::Module { module, .. } => module.section(),
        }
    }

    pub(crate) fn valid(&self) -> bool {
        match self {
            Self::Profile(profile) => profile.usable(),
            Self::Attendance {
                subject,
                attended,
                held,
                reported_percent,
                estimated,
            } => {
                subject.valid()
                    && !*estimated
                    && attended <= held
                    && reported_percent.map_or(true, |value| {
                        value.is_finite() && (0.0..=100.0).contains(&value)
                    })
            }
            Self::Timetable {
                subject,
                day,
                starts_at,
                ends_at,
                ..
            } => {
                subject.valid() && (1..=7).contains(day) && starts_at < ends_at && *ends_at <= 1_440
            }
            Self::Mark {
                subject,
                exam,
                earned,
                maximum,
                ..
            } => {
                subject.valid()
                    && visible_text(exam)
                    && earned.is_finite()
                    && maximum.is_finite()
                    && *maximum > 0.0
                    && *earned >= 0.0
                    && earned <= maximum
            }
            Self::Result {
                subject,
                semester,
                grade,
                points,
                credits,
            } => {
                subject.valid()
                    && visible_text(semester)
                    && (grade.as_deref().is_some_and(visible_text) || points.is_some())
                    && points.map_or(true, |value| value.is_finite() && value >= 0.0)
                    && credits.map_or(true, |value| value.is_finite() && value >= 0.0)
            }
            Self::Module {
                title,
                amount,
                paid,
                due_amount,
                ..
            } => {
                visible_text(title)
                    && amount.map_or(true, f64::is_finite)
                    && paid.map_or(true, f64::is_finite)
                    && due_amount.map_or(true, f64::is_finite)
            }
        }
    }
}

fn visible_text(value: &str) -> bool {
    !value.trim().is_empty()
}

#[derive(Clone, PartialEq)]
pub struct VisibleRow {
    /// Stable semantic key chosen by the parser, not an ordinal within a page.
    /// Include dimensions the baseline can distinguish (e.g., grade semester).
    pub key: String,
    pub record: Record,
}

pub enum Capture {
    Loading,
    NoResponse,
    MissingLink,
    NoRecognizedRows,
    UncertainPage,
    SessionEnded,
    DifferentAccount,
    Rows {
        rows: Vec<VisibleRow>,
        rejected_rows: usize,
        limited: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    AutoSync,
    ReviewCurrentPage(Section),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Checking,
    MissingLink,
    NoRecognizedRows,
    NoValidRows,
    UncertainPage,
    ReadTimedOut,
    SignInAgain,
    AccountChanged,
    WaitingForSave { rows: usize, partial: bool },
    Saved { rows: usize },
    Partial { saved: usize, offered: usize },
    UnconfirmedSave,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncError {
    Busy,
    WrongAccount,
    Invalidated,
    NotReady,
    StaleResponse,
    TokenExhausted,
}

static NEXT_REQUEST: AtomicU64 = AtomicU64::new(1);

fn next_request_id() -> Result<u64, SyncError> {
    let mut current = NEXT_REQUEST.load(Ordering::Relaxed);
    loop {
        let next = current.checked_add(1).ok_or(SyncError::TokenExhausted)?;
        match NEXT_REQUEST.compare_exchange_weak(
            current,
            next,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => return Ok(current),
            Err(latest) => current = latest,
        }
    }
}
const MAX_ATTEMPTS_PER_SECTION: usize = 6;
const MAX_ROWS_PER_SECTION: usize = 4_096;
const MAX_ROW_KEY_BYTES: usize = 512;

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Request {
    id: u64,
    section: Section,
}

impl Request {
    pub fn section(self) -> Section {
        self.section
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Advance {
    RetrySameSection,
    NextSection,
    ReadyToSave,
    Stopped,
}

struct Batch {
    rows: Vec<VisibleRow>,
    partial: bool,
}

/// Implement transactionally; return *actual committed* keys, not parse counts
/// or attempted SQL operations. The store must verify that its current account
/// still matches the provided scope in the same transaction. A failed write
/// must roll back. Stable keys belong to their own section.
pub trait OfficialStore {
    type Error;
    fn commit_visible(
        &mut self,
        scope: StudentScope,
        section: Section,
        rows: &[VisibleRow],
    ) -> Result<BTreeSet<String>, Self::Error>;
}

pub struct Coordinator {
    scope: StudentScope,
    mode: Mode,
    sections: Vec<Section>,
    cursor: usize,
    attempts: usize,
    pending: Option<(Request, Context)>,
    batches: BTreeMap<Section, Batch>,
    outcomes: BTreeMap<Section, Outcome>,
    invalidated: bool,
    committed: bool,
    reviewed_context: Option<Context>,
}

impl Coordinator {
    pub fn new(scope: StudentScope, mode: Mode) -> Self {
        let sections = match mode {
            Mode::AutoSync => Section::ALL.to_vec(),
            Mode::ReviewCurrentPage(section) => vec![section],
        };
        Self {
            scope,
            mode,
            sections,
            cursor: 0,
            attempts: 0,
            pending: None,
            batches: BTreeMap::new(),
            outcomes: BTreeMap::new(),
            invalidated: false,
            committed: false,
            reviewed_context: None,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Open a single read request bound to this attested document. Only the
    /// current request can advance the state, and it is consumed once.
    pub fn request(&mut self, page: Context) -> Result<Request, SyncError> {
        if self.invalidated {
            return Err(SyncError::Invalidated);
        }
        self.require_same_student(page)?;
        if self.pending.is_some() {
            return Err(SyncError::Busy);
        }
        let section = *self.sections.get(self.cursor).ok_or(SyncError::NotReady)?;
        let id = next_request_id()?;
        let request = Request { id, section };
        self.pending = Some((request, page));
        self.outcomes.insert(section, Outcome::Checking);
        Ok(request)
    }

    pub fn receive(
        &mut self,
        request: Request,
        current: Context,
        capture: Capture,
    ) -> Result<Advance, SyncError> {
        if self.invalidated {
            return Err(SyncError::Invalidated);
        }
        let Some((expected, original)) = self.pending else {
            return Err(SyncError::StaleResponse);
        };
        // A callback for a previous request must not invalidate a new run, even
        // if the old callback carried a now-unrelated scope.
        if request != expected {
            return Err(SyncError::StaleResponse);
        }
        self.require_same_student(current)?;
        if original != current {
            self.pending = None;
            return Err(SyncError::StaleResponse);
        }
        self.pending = None;
        let outcome = match capture {
            Capture::SessionEnded => {
                self.stop(Outcome::SignInAgain);
                return Ok(Advance::Stopped);
            }
            Capture::DifferentAccount => {
                self.stop(Outcome::AccountChanged);
                return Ok(Advance::Stopped);
            }
            Capture::Loading | Capture::NoResponse => {
                self.attempts += 1;
                if self.attempts < MAX_ATTEMPTS_PER_SECTION {
                    return Ok(Advance::RetrySameSection);
                }
                Outcome::ReadTimedOut
            }
            Capture::MissingLink => Outcome::MissingLink,
            Capture::NoRecognizedRows => Outcome::NoRecognizedRows,
            Capture::UncertainPage => Outcome::UncertainPage,
            Capture::Rows {
                rows,
                rejected_rows,
                limited,
            } => self.stage(request.section, rows, rejected_rows > 0 || limited),
        };
        if matches!(self.mode, Mode::ReviewCurrentPage(_)) {
            self.reviewed_context = Some(current);
        }
        self.outcomes.insert(request.section, outcome);
        self.cursor += 1;
        self.attempts = 0;
        Ok(if self.cursor == self.sections.len() {
            Advance::ReadyToSave
        } else {
            Advance::NextSection
        })
    }

    fn stage(&mut self, section: Section, rows: Vec<VisibleRow>, mut partial: bool) -> Outcome {
        let mut by_key: BTreeMap<String, VisibleRow> = BTreeMap::new();
        let mut conflicts = BTreeSet::new();
        partial |= rows.len() > MAX_ROWS_PER_SECTION;
        for row in rows.into_iter().take(MAX_ROWS_PER_SECTION) {
            if row.record.section() != section
                || !row.record.valid()
                || !visible_text(&row.key)
                || row.key.len() > MAX_ROW_KEY_BYTES
            {
                partial = true;
                continue;
            }
            if conflicts.contains(&row.key) {
                continue;
            }
            if let Some(previous) = by_key.get(&row.key) {
                if previous != &row {
                    let key = row.key;
                    by_key.remove(&key);
                    conflicts.insert(key);
                    partial = true;
                }
                continue;
            }
            if let Record::Profile(profile) = &row.record {
                partial |= !profile.complete();
            }
            by_key.insert(row.key.clone(), row);
        }
        if section == Section::Profile && by_key.len() > 1 {
            // Multiple apparent profiles in a single student's document are not
            // merged into a synthetic profile.
            return Outcome::UncertainPage;
        }
        if by_key.is_empty() {
            return if partial {
                Outcome::NoValidRows
            } else {
                Outcome::NoRecognizedRows
            };
        }
        let rows: Vec<_> = by_key.into_values().collect();
        let count = rows.len();
        self.batches.insert(section, Batch { rows, partial });
        Outcome::WaitingForSave {
            rows: count,
            partial,
        }
    }

    /// Surface this only in the explicit review flow, not clipboard/telemetry.
    pub fn review(&self, section: Section) -> Option<&[VisibleRow]> {
        if self.mode != Mode::ReviewCurrentPage(section) || self.invalidated {
            return None;
        }
        self.batches
            .get(&section)
            .map(|batch| batch.rows.as_slice())
    }

    /// Called automatically after Auto Sync collection, or only after the user
    /// confirms the explicit Review Current Page screen. Validate the still
    /// current account, not stale snapshot identity, before writing any rows.
    pub fn commit<S: OfficialStore>(
        &mut self,
        current: Context,
        store: &mut S,
    ) -> Result<(), SyncError> {
        if self.invalidated {
            return Err(SyncError::Invalidated);
        }
        self.require_same_student(current)?;
        if self.committed || self.cursor != self.sections.len() || self.pending.is_some() {
            return Err(SyncError::NotReady);
        }
        if self
            .reviewed_context
            .is_some_and(|reviewed| reviewed != current)
        {
            self.stop(Outcome::Cancelled);
            return Err(SyncError::StaleResponse);
        }
        for (section, batch) in std::mem::take(&mut self.batches) {
            let expected: BTreeSet<_> = batch.rows.iter().map(|row| row.key.as_str()).collect();
            let offered = expected.len();
            let outcome = match store.commit_visible(self.scope, section, &batch.rows) {
                Ok(receipt)
                    if !receipt.is_empty()
                        && receipt.iter().all(|key| expected.contains(key.as_str())) =>
                {
                    if receipt.len() == offered && !batch.partial {
                        Outcome::Saved { rows: offered }
                    } else {
                        Outcome::Partial {
                            saved: receipt.len(),
                            offered,
                        }
                    }
                }
                _ => Outcome::UnconfirmedSave,
            };
            self.outcomes.insert(section, outcome);
        }
        self.committed = true;
        Ok(())
    }

    /// On logout/lock/back/activity teardown, discard staged data without writes.
    pub fn cancel(&mut self) {
        self.stop(Outcome::Cancelled);
    }

    pub fn outcome(&self, section: Section) -> Option<Outcome> {
        self.outcomes.get(&section).copied()
    }

    /// Does not include student scope, page URLs, titles, keys, or any records.
    /// The caller may separately prefix the trusted installed build version.
    pub fn copyable_status(&self) -> String {
        self.sections
            .iter()
            .filter_map(|section| {
                self.outcome(*section)
                    .map(|outcome| format!("{}: {}", section.label(), outcome.label()))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn require_same_student(&mut self, page: Context) -> Result<(), SyncError> {
        if page.scope == self.scope {
            return Ok(());
        }
        self.stop(Outcome::AccountChanged);
        Err(SyncError::WrongAccount)
    }

    fn stop(&mut self, outcome: Outcome) {
        if self.committed || self.invalidated {
            return;
        }
        self.invalidated = true;
        self.pending = None;
        self.batches.clear();
        for section in &self.sections {
            self.outcomes.insert(*section, outcome);
        }
    }
}

impl Outcome {
    fn label(self) -> String {
        match self {
            Self::Checking => "Checking",
            Self::MissingLink => "Link unavailable",
            Self::NoRecognizedRows => "No recognized rows",
            Self::NoValidRows => "No valid rows",
            Self::UncertainPage => "Could not verify page",
            Self::ReadTimedOut => "Read timed out",
            Self::SignInAgain => "Sign in again",
            Self::AccountChanged => "Account changed; nothing imported",
            Self::WaitingForSave { .. } => "Found rows, pending save",
            Self::Saved { rows } => return format!("Saved ({rows})"),
            Self::Partial { saved, offered } => {
                return format!(
                    "Partial: saved {saved}/{offered} valid rows; some data may be missing"
                )
            }
            Self::UnconfirmedSave => "Save failed or unconfirmed",
            Self::Cancelled => "Cancelled",
        }
        .to_owned()
    }
}

#[cfg(test)]
mod tests;
