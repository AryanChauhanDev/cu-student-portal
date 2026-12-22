//! Bounded native wire for the explicit official-section WebView capture.
//! Page data never selects storage or authenticates a new account.

use super::{
    parse_profile_labels, parse_structured_table, Capture, Context, OfficialOrigin, Section,
};
use crate::attendance_review::{review_official_table, AttendanceEvidence};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::BTreeSet;

pub const VISIBLE_SECTION_JS: &str =
    include_str!("../../android/src/main/assets/cuims_visible_section.js");

const MAX_OUTER: usize = 256 * 1024;
const MAX_INNER: usize = 128 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WireError {
    Malformed,
    TooLarge,
    WrongOrigin,
    WrongSection,
    WrongAccount,
    Unavailable,
    SignInRequired,
}

impl Section {
    pub fn capture_key(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Attendance => "attendance",
            Self::Timetable => "timetable",
            Self::Marks => "marks",
            Self::Syllabus => "syllabus",
            Self::Result => "result",
            Self::DateSheet => "date-sheet",
            Self::Notices => "notices",
            Self::Messages => "messages",
            Self::Fees => "fees",
            Self::Leaves => "leaves",
            Self::HostelMess => "hostel-mess",
        }
    }
}

#[derive(Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct WireTable {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

#[derive(Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Snapshot {
    ok: bool,
    origin: String,
    student_uid: String,
    section: String,
    selected_semester: Option<String>,
    official_cgpa: Option<String>,
    profile: Vec<[String; 2]>,
    tables: Vec<WireTable>,
    truncated: bool,
    rejected_rows: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Failure {
    ok: bool,
    error: String,
}

/// This result does not expose any student UID. Official CGPA is distinct
/// metadata, never produced by averaging rows here and never counted as saved.
pub struct OfficialObservation {
    pub capture: Capture,
    pub official_cgpa: Option<f64>,
}

pub fn capture_from_wire(
    context: Context,
    target: Section,
    expected_origin: &str,
    expected_student: &str,
    wire: &str,
) -> Result<OfficialObservation, WireError> {
    if OfficialOrigin::parse(expected_origin).ok_or(WireError::WrongOrigin)? != context.origin {
        return Err(WireError::WrongOrigin);
    }
    let sealed = seal_official_capture(target, expected_origin, wire)?;
    let expected = expected_student.trim().to_ascii_uppercase();
    if !canonical_uid(&expected) || sealed.observed_uid() != expected {
        return Err(WireError::WrongAccount);
    }
    sealed.preview()
}

fn parse_validated_preview(
    target: Section,
    parsed: &Snapshot,
) -> Result<OfficialObservation, WireError> {
    parse_preview_fields(target, &parsed.profile, &parsed.tables, parsed.selected_semester.as_deref(),
        parsed.official_cgpa.as_deref(), parsed.rejected_rows, parsed.truncated)
}

fn parse_preview_fields(
    target: Section,
    profile: &[[String; 2]],
    tables: &[WireTable],
    pins: Option<&str>,
    official_cgpa: Option<&str>,
    rejected: usize,
    truncated: bool,
) -> Result<OfficialObservation, WireError> {
    if target == Section::Profile {
        let entries: Vec<_> = profile
            .iter()
            .map(|pair| (pair[0].as_str(), pair[1].as_str()))
            .collect();
        let capture = merge_partial(
            parse_profile_labels(Some(Section::Profile), &entries),
            rejected,
            truncated,
        );
        return Ok(OfficialObservation {
            capture,
            official_cgpa: None,
        });
    }
    let mut rows = Vec::new();
    let mut rejected_rows = rejected;
    let mut limited = truncated;
    let mut recognized = tables.is_empty() && official_cgpa.is_some();
    for table in tables {
        let capture = if target == Section::Attendance {
            let mut grid = vec![table.headers.clone()];
            grid.extend(table.rows.iter().cloned());
            attendance_preview(&grid)
        } else {
            let headers: Vec<_> = table.headers.iter().map(String::as_str).collect();
            let data: Vec<Vec<_>> = table
                .rows
                .iter()
                .map(|row| row.iter().map(String::as_str).collect())
                .collect();
            let refs: Vec<_> = data.iter().map(Vec::as_slice).collect();
            parse_structured_table(target, Some(target), pins, &headers, &refs)
        };
        match capture {
            Capture::Rows {
                rows: valid,
                rejected_rows: bad,
                limited: partial,
            } => {
                rows.extend(valid);
                rejected_rows += bad;
                limited |= partial;
                recognized = true;
            }
            Capture::DifferentAccount => return Err(WireError::WrongAccount),
            Capture::SessionEnded => return Err(WireError::SignInRequired),
            _ => rejected_rows += 1,
        }
    }
    let capture = if recognized {
        Capture::Rows {
            rows,
            rejected_rows,
            limited,
        }
    } else {
        Capture::UncertainPage
    };
    Ok(OfficialObservation {
        capture,
        official_cgpa: official_cgpa.and_then(cgpa),
    })
}

fn attendance_preview(grid: &[Vec<String>]) -> Capture {
    let Ok(reviewed) = review_official_table(grid) else {
        return Capture::UncertainPage;
    };
    let mut rejected_rows = reviewed.rejected + reviewed.duplicate_rows;
    let mut rows = Vec::with_capacity(reviewed.rows.len());
    for draft in reviewed.rows {
        let AttendanceEvidence::Counts {
            observed,
            portal_percent,
            percent_mismatch: false,
        } = draft.evidence
        else {
            rejected_rows += 1;
            continue;
        };
        let key = draft.code.as_deref().map_or_else(
            || format!("title:{}", draft.title.trim().to_lowercase()),
            |code| format!("code:{}", code.trim().to_lowercase()),
        );
        rows.push(super::VisibleRow {
            key,
            record: super::Record::Attendance {
                subject: super::Subject {
                    code: draft.code,
                    title: draft.title,
                },
                attended: observed.attended(),
                held: observed.total(),
                reported_percent: portal_percent,
                estimated: false,
            },
        });
    }
    Capture::Rows {
        rows,
        rejected_rows,
        limited: false,
    }
}

fn merge_partial(capture: Capture, more_rejected: usize, truncated: bool) -> Capture {
    match capture {
        Capture::Rows {
            rows,
            rejected_rows,
            limited,
        } => Capture::Rows {
            rows,
            rejected_rows: rejected_rows + more_rejected,
            limited: limited || truncated,
        },
        result => result,
    }
}

fn field_text(value: &str, max: usize) -> bool {
    value.len() <= max && !value.chars().any(|character| character.is_control())
}
fn canonical_uid(value: &str) -> bool {
    (5..=24).contains(&value.len())
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value.bytes().any(|b| b.is_ascii_digit())
        && value
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
}
fn cgpa(value: &str) -> Option<f64> {
    if value.is_empty()
        || value.len() > 6
        || !value.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return None;
    }
    value
        .parse::<f64>()
        .ok()
        .filter(|v| (0.0..=10.0).contains(v))
}

fn headers_for(section: Section) -> &'static [&'static str] {
    match section {
        Section::Profile => &[],
        Section::Attendance => &[
            "Subject",
            "Course Code",
            "Present",
            "Total",
            "Absent",
            "Attendance %",
        ],
        Section::Timetable => &[
            "Subject",
            "Course Code",
            "Day",
            "Time Slot",
            "Start Time",
            "End Time",
            "Room",
            "Teacher",
            "E-Code",
            "Group",
            "Class Type",
            "Semester",
        ],
        Section::Marks => &[
            "Subject",
            "Course Code",
            "Exam Name",
            "Exam ID",
            "Marks Obtained",
            "Max Marks",
            "Semester",
        ],
        Section::Result => &[
            "Subject",
            "Course Code",
            "Grade",
            "Grade Point",
            "Credits",
            "Semester",
        ],
        Section::Syllabus => &["Topic", "Course Code", "Details", "Date"],
        Section::DateSheet => &[
            "Subject",
            "Course Code",
            "Exam Date",
            "Exam Time",
            "Room",
            "Seat Number",
        ],
        Section::Notices => &["Notice Title", "Posted Date", "Details", "Notice ID"],
        Section::Messages => &["Subject", "Received Date", "Message", "Sender", "Message ID"],
        Section::Fees => &[
            "Fee Type",
            "Receipt No",
            "Total Amount",
            "Paid Amount",
            "Due Amount",
            "Date",
            "Due Date",
            "Payment Date",
            "Status",
        ],
        Section::Leaves => &[
            "Leave Type",
            "Date",
            "From Date",
            "To Date",
            "Applied Date",
            "Status",
            "Application ID",
        ],
        Section::HostelMess => &["Hostel", "Date", "Details", "Status"],
    }
}
/// Validated, opaque capture for native one-use review/confirmation. No Debug,
/// Display or serde export: it cannot emit a student identifier or visible rows.
/// Equality ignores JSON field order and transport wrapping, but retains table
/// order, row values, UID, section, metadata, and every limitation flag.
#[derive(Eq, PartialEq)]
pub(crate) struct OfficialCaptureSeal(Section, Snapshot);

impl OfficialCaptureSeal {
    /// Only for native controlled account binding, never render or log this.
    pub(crate) fn observed_uid(&self) -> &str {
        &self.1.student_uid
    }

    /// Build a redaction-safe typed preview without creating any account,
    /// namespace, storage handle, authorization capability or on-disk file.
    pub(crate) fn preview(&self) -> Result<OfficialObservation, WireError> {
        parse_validated_preview(self.0, &self.1)
    }
}

/// The caller has independently verified the currently committed official
/// WebView origin and explicit section action. This never creates a binding.
pub(crate) fn seal_official_capture(
    target: Section,
    expected_origin: &str,
    wire: &str,
) -> Result<OfficialCaptureSeal, WireError> {
    if OfficialOrigin::parse(expected_origin).is_none() {
        return Err(WireError::WrongOrigin);
    }
    let wire = decode_wire(wire, MAX_OUTER, MAX_INNER)?;
    read_capture(target, expected_origin, &wire)
        .map(|captured| OfficialCaptureSeal(target, captured))
}

fn decode_wire(raw: &str, max_outer: usize, max_inner: usize) -> Result<Cow<'_, str>, WireError> {
    if raw.len() > max_outer {
        return Err(WireError::TooLarge);
    }
    let mut wire = Cow::Borrowed(raw);
    for _ in 0..2 {
        if !wire.trim_start().starts_with('"') {
            break;
        }
        wire = Cow::Owned(serde_json::from_str::<String>(&wire).map_err(|_| WireError::Malformed)?);
        if wire.len() > max_outer {
            return Err(WireError::TooLarge);
        }
    }
    if wire.trim_start().starts_with('"') {
        return Err(WireError::Malformed);
    }
    if wire.len() > max_inner {
        return Err(WireError::TooLarge);
    }
    Ok(wire)
}

fn read_capture(target: Section, expected_origin: &str, wire: &str) -> Result<Snapshot, WireError> {
    let snap: Snapshot = match serde_json::from_str(wire) {
        Ok(value) => value,
        Err(_) => {
            let failure: Failure = serde_json::from_str(wire).map_err(|_| WireError::Malformed)?;
            if failure.ok {
                return Err(WireError::Malformed);
            }
            return Err(match failure.error.as_str() {
                "wrong_origin" | "not_main_frame" => WireError::WrongOrigin,
                "wrong_section" => WireError::WrongSection,
                "ambiguous_student_uid" | "missing_student_uid" => WireError::WrongAccount,
                "sign_in" => WireError::SignInRequired,
                "capture_limit" => WireError::TooLarge,
                "not_ready" | "section_unavailable" | "ambiguous_section" | "capture_failed" => {
                    WireError::Unavailable
                }
                _ => WireError::Malformed,
            });
        }
    };
    if !snap.ok {
        return Err(WireError::Malformed);
    }
    if snap.origin != expected_origin {
        return Err(WireError::WrongOrigin);
    }
    if snap.section != target.capture_key() {
        return Err(WireError::WrongSection);
    }
    if !canonical_uid(&snap.student_uid) {
        return Err(WireError::WrongAccount);
    }
    validate_capture_fields(target, snap.selected_semester.as_deref(), snap.official_cgpa.as_deref(),
        &snap.profile, &snap.tables, snap.rejected_rows)?;
    Ok(snap)
}

fn validate_capture_fields(
    target: Section,
    selected_semester: Option<&str>,
    official_cgpa: Option<&str>,
    profile: &[[String; 2]],
    tables: &[WireTable],
    rejected_rows: usize,
) -> Result<(), WireError> {
    if rejected_rows > 800 || tables.len() > 4 || profile.len() > 4 {
        return Err(WireError::TooLarge);
    }
    if (target != Section::Profile && !profile.is_empty())
        || (target == Section::Profile && !tables.is_empty())
        || (target != Section::Result && official_cgpa.is_some())
        || official_cgpa
            .is_some_and(|value| cgpa(value).is_none())
        || (!matches!(target, Section::Marks | Section::Result | Section::Timetable)
            && selected_semester.is_some())
        || selected_semester.is_some_and(|semester| {
            semester
                .parse::<u8>()
                .ok()
                .is_none_or(|value| !(1..=12).contains(&value) || value.to_string() != semester)
        })
    {
        return Err(WireError::Malformed);
    }
    if profile.iter().any(|[label, value]| {
        ![
            "Student Name",
            "Programme Name",
            "Class Section",
            "Mentor Name",
        ]
        .contains(&label.as_str())
            || !field_text(value, 240)
    }) {
        return Err(WireError::Malformed);
    }
    for table in tables {
        let columns = table.headers.len();
        let mut seen = BTreeSet::new();
        if !(2..=12).contains(&columns) || table.rows.len() > 200 {
            return Err(WireError::TooLarge);
        }
        if table
            .headers
            .iter()
            .any(|header| !headers_for(target).contains(&header.as_str()) || !seen.insert(header))
        {
            return Err(WireError::Malformed);
        }
        if table
            .rows
            .iter()
            .any(|row| row.len() != columns || row.iter().any(|cell| !field_text(cell, 640)))
        {
            return Err(WireError::Malformed);
        }
    }
    Ok(())
}

// Accepted only by the native foreground Profile-chain state machine. Unlike
// Snapshot this has NO studentUid, and cannot become an OfficialCaptureSeal.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ProvisionalSnapshot {
    ok: bool,
    origin: String,
    identity_status: String,
    #[serde(default, deserialize_with = "explicit_observed_uid")]
    observed_uid: Option<String>,
    section: String,
    selected_semester: Option<String>,
    official_cgpa: Option<String>,
    profile: Vec<[String; 2]>,
    tables: Vec<WireTable>,
    truncated: bool,
    rejected_rows: usize,
}

/// A generic account-header label can only constrain an already verified
/// Profile chain. It is never promoted to a verified studentUid proof.
pub(crate) enum ProvisionalIdentity {
    NotVisible,
    ObservedUnqualified(String),
}
impl ProvisionalIdentity {
    pub(crate) fn agrees_with(&self, pinned: &str) -> bool {
        match self { Self::NotVisible => true, Self::ObservedUnqualified(uid) => uid == pinned }
    }
}
fn explicit_observed_uid<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    // Missing is allowed for not-visible; explicit null is not a third state.
    String::deserialize(deserializer).map(Some)
}
fn provisional_identity(status: &str, observed: Option<String>) -> Result<ProvisionalIdentity, WireError> {
    match (status, observed) {
        ("not-visible", None) => Ok(ProvisionalIdentity::NotVisible),
        ("observed-unqualified", Some(uid)) if canonical_uid(&uid) => Ok(ProvisionalIdentity::ObservedUnqualified(uid)),
        _ => Err(WireError::WrongAccount),
    }
}
pub(crate) struct ProvisionalObservation {
    pub(crate) identity: ProvisionalIdentity,
    pub(crate) observation: OfficialObservation,
}

pub(crate) fn provisional_capture(
    target: Section, expected_origin: &str, wire: &str,
) -> Result<ProvisionalObservation, WireError> {
    if OfficialOrigin::parse(expected_origin).is_none() { return Err(WireError::WrongOrigin); }
    if target == Section::Profile { return Err(WireError::WrongAccount); }
    let wire = decode_wire(wire, MAX_OUTER, MAX_INNER)?;
    let snap: ProvisionalSnapshot = serde_json::from_str(&wire).map_err(|_| WireError::Malformed)?;
    if !snap.ok { return Err(WireError::Malformed); }
    let identity = provisional_identity(&snap.identity_status, snap.observed_uid)?;
    if snap.origin != expected_origin { return Err(WireError::WrongOrigin); }
    if snap.section != target.capture_key() { return Err(WireError::WrongSection); }
    validate_capture_fields(target, snap.selected_semester.as_deref(), snap.official_cgpa.as_deref(),
        &snap.profile, &snap.tables, snap.rejected_rows)?;
    let observation = parse_preview_fields(target, &snap.profile, &snap.tables, snap.selected_semester.as_deref(),
        snap.official_cgpa.as_deref(), snap.rejected_rows, snap.truncated)?;
    Ok(ProvisionalObservation { identity, observation })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ProvisionalLink {
    ok: bool,
    origin: String,
    identity_status: String,
    #[serde(default, deserialize_with = "explicit_observed_uid")]
    observed_uid: Option<String>,
    section: String,
    route: String,
}

pub(crate) fn provisional_link(
    target: Section, expected_origin: &str, wire: &str,
) -> Result<(ProvisionalIdentity, String), WireError> {
    if OfficialOrigin::parse(expected_origin).is_none() { return Err(WireError::WrongOrigin); }
    if target == Section::Profile { return Err(WireError::WrongAccount); }
    let wire = decode_wire(wire, 4096, 2048)?;
    let reply: ProvisionalLink = serde_json::from_str(&wire).map_err(|_| WireError::Malformed)?;
    if !reply.ok { return Err(WireError::Malformed); }
    let identity = provisional_identity(&reply.identity_status, reply.observed_uid)?;
    if reply.origin != expected_origin { return Err(WireError::WrongOrigin); }
    if reply.section != target.capture_key() { return Err(WireError::WrongSection); }
    if !readonly_route(target, &reply.route) { return Err(WireError::Unavailable); }
    Ok((identity, reply.route))
}

#[cfg(test)]
mod tests;

// A link candidate contains no query, fragment, external origin, script or form action.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct LinkWire {
    ok: bool,
    origin: String,
    student_uid: String,
    section: String,
    route: String,
}

/// Validate a visible academic anchor's proposed GET path for the current
/// committed account/section. This never loads a page. Native still binds it to
/// the current navigation epoch and must refuse unexpected redirects.
pub fn academic_get_path(
    context: Context,
    target: Section,
    expected_origin: &str,
    expected_student: &str,
    wire: &str,
) -> Result<String, WireError> {
    if wire.len() > 4096 {
        return Err(WireError::TooLarge);
    }
    if OfficialOrigin::parse(expected_origin).ok_or(WireError::WrongOrigin)? != context.origin {
        return Err(WireError::WrongOrigin);
    }
    let expected = expected_student.trim().to_ascii_uppercase();
    if !canonical_uid(&expected) {
        return Err(WireError::WrongAccount);
    }
    let (observed, route) = observed_link(target, expected_origin, wire)?;
    if observed != expected {
        return Err(WireError::WrongAccount);
    }
    Ok(route)
}

/// A native caller may inspect a positively observed account before deciding
/// whether it matches its in-memory authenticated session. No account is bound
/// and no route is followed by reading this wire.
pub(crate) fn observed_link(
    target: Section,
    expected_origin: &str,
    wire: &str,
) -> Result<(String, String), WireError> {
    if OfficialOrigin::parse(expected_origin).is_none() {
        return Err(WireError::WrongOrigin);
    }
    let wire = decode_wire(wire, 4096, 2048)?;
    let reply: LinkWire = match serde_json::from_str(&wire) {
        Ok(value) => value,
        Err(_) => {
            let failure: Failure = serde_json::from_str(&wire).map_err(|_| WireError::Malformed)?;
            if failure.ok {
                return Err(WireError::Malformed);
            }
            return Err(match failure.error.as_str() {
                "wrong_origin" | "not_main_frame" => WireError::WrongOrigin,
                "missing_student_uid" | "ambiguous_student_uid" => WireError::WrongAccount,
                "sign_in" => WireError::SignInRequired,
                "wrong_section" => WireError::WrongSection,
                "capture_limit" => WireError::TooLarge,
                "not_ready" | "section_unavailable" | "ambiguous_section" | "capture_failed" => {
                    WireError::Unavailable
                }
                _ => WireError::Malformed,
            });
        }
    };
    if !reply.ok {
        return Err(WireError::Malformed);
    }
    if reply.origin != expected_origin {
        return Err(WireError::WrongOrigin);
    }
    if reply.section != target.capture_key() {
        return Err(WireError::WrongSection);
    }
    if !canonical_uid(&reply.student_uid) {
        return Err(WireError::WrongAccount);
    }
    if !readonly_route(target, &reply.route) {
        return Err(WireError::Unavailable);
    }
    Ok((reply.student_uid, reply.route))
}

// Route discovery is deliberately a different wire from identity or section
// capture. It carries no UID, rows, credentials, session or storage capability.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileBootstrapWire {
    ok: bool,
    origin: String,
    section: String,
    path: String,
}

/// Approve one *observed* read-only Profile GET before identity is known.
/// The Android caller must independently hold its foreground document/lease,
/// confirm missing identity (not ambiguity or sign-in), and recheck the exact
/// document and epoch before navigation. A returned path is NOT authentication:
/// the arrived Profile still needs a fresh positive identity and normal guards.
/// No account, database, review or automatic-sync state is touched here.
pub(crate) fn profile_bootstrap_path(
    expected_origin: &str,
    current_path: &str,
    wire: &str,
) -> Result<String, WireError> {
    if OfficialOrigin::parse(expected_origin).is_none() {
        return Err(WireError::WrongOrigin);
    }
    // Use the native committed URL's raw path, never a path supplied by the
    // page. Reject encodings/normalization tricks instead of guessing equality.
    if !canonical_document_path(current_path) {
        return Err(WireError::Unavailable);
    }
    let wire = decode_wire(wire, 4096, 2048)?;
    let reply: ProfileBootstrapWire = match serde_json::from_str(&wire) {
        Ok(value) => value,
        Err(_) => {
            let failure: Failure = serde_json::from_str(&wire).map_err(|_| WireError::Malformed)?;
            if failure.ok {
                return Err(WireError::Malformed);
            }
            return Err(match failure.error.as_str() {
                "wrong_origin" | "not_main_frame" => WireError::WrongOrigin,
                "ambiguous_student_uid" => WireError::WrongAccount,
                "sign_in" => WireError::SignInRequired,
                "wrong_section" => WireError::WrongSection,
                "capture_limit" => WireError::TooLarge,
                "missing_student_uid" | "identity_already_visible" | "not_ready"
                | "section_unavailable" | "ambiguous_section" | "capture_failed" => {
                    WireError::Unavailable
                }
                _ => WireError::Malformed,
            });
        }
    };
    if !reply.ok {
        return Err(WireError::Malformed);
    }
    if reply.origin != expected_origin {
        return Err(WireError::WrongOrigin);
    }
    if reply.section != Section::Profile.capture_key() {
        return Err(WireError::WrongSection);
    }
    if !readonly_route(Section::Profile, &reply.path)
        || current_path.eq_ignore_ascii_case(&reply.path)
    {
        return Err(WireError::Unavailable);
    }
    Ok(reply.path)
}

pub(crate) fn canonical_document_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix('/') else { return false };
    if rest.is_empty() { return true; }
    path.len() <= 1024
        && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_.-".contains(&b))
        && rest.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct IdentityWire {
    ok: bool,
    origin: String,
    student_uid: String,
}

/// Validate the minimal, freshly observed main-frame identity reply. An
/// Activity must still check its scope, lease and live navigation epoch.
/// This helper emits no metadata, record, storage capability or path.
#[allow(dead_code)] // invoked by the separate native commit adapter
pub(crate) fn confirmed_visible_identity(
    expected_origin: &str,
    wire: &str,
) -> Result<String, WireError> {
    if OfficialOrigin::parse(expected_origin).is_none() {
        return Err(WireError::WrongOrigin);
    }
    let wire = decode_wire(wire, 1024, 512)?;
    let reply: IdentityWire = match serde_json::from_str(&wire) {
        Ok(value) => value,
        Err(_) => {
            let failure: Failure = serde_json::from_str(&wire).map_err(|_| WireError::Malformed)?;
            if failure.ok {
                return Err(WireError::Malformed);
            }
            return Err(match failure.error.as_str() {
                "wrong_origin" | "not_main_frame" => WireError::WrongOrigin,
                "missing_student_uid" | "ambiguous_student_uid" => WireError::WrongAccount,
                "sign_in" => WireError::SignInRequired,
                "not_ready" | "capture_failed" => WireError::Unavailable,
                "capture_limit" => WireError::TooLarge,
                _ => WireError::Malformed,
            });
        }
    };
    if !reply.ok {
        return Err(WireError::Malformed);
    }
    if reply.origin != expected_origin {
        return Err(WireError::WrongOrigin);
    }
    if !canonical_uid(&reply.student_uid) {
        return Err(WireError::WrongAccount);
    }
    Ok(reply.student_uid)
}

pub(crate) fn readonly_route(target: Section, raw: &str) -> bool {
    // One exact observed account-profile alias, not a wildcard UIMS directory.
    if target == Section::Profile && raw.eq_ignore_ascii_case("/UIMS/frmAccountStudentDetails.aspx") {
        return true;
    }
    let Some(path) = raw.strip_prefix('/') else {
        return false;
    };
    if path.is_empty()
        || path.len() > 150
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/_.-".contains(&b))
    {
        return false;
    }
    let normalized = path.to_ascii_lowercase();
    let parts: Vec<_> = normalized.split('/').collect();
    let Some((leaf, directories)) = parts.split_last() else {
        return false;
    };
    if directories.len() > 4
        || directories.iter().any(|directory| {
            !matches!(
                *directory,
                "student"
                    | "students"
                    | "basicstudent"
                    | "portal"
                    | "academics"
                    | "academic"
                    | "studentservices"
                    | "services"
                    | "examination"
            )
        })
    {
        return false;
    }
    // Narrow CUIMS filename aliases. They are accepted only when the page
    // visibly offered that exact GET for the target section; never guess these
    // URLs or allow a blanket "frm" prefix. Typed capture checks still apply.
    let exact_alias = match target {
        Section::Profile => "frmstudentprofile.aspx",
        Section::Attendance => "frmstudentcoursewiseattendancesummary.aspx",
        Section::Timetable => "frmmytimetable.aspx",
        Section::DateSheet => "frmstudentdatesheet.aspx",
        Section::Marks => "frmstudentmarksview.aspx",
        Section::Syllabus => "frmmycourse.aspx",
        _ => "",
    };
    if !exact_alias.is_empty() && *leaf == exact_alias {
        return true;
    }
    let leaf = leaf.strip_suffix(".aspx").unwrap_or(leaf);
    if !leaf
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return false;
    }
    let key: String = leaf.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let route_names = match target {
        Section::Profile => &[
            "profile",
            "myprofile",
            "studentprofile",
            "studentdetails",
            "personaldetails",
        ][..],
        Section::Attendance => &[
            "attendance",
            "myattendance",
            "attendanceoverview",
            "attendancesummary",
            "studentattendance",
            "subjectwiseattendance",
            "attendancesubjectwise",
            "attendancepercentage",
            "attendancerecord",
        ],
        Section::Timetable => &["timetable", "classtimetable", "weeklytimetable"],
        Section::Marks => &[
            "marks",
            "internalmarks",
            "assessmentmarks",
            "continuousassessment",
            "internalassessment",
            "sessionalmarks",
            "mstmarks",
            "subjectwisemarks",
        ],
        Section::Syllabus => &["syllabus", "coursecontent", "courseplan"],
        Section::Result => &[
            "result",
            "results",
            "semesterresult",
            "semesterwiseresult",
            "gradecard",
            "marksheet",
            "examinationresult",
            "academicresult",
            "semestergradecard",
        ],
        Section::DateSheet => &["datesheet", "examschedule"],
        Section::Notices => &["notices", "notice", "announcements"],
        Section::Messages => &["messages", "inbox"],
        Section::Fees => &["feedetails", "feestatus", "feereceipt", "paymenthistory"],
        Section::Leaves => &["leavestatus", "leavehistory"],
        Section::HostelMess => &[
            "hostel",
            "mess",
            "hostelandmess",
            "hosteldetails",
            "messdetails",
        ],
    };
    route_names.contains(&key.as_str())
}

impl super::Coordinator {
    /// Bridge explicit, epoch-bound WebView observations into the existing
    /// twelve-step coordinator. A stale request is still ignored by receive();
    /// a current wrong account terminates the whole staged transaction.
    pub fn receive_official_wire(
        &mut self,
        request: super::Request,
        page: Context,
        expected_origin: &str,
        expected_student: &str,
        wire: &str,
    ) -> Result<(super::Advance, Option<f64>), super::SyncError> {
        let (capture, cgpa) = match capture_from_wire(
            page,
            request.section(),
            expected_origin,
            expected_student,
            wire,
        ) {
            Ok(observed) => (observed.capture, observed.official_cgpa),
            Err(WireError::WrongAccount) => (Capture::DifferentAccount, None),
            Err(WireError::SignInRequired) => (Capture::SessionEnded, None),
            Err(WireError::Unavailable) => (Capture::NoResponse, None),
            Err(_) => (Capture::UncertainPage, None),
        };
        Ok((self.receive(request, page, capture)?, cgpa))
    }
}
