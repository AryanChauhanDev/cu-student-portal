//! One-use Android attendance review: no data is stored on a scan. Confirmation
//! must re-read the still-visible page for the same explicit student and match
//! exactly (including withheld rows, column order and section). The Android
//! host also binds the top-level URL/generation and the active official WebView.
use crate::account_alias::bind_confirmed;
use crate::attendance_review::{review_table, AttendanceEvidence};
use crate::sync::OfficialOrigin;
use cu_store::{AttendanceInput, ScopedStore};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

const MAX_OUTER: usize = 192 * 1024;
const MAX_JSON: usize = 96 * 1024;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewError {
    Unavailable,
    Stale,
    NotSaved,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Grid {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Snapshot {
    ok: bool,
    origin: String,
    student_uid: String,
    tables: Vec<Grid>,
    truncated: bool,
    rejected_rows: usize,
}
/// Rows contain subject, code (possibly empty), attended and held. No UID is
/// exposed to the rendered pane, status message, file name, or receipt.
pub struct ReviewSummary {
    pub rows: Vec<(String, String, u32, u32)>,
    pub withheld: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaveReceipt {
    pub saved: usize,
    pub offered: usize,
    pub withheld: usize,
}
struct Pending {
    generation: u64,
    snapshot: Snapshot,
    summary: ReviewSummary,
}
#[derive(Default)]
pub struct AttendanceReviewSession {
    pending: Option<Pending>,
}
fn normalize_payload(json: &str, origin: &str) -> Result<(Snapshot, ReviewSummary), ReviewError> {
    let bad = ReviewError::Unavailable;
    if json.len() > MAX_OUTER || OfficialOrigin::parse(origin).is_none() {
        return Err(bad);
    }
    let inner;
    let j = if json.trim_start().starts_with('"') {
        inner = serde_json::from_str::<String>(json).map_err(|_| ReviewError::Unavailable)?;
        inner.as_str()
    } else {
        json
    };
    if j.len() > MAX_JSON {
        return Err(bad);
    }
    let wire: Snapshot = serde_json::from_str(j).map_err(|_| ReviewError::Unavailable)?;
    if !wire.ok
        || wire.truncated
        || wire.origin != origin
        || wire.tables.len() != 1
        || wire.rejected_rows > 4096
    {
        return Err(bad);
    }
    let uid = &wire.student_uid;
    if !(5..=24).contains(&uid.len())
        || !uid.as_bytes()[0].is_ascii_alphanumeric()
        || !uid.bytes().any(|x| x.is_ascii_digit())
        || !uid
            .bytes()
            .all(|x| x.is_ascii_uppercase() || x.is_ascii_digit() || x == b'-')
    {
        return Err(bad);
    }
    let table = &wire.tables[0];
    let allowed = [
        "Subject",
        "Course Code",
        "Present",
        "Total",
        "Absent",
        "Attendance %",
    ];
    if !(2..=6).contains(&table.headers.len()) || table.rows.is_empty() || table.rows.len() > 200 {
        return Err(bad);
    }
    let mut seen = BTreeSet::new();
    for h in &table.headers {
        if !allowed.contains(&h.as_str()) || !seen.insert(h.as_str()) {
            return Err(bad);
        }
    }
    if !seen.contains("Subject")
        || !seen.contains("Total")
        || !(seen.contains("Present") || seen.contains("Absent"))
    {
        return Err(bad);
    }
    let mut grid = Vec::with_capacity(table.rows.len() + 1);
    grid.push(table.headers.clone());
    for row in &table.rows {
        if row.len() != table.headers.len()
            || row.iter().any(|s| {
                s.len() > 320
                    || s.chars().any(char::is_control)
                    || s.to_ascii_uppercase().contains(uid)
            })
        {
            return Err(bad);
        }
        grid.push(row.clone());
    }
    let report = review_table(&grid).map_err(|_| ReviewError::Unavailable)?;
    let mut withheld = wire.rejected_rows + report.rejected + report.duplicate_rows;
    let mut rows = Vec::with_capacity(report.rows.len());
    let mut keys = BTreeSet::new();
    for row in report.rows {
        let AttendanceEvidence::Counts {
            observed,
            percent_mismatch: false,
            ..
        } = row.evidence
        else {
            withheld += 1;
            continue;
        };
        let code = row.code.unwrap_or_default();
        let identity = if code.is_empty() {
            format!("title:{}", row.title.trim().to_lowercase())
        } else {
            format!("code:{}", code.trim().to_lowercase())
        };
        let valid_label = |s: &str, limit: usize| {
            let words: Vec<_> = s
                .split(|ch: char| !ch.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect();
            s.chars().count()<=limit && !s.chars().any(|c|c.is_control()||matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')) &&
            !words.iter().any(|w|w.eq_ignore_ascii_case("uid")) &&
            !words.windows(2).any(|w|w[1].eq_ignore_ascii_case("id")&&(w[0].eq_ignore_ascii_case("student")||w[0].eq_ignore_ascii_case("university")))
        };
        if !valid_label(&row.title, 160) || !valid_label(&code, 64) {
            return Err(bad);
        }
        if !keys.insert(identity) {
            return Err(bad);
        }
        rows.push((row.title, code, observed.attended(), observed.total()));
    }
    if rows.is_empty() || withheld + rows.len() > 4096 {
        return Err(bad);
    }
    Ok((wire, ReviewSummary { rows, withheld }))
}
impl AttendanceReviewSession {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn invalidate(&mut self) {
        self.pending = None
    }
    pub fn begin(
        &mut self,
        json: &str,
        authoritative_origin: &str,
        generation: u64,
    ) -> Result<ReviewSummary, ReviewError> {
        self.invalidate();
        if generation == 0 {
            return Err(ReviewError::Stale);
        }
        let (snapshot, summary) = normalize_payload(json, authoritative_origin)?;
        let visible = ReviewSummary {
            rows: summary.rows.clone(),
            withheld: summary.withheld,
        };
        self.pending = Some(Pending {
            snapshot,
            summary,
            generation,
        });
        Ok(visible)
    }
    pub fn confirm(
        &mut self,
        fresh_json: &str,
        authoritative_origin: &str,
        generation: u64,
        no_backup_root: &Path,
        at: i64,
    ) -> Result<SaveReceipt, ReviewError> {
        let old = self.pending.take().ok_or(ReviewError::Stale)?;
        if old.generation != generation || old.snapshot.origin != authoritative_origin {
            return Err(ReviewError::Stale);
        }
        let (fresh, _) =
            normalize_payload(fresh_json, authoritative_origin).map_err(|_| ReviewError::Stale)?;
        if fresh != old.snapshot {
            return Err(ReviewError::Stale);
        }
        if at <= 0 || !no_backup_root.is_absolute() || !no_backup_root.is_dir() {
            return Err(ReviewError::NotSaved);
        }
        let alias = bind_confirmed(no_backup_root, &fresh.student_uid)
            .map_err(|_| ReviewError::NotSaved)?;
        let mut store = ScopedStore::open_cuims_private(no_backup_root, alias)
            .map_err(|_| ReviewError::NotSaved)?;
        let keys: Vec<String> = old
            .summary
            .rows
            .iter()
            .map(|(n, c, _, _)| {
                if c.is_empty() {
                    format!("title:{}", n.trim().to_lowercase())
                } else {
                    format!("code:{}", c.trim().to_lowercase())
                }
            })
            .collect();
        let inputs: Vec<_> = old
            .summary
            .rows
            .iter()
            .zip(&keys)
            .map(|((n, c, a, t), k)| {
                (
                    k.as_str(),
                    AttendanceInput {
                        name: n,
                        code: c,
                        attended: i64::from(*a),
                        total: i64::from(*t),
                    },
                )
            })
            .collect();
        let actual = store
            .commit_attendance(alias, &inputs, at)
            .map_err(|_| ReviewError::NotSaved)?;
        if actual.len() != keys.len() || !keys.iter().all(|k| actual.contains(k)) {
            return Err(ReviewError::NotSaved);
        }
        Ok(SaveReceipt {
            saved: actual.len(),
            offered: inputs.len(),
            withheld: old.summary.withheld,
        })
    }
}

#[cfg(test)]
mod boundary_tests {
    use super::*;
    use serde_json::{json, Value};
    const ORIGIN: &str = "https://students.cuchd.in";
    fn good() -> Value {
        json!({"ok":true,"origin":ORIGIN,"studentUid":"AB123",
    "tables":[{"headers":["Subject","Present","Total"],"rows":[["Course One","0","7"]]}],
    "truncated":false,"rejectedRows":0})
    }
    #[test]
    fn narrow_success_and_no_uid_returned_to_review() {
        let (_, v) = normalize_payload(&good().to_string(), ORIGIN).unwrap();
        assert_eq!(v.rows, vec![("Course One".to_owned(), "".to_owned(), 0, 7)]);
        assert_eq!(v.withheld, 0);
    }
    #[test]
    fn malformed_or_extra_capture_fields_are_not_accepted() {
        let mut g = good();
        g["unexpected"] = json!("ignored?");
        assert!(normalize_payload(&g.to_string(), ORIGIN).is_err());
        let mut g = good();
        g["tables"][0]["headers"][1] = json!("Student UID");
        assert!(normalize_payload(&g.to_string(), ORIGIN).is_err());
        let mut g = good();
        g["tables"][0]["rows"][0][0] = json!("Registration AB123");
        assert!(normalize_payload(&g.to_string(), ORIGIN).is_err());
        let mut g = good();
        g["tables"][0]["rows"][0][0] = json!("Student ID: other");
        assert!(normalize_payload(&g.to_string(), ORIGIN).is_err());
        let mut g = good();
        g["tables"][0]["rows"][0][0] = json!("Course\u{202e}hidden");
        assert!(normalize_payload(&g.to_string(), ORIGIN).is_err());
    }
    #[test]
    fn too_large_truncated_or_ambiguous_capture_never_qualifies() {
        assert!(normalize_payload(&" ".repeat(MAX_OUTER + 1), ORIGIN).is_err());
        let mut g = good();
        g["truncated"] = json!(true);
        assert!(normalize_payload(&g.to_string(), ORIGIN).is_err());
        let mut g = good();
        g["tables"][0]["headers"] = json!(["Subject", "Present", "Total", "Total"]);
        assert!(normalize_payload(&g.to_string(), ORIGIN).is_err());
        let mut g = good();
        g["studentUid"] = json!("MENTOR");
        assert!(normalize_payload(&g.to_string(), ORIGIN).is_err());
        assert!(normalize_payload(&good().to_string(), "https://uims.cuchd.in").is_err());
    }
}
