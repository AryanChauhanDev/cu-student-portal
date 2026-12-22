//! Attendance review, before persistence. Never treats pasted text as CUIMS
//! origin evidence. Percent-only rows may be displayed, never turned into counts.
use crate::academics::Attendance;

#[derive(Debug, Clone, PartialEq)]
pub enum AttendanceEvidence {
    Counts {
        observed: Attendance,
        portal_percent: Option<f64>,
        percent_mismatch: bool,
    },
    PercentOnly(f64),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub title: String,
    pub code: Option<String>,
    pub evidence: AttendanceEvidence,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub rows: Vec<Draft>,
    pub rejected: usize,
    pub duplicate_rows: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    TooLarge,
    NoRecognizedHeader,
    AmbiguousHeader,
}

fn key(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn header(s: &str) -> String {
    s.to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '%')
        .collect()
}
fn index(head: &[String], names: &[&str]) -> Result<Option<usize>, ImportError> {
    let mut found = head
        .iter()
        .enumerate()
        .filter(|(_, s)| names.iter().any(|name| header(name) == **s))
        .map(|(i, _)| i);
    let first = found.next();
    if found.next().is_some() {
        return Err(ImportError::AmbiguousHeader);
    }
    Ok(first)
}
fn count(s: &str) -> Option<u32> {
    let s = s.trim();
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
        None
    } else {
        s.parse().ok()
    }
}
fn percent(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches('%').trim();
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    let n = s.parse::<f64>().ok()?;
    (n.is_finite() && (0.0..=100.).contains(&n)).then_some(n)
}
fn printable(value: &str, limit: usize) -> bool {
    !value.is_empty() && value.chars().count() <= limit && !value.chars().any(char::is_control)
}

/// Input is a disclosed, visible grid with explicit headers; no hidden fields,
/// navigation dump, private credentials or arbitrary HTML enter this function.
pub fn review_table(rows: &[Vec<String>]) -> Result<Review, ImportError> {
    review_table_inner(rows, false)
}

/// Official persistence must use explicitly shown present and total counts.
/// An absent count alone does not establish whether all other classes were
/// present (for example, an excused class may use a different column).
pub(crate) fn review_official_table(rows: &[Vec<String>]) -> Result<Review, ImportError> {
    review_table_inner(rows, true)
}

fn displayed_percent_tolerance(raw: &str) -> Option<f64> {
    let token = raw.trim().trim_end_matches('%').trim();
    let digits = match token.split_once('.') {
        Some((_, fraction)) if (1..=4).contains(&fraction.len()) => fraction.len(),
        Some(_) => return None,
        None => 0,
    };
    Some(0.5 * 10.0f64.powi(-(digits as i32)) + 1.0e-9)
}

fn review_table_inner(rows: &[Vec<String>], official: bool) -> Result<Review, ImportError> {
    const MAX_ROWS: usize = 4_096;
    if rows.len() > MAX_ROWS + 1
        || rows
            .iter()
            .any(|r| r.len() > 64 || r.iter().any(|c| c.len() > 4096))
        || rows
            .iter()
            .flat_map(|r| r.iter())
            .map(String::len)
            .sum::<usize>()
            > 1_048_576
    {
        return Err(ImportError::TooLarge);
    }
    let headers: Vec<_> = rows
        .first()
        .ok_or(ImportError::NoRecognizedHeader)?
        .iter()
        .map(|s| header(s))
        .collect();
    let title = index(
        &headers,
        &[
            "course name",
            "subject name",
            "course title",
            "subject title",
            "paper name",
            "subject description",
            "course description",
            "name of subject",
            "name of course",
            "subject",
            "course",
        ],
    )?
    .ok_or(ImportError::NoRecognizedHeader)?;
    let code = index(
        &headers,
        &[
            "course code",
            "subject code",
            "code",
            "paper code",
            "subject id",
            "course id",
        ],
    )?;
    let attended = index(
        &headers,
        &[
            "present",
            "classes present",
            "attended",
            "classes attended",
            "attended classes",
            "lectures attended",
            "total lectures attended",
            "total classes attended",
            "total present",
            "total attended",
            "attended lectures",
            "lectures present",
            "no of lectures attended",
            "no of classes attended",
            "present lectures",
        ],
    )?;
    let held = index(
        &headers,
        &[
            "total",
            "classes held",
            "total classes",
            "held",
            "total lectures",
            "lectures delivered",
            "delivered",
            "total delivered",
            "classes delivered",
            "total classes held",
            "total lectures delivered",
            "lectures held",
            "conducted",
            "lectures conducted",
            "classes conducted",
            "total classes conducted",
            "total lectures conducted",
            "no of lectures",
            "no of classes",
            "no of lectures delivered",
        ],
    )?;
    let absent = index(
        &headers,
        &[
            "absent",
            "total absent",
            "lectures absent",
            "classes absent",
            "absent lectures",
            "absent classes",
        ],
    )?;
    let reported = index(
        &headers,
        &[
            "%",
            "attendance %",
            "attendance (%)",
            "percentage",
            "attendance percentage",
            "attendance percent",
            "attendance",
            "att percentage",
            "percentage attendance",
            "att",
        ],
    )?;
    if (attended.is_some() || absent.is_some()) != held.is_some()
        || (held.is_none() && reported.is_none())
        || (official && (attended.is_none() || held.is_none()))
    {
        return Err(ImportError::NoRecognizedHeader);
    }
    let mut out = Review {
        rows: Vec::new(),
        rejected: 0,
        duplicate_rows: 0,
    };
    let mut seen = std::collections::BTreeMap::<(String, String), usize>::new();
    let mut conflicts = std::collections::BTreeSet::<(String, String)>::new();
    for r in &rows[1..] {
        let cell = |i: usize| r.get(i).map(|s| s.trim()).unwrap_or("");
        let label = cell(title);
        let course_code = code.map(cell).filter(|v| !v.is_empty());
        if !printable(label, 160)
            || !label.chars().any(char::is_alphabetic)
            || course_code.is_some_and(|c| !printable(c, 64))
        {
            out.rejected += 1;
            continue;
        }
        let pct = reported.map(cell).filter(|s| !s.is_empty());
        let pv = pct.and_then(percent);
        if pct.is_some_and(|value| {
            pv.is_none() || (official && displayed_percent_tolerance(value).is_none())
        }) {
            out.rejected += 1;
            continue;
        }
        if matches!(key(label).as_str(), "total" | "overall" | "grand total")
            || header(label) == headers[title]
        {
            continue;
        }
        let evidence = match held {
            Some(n)
                if !cell(n).is_empty()
                    || attended.is_some_and(|i| !cell(i).is_empty())
                    || absent.is_some_and(|i| !cell(i).is_empty()) =>
            {
                let Some(total) = count(cell(n)) else {
                    out.rejected += 1;
                    continue;
                };
                let missing = absent.and_then(|i| count(cell(i)));
                if absent.is_some_and(|i| !cell(i).is_empty()) && missing.is_none() {
                    out.rejected += 1;
                    continue;
                }
                let present = match attended {
                    Some(i) => count(cell(i)),
                    None => missing.and_then(|m| total.checked_sub(m)),
                };
                let Some(obs) = present.and_then(|a| Attendance::new(a, total).ok()) else {
                    out.rejected += 1;
                    continue;
                };
                if missing.is_some_and(|m| m != total - obs.attended()) {
                    out.rejected += 1;
                    continue;
                }
                let tolerance = if official {
                    pct.and_then(displayed_percent_tolerance).unwrap_or(0.0)
                } else {
                    1.0
                };
                let mismatch = obs
                    .percentage()
                    .zip(pv)
                    .is_some_and(|(a, b)| (a - b).abs() > tolerance);
                AttendanceEvidence::Counts {
                    observed: obs,
                    portal_percent: pv,
                    percent_mismatch: mismatch,
                }
            }
            _ => match pv {
                Some(p) if !official => AttendanceEvidence::PercentOnly(p),
                Some(_) => {
                    out.rejected += 1;
                    continue;
                }
                None => {
                    out.rejected += 1;
                    continue;
                }
            },
        };
        // Do not merge code-less rows with coded rows by guessed identity.
        let id = if let Some(c) = course_code {
            ("code".into(), key(c))
        } else {
            ("name".into(), key(label))
        };
        if conflicts.contains(&id) {
            out.rejected += 1;
            continue;
        }
        let row = Draft {
            title: label.into(),
            code: course_code.map(str::to_owned),
            evidence,
        };
        if let Some(&ix) = seen.get(&id) {
            if out.rows[ix] == row {
                out.duplicate_rows += 1;
                continue;
            }
            // Contradictory repeated visible subject: never silently choose a winner.
            conflicts.insert(id.clone());
            out.rejected += 2;
        } else {
            seen.insert(id, out.rows.len());
            out.rows.push(row);
        }
    }
    let bad_idxs = conflicts
        .iter()
        .filter_map(|id| seen.get(id))
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let mut i = 0;
    out.rows.retain(|_| {
        let keep = !bad_idxs.contains(&i);
        i += 1;
        keep
    });
    Ok(out)
}

/// Review manually pasted tab-separated rows. This entry point only returns
/// drafts: a caller cannot label a paste as a verified CUIMS WebView import.
pub fn review_pasted_tsv(text: &str) -> Result<Review, ImportError> {
    if text.len() > 1_048_576 {
        return Err(ImportError::TooLarge);
    }
    let mut rows = Vec::new();
    for line in text.lines().filter(|s| !s.trim().is_empty()) {
        if rows.len() >= 4097 || line.as_bytes().iter().filter(|&&b| b == b'\t').count() >= 64 {
            return Err(ImportError::TooLarge);
        }
        rows.push(line.split('\t').map(str::to_owned).collect());
    }
    review_table(&rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_grid_without_course_code_keeps_name_and_zero() {
        for code in ["CS101", ""] {
            let txt =
                format!("Course Name\tCourse Code\tPresent\tTotal\nAlgorithms\t{code}\t0\t10");
            let r = review_pasted_tsv(&txt).unwrap();
            assert_eq!(r.rows.len(), 1);
            assert_eq!(
                r.rows[0].code.as_deref(),
                (!code.is_empty()).then_some(code)
            );
            assert_eq!(
                r.rows[0].evidence,
                AttendanceEvidence::Counts {
                    observed: Attendance::new(0, 10).unwrap(),
                    portal_percent: None,
                    percent_mismatch: false
                }
            );
        }
    }
    #[test]
    fn reported_percentage_is_evidence_not_invented_counts() {
        let d = review_pasted_tsv("Subject\t%\nAlgorithms\t79.5%").unwrap();
        assert_eq!(d.rows[0].evidence, AttendanceEvidence::PercentOnly(79.5));
        let e = review_pasted_tsv("Subject\tPresent\tTotal\t%\nAlgorithms\t8\t10\t50%").unwrap();
        assert!(matches!(
            e.rows[0].evidence,
            AttendanceEvidence::Counts {
                percent_mismatch: true,
                ..
            }
        ));
    }
    #[test]
    fn conflicting_or_ambiguous_rows_are_not_automatically_resolved() {
        let d=review_pasted_tsv("Subject\tPresent\tTotal\nAlgorithms\t8\t10\nAlgorithms\t8\t10\nAlgorithms\t7\t10\nMaths\t0\t5").unwrap();
        assert_eq!((d.rows.len(), d.rejected, d.duplicate_rows), (1, 2, 1));
        assert_eq!(d.rows[0].title, "Maths");
        assert_eq!(
            review_pasted_tsv("Subject\tPresent\tTotal\tHeld"),
            Err(ImportError::AmbiguousHeader)
        );
        assert_eq!(
            review_pasted_tsv("Q. How often do you work out? 1/3"),
            Err(ImportError::NoRecognizedHeader)
        );
    }
    #[test]
    fn delivered_and_absent_columns_are_not_sensor_guesses() {
        let x=review_pasted_tsv("Name of Course\tNo. Of Lectures Delivered\tAbsent Classes\nNetworks\t25\t6\nOverall\t25\t6").unwrap();
        let AttendanceEvidence::Counts { observed, .. } = x.rows[0].evidence else {
            panic!()
        };
        assert_eq!(x.rows.len(), 1);
        assert_eq!(observed, Attendance::new(19, 25).unwrap());
        let y = review_pasted_tsv("Subject\tTotal\tPresent\tAbsent\nNetworks\t25\t19\t8").unwrap();
        assert!(y.rows.is_empty());
        assert_eq!(y.rejected, 1);
    }
    #[test]
    fn official_counts_use_visible_present_and_precision_matched_percentages() {
        let grid = |rows: &[&[&str]]| {
            rows.iter()
                .map(|row| row.iter().map(|v| (*v).to_owned()).collect())
                .collect::<Vec<Vec<String>>>()
        };
        assert_eq!(
            review_official_table(&grid(&[
                &["Subject", "Total", "Absent"],
                &["Synthetic subject", "20", "4"],
            ])),
            Err(ImportError::NoRecognizedHeader)
        );
        assert_eq!(
            review_official_table(&grid(&[
                &["Subject", "Attendance %"],
                &["Synthetic subject", "80%"],
            ])),
            Err(ImportError::NoRecognizedHeader)
        );
        let report = review_official_table(&grid(&[
            &["Subject", "Present", "Total", "Attendance %"],
            &["Synthetic incorrect precision", "8", "10", "79.9%"],
            &["Synthetic correctly rounded", "9", "13", "69.23%"],
            &["Synthetic observed zero", "0", "7", "0%"],
            &["Synthetic missing counts", "", "", "25%"],
        ]))
        .unwrap();
        assert_eq!((report.rows.len(), report.rejected), (3, 1));
        let mismatch = |x: &Draft| {
            matches!(x.evidence, AttendanceEvidence::Counts { percent_mismatch: true, .. })
        };
        assert!(mismatch(&report.rows[0]));
        assert!(!mismatch(&report.rows[1]));
        assert!(!mismatch(&report.rows[2]));
    }
    #[test]
    fn no_best_effort_numbers_from_invalid_table_cells() {
        let review=review_pasted_tsv("Subject\tPresent\tTotal\t%\nAaa\t12\t10\t\nBbb\t\t10\t80%\nCcc\t-1\t1\t0%\nDdd\t1\t1\tNaN").unwrap();
        assert_eq!(review.rejected, 4);
        assert!(review.rows.is_empty());
        assert_eq!(
            review_pasted_tsv(&"x".repeat(1_048_577)),
            Err(ImportError::TooLarge)
        );
    }
}
