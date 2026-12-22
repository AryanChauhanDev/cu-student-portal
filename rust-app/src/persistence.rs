//! Durable section-specific storage for verified CUIMS academic records. A read,
//! an unavailable field or a staged row is not itself evidence of a successful save.
use crate::attendance_review::{review_official_table, AttendanceEvidence};
use crate::sync::{
    Capture, Context, OfficialStore, Record, Section, StudentScope, Subject, VisibleRow,
};
use cu_store::{AcademicInput, AttendanceInput, Error, ScopedStore, StoreSection};
use std::collections::BTreeSet;
use std::path::Path;

/// Caller must establish `context` from the authenticated, top-level, committed
/// Android WebView before invoking this. Never feed pasted/untrusted rows here.
/// A percent-only row is useful for manual review, not verified attendance counts.
pub fn capture_visible_attendance(context: Context, grid: &[Vec<String>]) -> (Context, Capture) {
    let Ok(parsed) = review_official_table(grid) else {
        return (context, Capture::UncertainPage);
    };
    let mut rejected = parsed.rejected + parsed.duplicate_rows;
    let mut rows = Vec::with_capacity(parsed.rows.len());
    for row in parsed.rows {
        let AttendanceEvidence::Counts {
            observed,
            portal_percent,
            percent_mismatch: false,
        } = row.evidence
        else {
            rejected += 1;
            continue;
        };
        let key = match row.code.as_deref() {
            Some(code) => format!("code:{}", code.trim().to_lowercase()),
            None => format!("title:{}", row.title.trim().to_lowercase()),
        };
        rows.push(VisibleRow {
            key,
            record: Record::Attendance {
                subject: Subject {
                    code: row.code,
                    title: row.title,
                },
                attended: observed.attended(),
                held: observed.total(),
                reported_percent: portal_percent,
                estimated: false,
            },
        });
    }
    (
        context,
        Capture::Rows {
            rows,
            rejected_rows: rejected,
            limited: false,
        },
    )
}

pub struct AcademicStore {
    db: ScopedStore,
    binding: [u8; 16],
    scope: StudentScope,
    observed_at: i64,
}
/// Compatibility name for the original attendance-only adapter.
pub type AttendanceStore = AcademicStore;
impl AcademicStore {
    /// `private_accounts_dir` is app-private and `binding` is an opaque,
    /// verified account alias supplied by Android, NOT a UID from a text field.
    /// Time is supplied by the signed-in user's fresh sync, not stored on a read.
    pub fn open(
        private_accounts_dir: impl AsRef<Path>,
        binding: [u8; 16],
        observed_at: i64,
    ) -> cu_store::Result<Self> {
        let scope =
            StudentScope::from_local_binding(binding).ok_or(Error::Invalid("unknown account"))?;
        if observed_at <= 0 {
            return Err(Error::Invalid("unknown observation time"));
        }
        Ok(Self {
            db: ScopedStore::open_private(private_accounts_dir, binding)?,
            binding,
            scope,
            observed_at,
        })
    }
    /// Reviewed native CUIMS capture only; never route legacy or pasted rows here.
    pub(crate) fn open_cuims(
        private_accounts_dir: impl AsRef<Path>,
        binding: [u8; 16],
        observed_at: i64,
    ) -> cu_store::Result<Self> {
        let scope =
            StudentScope::from_local_binding(binding).ok_or(Error::Invalid("unknown account"))?;
        if observed_at <= 0 {
            return Err(Error::Invalid("unknown observation time"));
        }
        Ok(Self {
            db: ScopedStore::open_cuims_private(private_accounts_dir, binding)?,
            binding,
            scope,
            observed_at,
        })
    }

    pub fn summaries(
        &self,
        current: StudentScope,
    ) -> cu_store::Result<Vec<cu_store::SubjectSummary>> {
        if current != self.scope {
            return Err(Error::Invalid("wrong student"));
        }
        self.db.summaries(self.binding)
    }
}
impl OfficialStore for AcademicStore {
    type Error = Error;
    fn commit_visible(
        &mut self,
        scope: StudentScope,
        section: Section,
        rows: &[VisibleRow],
    ) -> Result<BTreeSet<String>, Self::Error> {
        if self.scope != scope
            || rows.is_empty()
            || rows.iter().any(|r| r.record.section() != section)
        {
            return Err(Error::Invalid(
                "unverified account, empty or mismatched section",
            ));
        }
        if section != Section::Attendance {
            let kind = store_section(section)
                .ok_or(Error::Invalid("profile storage not yet connected"))?;
            let mut accepted = Vec::with_capacity(rows.len());
            for row in rows {
                let payload = match &row.record {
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
                    } => AcademicInput::Slot {
                        subject: &subject.title,
                        code: subject.code.as_deref().unwrap_or(""),
                        day: *day,
                        start: *starts_at,
                        end: *ends_at,
                        teacher: teacher.as_deref().unwrap_or(""),
                        teacher_code: teacher_code.as_deref().unwrap_or(""),
                        group: group.as_deref().unwrap_or(""),
                        kind: class_type.as_deref().unwrap_or(""),
                        room: room.as_deref().unwrap_or(""),
                    },
                    Record::Mark {
                        subject,
                        exam,
                        earned,
                        maximum,
                        semester: None,
                        assessment_id: None,
                    } => AcademicInput::Mark {
                        subject: &subject.title,
                        code: subject.code.as_deref().unwrap_or(""),
                        exam,
                        earned: *earned,
                        maximum: *maximum,
                        date: "",
                    },
                    Record::Result {
                        subject,
                        semester,
                        grade,
                        points,
                        credits,
                    } => {
                        let semester = semester
                            .parse::<i64>()
                            .ok()
                            .filter(|v| *v > 0)
                            .ok_or(Error::Invalid("missing or invalid semester"))?;
                        let credits = credits
                            .map(|c| {
                                if !c.is_finite() || c.fract() != 0. || !(0.0..=2048.).contains(&c)
                                {
                                    Err(Error::Invalid(
                                        "credits not representable in pinned schema",
                                    ))
                                } else {
                                    Ok(c as i64)
                                }
                            })
                            .transpose()?;
                        AcademicInput::Result {
                            subject: &subject.title,
                            code: subject.code.as_deref().unwrap_or(""),
                            semester,
                            grade: grade.as_deref(),
                            points: *points,
                            credits,
                        }
                    }
                    Record::Module {
                        title,
                        date,
                        details,
                        amount,
                        paid,
                        due_amount,
                        status,
                        ..
                    } => {
                        if section == Section::Fees {
                            AcademicInput::Fee {
                                title,
                                body: details.as_deref().unwrap_or(""),
                                date: date.as_deref().unwrap_or(""),
                                amount: *amount,
                                paid: *paid,
                                due: *due_amount,
                                status: status.as_deref().unwrap_or(""),
                            }
                        } else if due_amount.is_some() {
                            return Err(Error::Invalid("fee balance on non-fee record"));
                        } else {
                            AcademicInput::Module {
                                title,
                                body: details.as_deref().unwrap_or(""),
                                date: date.as_deref().unwrap_or(""),
                                amount: *amount,
                                paid: *paid,
                                status: status.as_deref().unwrap_or(""),
                            }
                        }
                    }
                    Record::Mark {
                        subject,
                        exam,
                        earned,
                        maximum,
                        semester,
                        assessment_id,
                    } => {
                        let sem = semester
                            .as_deref()
                            .map(|v| {
                                v.parse::<u8>()
                                    .map_err(|_| Error::Invalid("invalid assessment semester"))
                            })
                            .transpose()?;
                        AcademicInput::ScopedMark {
                            subject: &subject.title,
                            code: subject.code.as_deref().unwrap_or(""),
                            exam,
                            semester: sem,
                            assessment_id: assessment_id.as_deref(),
                            earned: *earned,
                            maximum: *maximum,
                        }
                    }
                    _ => return Err(Error::Invalid("unsupported record")),
                };
                accepted.push((row.key.as_str(), payload));
            }
            if accepted.is_empty() {
                return Err(Error::Invalid(
                    "no rows safely representable in pinned schema",
                ));
            }
            return self
                .db
                .commit_rows(self.binding, kind, &accepted, self.observed_at);
        }
        let mut accepted = Vec::with_capacity(rows.len());
        for row in rows {
            let Record::Attendance {
                subject,
                attended,
                held,
                estimated: false,
                ..
            } = &row.record
            else {
                return Err(Error::Invalid("not official attendance counts"));
            };
            accepted.push((
                row.key.as_str(),
                AttendanceInput {
                    name: &subject.title,
                    code: subject.code.as_deref().unwrap_or(""),
                    attended: i64::from(*attended),
                    total: i64::from(*held),
                },
            ));
        }
        self.db
            .commit_attendance(self.binding, &accepted, self.observed_at)
    }
}

pub fn store_section(s: Section) -> Option<StoreSection> {
    Some(match s {
        Section::Profile => return None,
        Section::Attendance => StoreSection::Attendance,
        Section::Timetable => StoreSection::Timetable,
        Section::Marks => StoreSection::Marks,
        Section::Result => StoreSection::Result,
        Section::Syllabus => StoreSection::Syllabus,
        Section::DateSheet => StoreSection::DateSheet,
        Section::Notices => StoreSection::Notices,
        Section::Messages => StoreSection::Messages,
        Section::Fees => StoreSection::Fees,
        Section::Leaves => StoreSection::Leaves,
        Section::HostelMess => StoreSection::HostelMess,
    })
}
