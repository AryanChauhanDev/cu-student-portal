//! Explicit, typed local paste review behind the same active offline device
//! lease. No clipboard, WebView, cookies, account binding or CUIMS receipts.
use crate::attendance_review::{review_table, AttendanceEvidence};
use crate::offline_session::{OfflineError, OfflineSession};
use crate::sync::{parse_section_table, Capture, Module, Record, Section, Subject};
use cu_store::{PasteReceipt, PasteRow, PasteSubject, ScopedStore};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

pub const MAX_PASTE_BYTES: usize = 64 * 1024;
const MAX_CELL_BYTES: usize = 512;
const MAX_COLUMNS: usize = 32;
const MAX_ROWS: usize = 201;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalPasteAction {
    Open,
    Review,
    Confirm,
    Cancel,
}

/// Exact synthetic in-app links only. Never append text, IDs, routes or
/// credentials to these URLs. Native input supplies text out of band.
pub fn local_paste_action(url: &str) -> Option<LocalPasteAction> {
    match url {
        "https://cu-preview.invalid/action/manual-import" => Some(LocalPasteAction::Open),
        "https://cu-preview.invalid/action/manual-import-review" => Some(LocalPasteAction::Review),
        "https://cu-preview.invalid/action/manual-import-confirm" => {
            Some(LocalPasteAction::Confirm)
        }
        "https://cu-preview.invalid/action/manual-import-cancel" => Some(LocalPasteAction::Cancel),
        _ => None,
    }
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
}
impl From<OfflineError> for LocalPasteError {
    fn from(error: OfflineError) -> Self {
        match error {
            OfflineError::StorageUnavailable => Self::StorageUnavailable,
            _ => Self::Locked,
        }
    }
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
fn next_token() -> Option<PasteReviewToken> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut at = NEXT.load(Ordering::Relaxed);
    loop {
        let old = PasteReviewToken::from_native(at)?;
        match NEXT.compare_exchange_weak(
            at,
            at.checked_add(1)?,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => return Some(old),
            Err(received) => at = received,
        }
    }
}
/// Private pane only. Plain validated display fields, never escaped HTML,
/// raw pasted text, UID, subject-storage identifier or a live-sync stamp.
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
struct Pending {
    token: PasteReviewToken,
    lease: ([u8; 16], u64),
    rows: Vec<PasteRow>,
    rejected: usize,
}

#[derive(Default)]
pub struct LocalPasteSession {
    pending: Option<Pending>,
}
impl LocalPasteSession {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn invalidate(&mut self) {
        self.pending = None;
    }

    /// Explicit review following user paste. The active device lease is
    /// verified before parsing or showing any content. No DB is opened here.
    pub fn review(
        &mut self,
        offline: &mut OfflineSession,
        root: &Path,
        now: Instant,
        section: Section,
        explicit_text: &str,
    ) -> Result<LocalPastePreview, LocalPasteError> {
        self.invalidate();
        let lease = offline.authorized_action(root, now)?;
        if section == Section::Profile {
            return Err(LocalPasteError::UnknownSection);
        }
        let (rows, rejected, duplicates) = parse_paste(section, explicit_text)?;
        if rows.is_empty() {
            return Err(LocalPasteError::Unrecognized);
        }
        let token = next_token().ok_or(LocalPasteError::StaleReview)?;
        let preview = LocalPastePreview {
            token,
            section,
            rows: rows.iter().map(display).collect(),
            rejected,
            duplicate_rows: duplicates,
        };
        self.pending = Some(Pending {
            token,
            lease,
            rows,
            rejected,
        });
        Ok(preview)
    }

    /// Independent explicit user action. The held typed batch and exact lease
    /// generation are checked again; Java cannot replace rows on confirmation.
    /// A confirm attempt consumes staging even if stale, failed or cancelled.
    pub fn confirm(
        &mut self,
        offline: &mut OfflineSession,
        root: &Path,
        now: Instant,
        token: PasteReviewToken,
        timestamp_ms: i64,
    ) -> Result<LocalPasteResult, LocalPasteError> {
        let held = self.pending.take().ok_or(LocalPasteError::StaleReview)?;
        let lease = offline.authorized_action(root, now)?;
        if held.lease != lease || held.token != token {
            return Err(LocalPasteError::StaleReview);
        }
        let alias = lease.0;
        let mut store = ScopedStore::open_existing_for_paste(root, alias)
            .map_err(|_| LocalPasteError::StorageUnavailable)?;
        let PasteReceipt {
            added,
            preserved,
            missing_subject,
        } = store
            .merge_reviewed_paste(alias, &held.rows, timestamp_ms)
            .map_err(|_| LocalPasteError::StorageUnavailable)?;
        Ok(LocalPasteResult {
            offered: held.rows.len(),
            added,
            preserved,
            missing_subject,
            rejected: held.rejected,
        })
    }
}

fn grid(raw: &str) -> Result<Vec<Vec<String>>, LocalPasteError> {
    if raw.len() > MAX_PASTE_BYTES {
        return Err(LocalPasteError::TooLarge);
    }
    if raw
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(LocalPasteError::Unrecognized);
    }
    let mut lines = raw
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|line| !line.trim().is_empty());
    let first = lines.next().ok_or(LocalPasteError::Unrecognized)?;
    let delimiter = if first.contains('\t') {
        '\t'
    } else if first.contains('|') {
        '|'
    } else {
        ','
    };
    let heads = parse_cells(first, delimiter)?;
    if !(2..=MAX_COLUMNS).contains(&heads.len()) {
        return Err(LocalPasteError::Unrecognized);
    }
    for head in &heads {
        let key: String = head
            .to_ascii_lowercase()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        if key.contains("password")
            || key.contains("captcha")
            || key.contains("passcode")
            || key.contains("verificationcode")
            || key.contains("cookie")
            || key.contains("sessiontoken")
            || matches!(
                key.as_str(),
                "otp"
                    | "studentuid"
                    | "uid"
                    | "userid"
                    | "username"
                    | "authenticationtoken"
                    | "apiaccesskey"
            )
        {
            return Err(LocalPasteError::CredentialsNotAccepted);
        }
    }
    let mut rows = vec![heads];
    for line in lines {
        if rows.len() >= MAX_ROWS {
            return Err(LocalPasteError::TooLarge);
        }
        let fields = parse_cells(line, delimiter)?;
        if fields.len() != rows[0].len() {
            return Err(LocalPasteError::Unrecognized);
        }
        rows.push(fields);
    }
    if rows.len() < 2 {
        return Err(LocalPasteError::Unrecognized);
    }
    Ok(rows)
}
fn parse_cells(line: &str, separator: char) -> Result<Vec<String>, LocalPasteError> {
    let mut values = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut ended_quote = false;
    let mut characters = line.trim_end_matches('\r').chars().peekable();
    while let Some(ch) = characters.next() {
        if in_quotes {
            if ch == '"' {
                if characters.peek() == Some(&'"') {
                    characters.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                    ended_quote = true;
                }
            } else {
                field.push(ch);
            }
        } else if ch == separator {
            values.push(field.trim().to_owned());
            field.clear();
            ended_quote = false;
            if values.len() >= MAX_COLUMNS {
                return Err(LocalPasteError::TooLarge);
            }
        } else if ended_quote {
            if !ch.is_ascii_whitespace() {
                return Err(LocalPasteError::Unrecognized);
            }
        } else if ch == '"' && field.trim().is_empty() && separator == ',' {
            field.clear();
            in_quotes = true;
        } else {
            field.push(ch);
        }
        if field.len() > MAX_CELL_BYTES {
            return Err(LocalPasteError::TooLarge);
        }
    }
    if in_quotes {
        return Err(LocalPasteError::Unrecognized);
    }
    values.push(field.trim().to_owned());
    Ok(values)
}
fn split_combined_attendance(input: &mut [Vec<String>]) -> Result<(), LocalPasteError> {
    fn head(value: &str) -> String {
        value
            .to_ascii_lowercase()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect()
    }
    let found: Vec<_> = input[0]
        .iter()
        .enumerate()
        .filter_map(|(index, label)| {
            matches!(
                head(label).as_str(),
                "subjectcodeandname" | "coursecodeandname" | "subjectcodename" | "coursecodename"
            )
            .then_some(index)
        })
        .collect();
    let column = match found.as_slice() {
        [] => return Ok(()),
        [one] => *one,
        _ => return Err(LocalPasteError::Unrecognized),
    };
    let existing = input[0].iter().position(|label| {
        matches!(
            head(label).as_str(),
            "subjectcode" | "coursecode" | "code" | "papercode" | "subjectid" | "courseid"
        )
    });
    input[0][column] = "Course Name".to_owned();
    if existing.is_none() {
        if input[0].len() >= MAX_COLUMNS {
            return Err(LocalPasteError::TooLarge);
        }
        input[0].push("Course Code".to_owned());
    }
    for row in &mut input[1..] {
        let value = row[column].as_str();
        let parts = [":", " | ", " – ", " - "].iter().find_map(|sep| {
            let (code, title) = value.split_once(sep)?;
            let code = code.trim();
            let title = title.trim();
            (!title.is_empty()
                && !code.is_empty()
                && code.len() <= 32
                && code.chars().any(|ch| ch.is_ascii_digit())
                && code
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '–'))
            .then_some((code.to_owned(), title.to_owned()))
        });
        match parts {
            Some((code, title)) => {
                row[column] = title;
                if let Some(index) = existing {
                    if !row[index].is_empty() && !row[index].eq_ignore_ascii_case(&code) {
                        return Err(LocalPasteError::Unrecognized);
                    }
                    row[index] = code;
                } else {
                    row.push(code);
                }
            }
            None if existing.is_none() => row.push(String::new()),
            None => (),
        }
    }
    Ok(())
}

fn pasted_subject(source: Subject) -> PasteSubject {
    PasteSubject {
        title: source.title,
        code: source.code.unwrap_or_default(),
    }
}
fn convert(record: Record) -> Option<PasteRow> {
    match record {
        Record::Profile(_) | Record::Attendance { .. } => None,
        Record::Timetable {
            subject,
            day,
            starts_at,
            ends_at,
            teacher,
            teacher_code,
            group,
            class_type,
            room,
        } => Some(PasteRow::Slot {
            subject: pasted_subject(subject),
            day,
            start: starts_at,
            end: ends_at,
            teacher: teacher.unwrap_or_default(),
            teacher_code: teacher_code.unwrap_or_default(),
            group: group.unwrap_or_default(),
            room: room.unwrap_or_default(),
            class_type: class_type.unwrap_or_default(),
        }),
        Record::Mark {
            subject,
            exam,
            earned,
            maximum,
            ..
        } => Some(PasteRow::Assessment {
            subject: pasted_subject(subject),
            title: exam,
            earned,
            maximum,
        }),
        Record::Result {
            subject,
            semester,
            grade,
            points,
            credits,
        } => Some(PasteRow::Result {
            subject: pasted_subject(subject),
            semester: semester.parse().ok()?,
            grade: grade?,
            points,
            credits: match credits {
                Some(value) if (0.0..=100.0).contains(&value) && value.fract() == 0.0 => {
                    Some(value as u16)
                }
                Some(_) => return None,
                None => None,
            },
        }),
        Record::Module {
            module,
            title,
            date,
            details,
            amount,
            paid,
            due_amount,
            status,
        } => Some(PasteRow::Module {
            kind: match module {
                Module::Syllabus => "syllabus",
                Module::DateSheet => "datesheet",
                Module::Notices => "notices",
                Module::Messages => "messages",
                Module::Fees => "fees",
                Module::Leaves => "leaves",
                Module::HostelMess => "hostel",
            }
            .to_owned(),
            title,
            date: date.unwrap_or_default(),
            details: details.unwrap_or_default(),
            amount,
            paid,
            due: due_amount,
            status: status.unwrap_or_default(),
        }),
    }
}
fn normalize(value: &str) -> String {
    value.trim().to_lowercase()
}
fn key(row: &PasteRow) -> Vec<String> {
    fn subject(s: &PasteSubject) -> String {
        if s.code.trim().is_empty() {
            format!("name:{}", normalize(&s.title))
        } else {
            format!("code:{}", normalize(&s.code))
        }
    }
    match row {
        PasteRow::Attendance { subject: s, .. } => vec![subject(s)],
        PasteRow::Slot {
            subject: s,
            day,
            start,
            ..
        } => vec![subject(s), day.to_string(), start.to_string()],
        PasteRow::Assessment {
            subject: s, title, ..
        } => vec![subject(s), normalize(title)],
        PasteRow::Result {
            subject: s,
            semester,
            ..
        } => vec![subject(s), semester.to_string()],
        PasteRow::Module {
            kind, title, date, ..
        } => vec![kind.clone(), normalize(title), date.clone()],
    }
}
fn parse_paste(
    section: Section,
    text: &str,
) -> Result<(Vec<PasteRow>, usize, usize), LocalPasteError> {
    let mut input = grid(text)?;
    if section == Section::Attendance {
        split_combined_attendance(&mut input)?;
        let reviewed = review_table(&input).map_err(|_| LocalPasteError::Unrecognized)?;
        let mut rejected = reviewed.rejected;
        let rows = reviewed
            .rows
            .into_iter()
            .filter_map(|draft| {
                let AttendanceEvidence::Counts {
                    observed,
                    percent_mismatch: false,
                    ..
                } = draft.evidence
                else {
                    rejected += 1;
                    return None;
                };
                Some(PasteRow::Attendance {
                    subject: PasteSubject {
                        title: draft.title,
                        code: draft.code.unwrap_or_default(),
                    },
                    attended: observed.attended(),
                    total: observed.total(),
                })
            })
            .collect();
        return Ok((rows, rejected, reviewed.duplicate_rows));
    }
    let headers: Vec<_> = input[0].iter().map(String::as_str).collect();
    let data: Vec<Vec<_>> = input[1..]
        .iter()
        .map(|row| row.iter().map(String::as_str).collect())
        .collect();
    let refs: Vec<_> = data.iter().map(Vec::as_slice).collect();
    // Shape classification without a portal context or account attestation.
    let Capture::Rows {
        rows,
        rejected_rows,
        limited: false,
    } = parse_section_table(section, None, &headers, &refs)
    else {
        return Err(LocalPasteError::Unrecognized);
    };
    let mut retained = BTreeMap::new();
    let mut conflicted = BTreeSet::new();
    let mut rejected = rejected_rows;
    let mut duplicates = 0;
    for draft in rows {
        let Some(row) = convert(draft.record) else {
            rejected += 1;
            continue;
        };
        let key = key(&row);
        if conflicted.contains(&key) {
            rejected += 1;
            continue;
        }
        if let Some(prior) = retained.get(&key) {
            if prior == &row {
                duplicates += 1;
            } else {
                retained.remove(&key);
                conflicted.insert(key);
                rejected += 2;
            }
        } else {
            retained.insert(key, row);
        }
    }
    Ok((retained.into_values().collect(), rejected, duplicates))
}
fn display(row: &PasteRow) -> (String, String) {
    match row {
        PasteRow::Attendance {
            subject,
            attended,
            total,
        } => (
            subject.title.clone(),
            format!("{attended}/{total} local counts"),
        ),
        PasteRow::Slot {
            subject,
            day,
            start,
            end,
            room,
            ..
        } => (
            subject.title.clone(),
            format!(
                "Day {day}, {:02}:{:02}–{:02}:{:02} · {room}",
                start / 60,
                start % 60,
                end / 60,
                end % 60
            ),
        ),
        PasteRow::Assessment {
            subject,
            title,
            earned,
            maximum,
        } => (
            subject.title.clone(),
            format!("{title} · {earned}/{maximum}"),
        ),
        PasteRow::Result {
            subject,
            semester,
            grade,
            ..
        } => (
            subject.title.clone(),
            format!("Semester {semester} · {grade}"),
        ),
        PasteRow::Module { title, date, .. } => (title.clone(), date.clone()),
    }
}
#[cfg(test)]
mod tests;
