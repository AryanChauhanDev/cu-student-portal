//! A local two-step import for a single, explicitly selected official CUIMS page.
//! Preview can only read a bounded, validated capture. Saving requires another
//! read of the same visible page, document epoch, account and complete evidence.
//! No raw capture, navigation URL, session token or student UID is saved here.
use crate::{
    account_alias::{bind_confirmed, existing_binding},
    persistence::AcademicStore,
    sync::{
        wire::{seal_official_capture, OfficialCaptureSeal},
        Capture, OfficialStore, Record, Section, StudentScope, VisibleRow,
    },
};
use cu_store::{ConfirmedProfileScope, ObservedProfile, ScopedStore};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::{Duration, Instant},
};
const REVIEW_LIFE: Duration = Duration::from_secs(120);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Unavailable,
    Stale,
    NotSaved,
}
pub struct Summary {
    pub section: Section,
    pub lines: Vec<Vec<String>>,
    pub withheld: usize,
    pub cgpa: Option<f64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Receipt {
    pub section: Section,
    pub saved: usize,
    pub offered: usize,
    pub withheld: usize,
    pub cgpa_offered: bool,
    pub cgpa_saved: bool,
}
pub(crate) struct Batch {
    pub(crate) section: Section,
    pub(crate) rows: Vec<VisibleRow>,
    pub(crate) withheld: usize,
    pub(crate) cgpa: Option<f64>,
}
struct Pending {
    seal: OfficialCaptureSeal,
    batch: Batch,
    epoch: u64,
    expires: Instant,
}
#[derive(Default)]
pub struct SectionReviewSession {
    pub(crate) auto: crate::auto_sections::AutoSections,
    pub(crate) profile_chain: Option<crate::profile_chain::ProfileChain>,
    pending: Option<Pending>,
}
pub fn named(key: &str) -> Option<Section> {
    Section::ALL.into_iter().find(|s| s.capture_key() == key)
}
fn fields(r: &Record) -> Vec<String> {
    let mut p = Vec::new();
    fn optional<'a>(keys: &[(&'a str, Option<&'a str>)], p: &mut Vec<String>) {
        for (k, v) in keys {
            if let Some(v) = v {
                p.push(format!("{k}: {v}"));
            }
        }
    }
    match r {
        Record::Profile(s) => optional(
            &[
                ("Student name", s.name.as_deref()),
                ("Course", s.course.as_deref()),
                ("Section", s.section.as_deref()),
                ("Mentor", s.mentor.as_deref()),
            ],
            &mut p,
        ),
        Record::Attendance {
            subject,
            attended,
            held,
            ..
        } => {
            p.push(subject.title.clone());
            optional(&[("Course code", subject.code.as_deref())], &mut p);
            p.push(format!("Attended {attended} of {held}"))
        }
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
        } => {
            p.push(subject.title.clone());
            p.push(format!(
                "Day {day}, {:02}:{:02} – {:02}:{:02}",
                starts_at / 60,
                starts_at % 60,
                ends_at / 60,
                ends_at % 60
            ));
            optional(
                &[
                    ("Code", subject.code.as_deref()),
                    ("Teacher", teacher.as_deref()),
                    ("Teacher code", teacher_code.as_deref()),
                    ("Group", group.as_deref()),
                    ("Class", class_type.as_deref()),
                    ("Room", room.as_deref()),
                ],
                &mut p,
            )
        }
        Record::Mark {
            subject,
            exam,
            assessment_id,
            earned,
            maximum,
            semester,
        } => {
            p.push(subject.title.clone());
            p.push(format!("{exam}: {earned}/{maximum}"));
            optional(
                &[
                    ("Course code", subject.code.as_deref()),
                    ("Assessment ID", assessment_id.as_deref()),
                    ("Semester", semester.as_deref()),
                ],
                &mut p,
            )
        }
        Record::Result {
            subject,
            semester,
            grade,
            points,
            credits,
        } => {
            p.push(subject.title.clone());
            p.push(format!("Semester: {semester}"));
            optional(
                &[
                    ("Course code", subject.code.as_deref()),
                    ("Grade", grade.as_deref()),
                ],
                &mut p,
            );
            if let Some(v) = points {
                p.push(format!("Grade points: {v}"))
            };
            if let Some(v) = credits {
                p.push(format!("Credits: {v}"))
            };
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
            p.push(title.clone());
            optional(
                &[
                    ("Date", date.as_deref()),
                    ("Details", details.as_deref()),
                    ("Status", status.as_deref()),
                ],
                &mut p,
            );
            for (name, v) in [("Amount", amount), ("Paid", paid), ("Due", due_amount)] {
                if let Some(v) = v {
                    p.push(format!("{name}: {v}"))
                }
            }
        }
    }
    p
}
pub(crate) fn prepared(seal: &OfficialCaptureSeal, section: Section) -> Result<Batch, Error> {
    let observation = seal.preview().map_err(|_| Error::Unavailable)?;
    prepare_observation(observation, section, seal.observed_uid())
}

/// Data-only preparation. `protected_uid` is used solely to redact the known
/// account identifier from output; it does not assert identity for these rows.
pub(crate) fn prepare_observation(
    observation: crate::sync::wire::OfficialObservation,
    section: Section,
    protected_uid: &str,
) -> Result<Batch, Error> {
    let Capture::Rows {
        rows,
        rejected_rows,
        limited,
    } = observation.capture
    else {
        return Err(Error::Unavailable);
    };
    // Whole capture must be available, not cut off by DOM/size/time bounds.
    if limited || rows.len() > 200 || rejected_rows > 4096 {
        return Err(Error::Unavailable);
    }
    let mut by_key = BTreeMap::new();
    let mut conflicts = BTreeSet::new();
    let mut withheld = rejected_rows;
    for row in rows {
        if row.record.section() != section
            || !row.record.valid()
            || row.key.len() > 512
            || row.key.trim().is_empty()
            || fields(&row.record).iter().any(|v| {
                v.as_bytes().len() > 1900
                    || v.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
                    || v.to_ascii_uppercase().contains(protected_uid)
            })
        {
            withheld += 1;
            continue;
        }
        if conflicts.contains(&row.key) {
            withheld += 1;
            continue;
        }
        if let Some(prev) = by_key.get(&row.key) {
            if prev != &row {
                by_key.remove(&row.key);
                conflicts.insert(row.key);
                withheld += 2
            } else {
                withheld += 1
            }
            continue;
        }
        by_key.insert(row.key.clone(), row);
    }
    let rows = by_key.into_values().collect::<Vec<_>>();
    if section == Section::Profile && rows.len() != 1 {
        return Err(Error::Unavailable);
    }
    let cgpa = observation
        .official_cgpa
        .filter(|v| section == Section::Result && v.is_finite() && (0.0..=10.0).contains(v));
    if rows.is_empty() && cgpa.is_none() {
        return Err(Error::Unavailable);
    }
    Ok(Batch {
        section,
        rows,
        withheld,
        cgpa,
    })
}
impl SectionReviewSession {
    pub fn invalidate(&mut self) {
        self.auto.end();
        self.profile_chain = None;
        self.pending = None
    }
    pub fn begin(
        &mut self,
        section: Section,
        origin: &str,
        epoch: u64,
        raw: &str,
        now: Instant,
    ) -> Result<Summary, Error> {
        self.invalidate();
        if epoch == 0 {
            return Err(Error::Stale);
        }
        let seal = seal_official_capture(section, origin, raw).map_err(|_| Error::Unavailable)?;
        let batch = prepared(&seal, section)?;
        let summary = Summary {
            section,
            lines: batch.rows.iter().map(|r| fields(&r.record)).collect(),
            withheld: batch.withheld,
            cgpa: batch.cgpa,
        };
        self.pending = Some(Pending {
            seal,
            batch,
            epoch,
            expires: now.checked_add(REVIEW_LIFE).ok_or(Error::Unavailable)?,
        });
        Ok(summary)
    }
    pub fn confirm(
        &mut self,
        section: Section,
        origin: &str,
        epoch: u64,
        raw: &str,
        root: &Path,
        at: i64,
        now: Instant,
    ) -> Result<Receipt, Error> {
        let old = self.pending.take().ok_or(Error::Stale)?;
        if old.epoch != epoch || old.batch.section != section || now >= old.expires {
            return Err(Error::Stale);
        }
        let seal = seal_official_capture(section, origin, raw).map_err(|_| Error::Stale)?;
        if old.seal != seal {
            return Err(Error::Stale);
        }
        if at <= 0 || !root.is_absolute() || !root.is_dir() {
            return Err(Error::NotSaved);
        }
        save_batch(
            old.batch,
            old.seal.observed_uid(),
            seal.observed_uid(),
            root,
            at,
        )
    }
}
pub(crate) fn save_batch(
    b: Batch,
    captured_uid: &str,
    current_uid: &str,
    root: &Path,
    at: i64,
) -> Result<Receipt, Error> {
    if captured_uid != current_uid || at <= 0 || !root.is_absolute() || !root.is_dir() {
        return Err(Error::Stale);
    }
    let section = b.section;
    let alias = bind_confirmed(root, current_uid).map_err(|_| Error::NotSaved)?;
    let scope = StudentScope::from_local_binding(alias).ok_or(Error::NotSaved)?;

    let mut receipt = Receipt {
        section,
        saved: 0,
        offered: b.rows.len(),
        withheld: b.withheld,
        cgpa_offered: b.cgpa.is_some(),
        cgpa_saved: false,
    };
    // Profile/CGPA are not counted as academic table rows unless a matching
    // persisted profile receipt names actual fresh fields. Profile and GPA
    // share the owner-bound CUIMS store, never the mixed preferences file.
    if section == Section::Profile || b.cgpa.is_some() {
        let ats = ConfirmedProfileScope::from_verified_page(captured_uid, current_uid, |uid| {
            existing_binding(root, uid).ok().flatten()
        })
        .map_err(|_| Error::NotSaved)?;
        if let Ok(mut authority) = ScopedStore::open_cuims_private(root, alias) {
            if section == Section::Profile {
                let [row] = &b.rows[..] else {
                    return Err(Error::NotSaved);
                };
                let Record::Profile(p) = &row.record else {
                    return Err(Error::NotSaved);
                };
                let obs = ObservedProfile {
                    student_name: p.name.clone().unwrap_or_default(),
                    mentor_name: p.mentor.clone().unwrap_or_default(),
                    course: p.course.clone().unwrap_or_default(),
                    section: p.section.clone().unwrap_or_default(),
                };
                let result = authority
                    .merge_cuims_profile(&ats, &obs, at)
                    .map_err(|_| Error::NotSaved)?;
                if result.at == at && !result.fields.is_empty() {
                    receipt.saved = 1
                }
                let offered = [
                    p.name.is_some(),
                    p.mentor.is_some(),
                    p.course.is_some(),
                    p.section.is_some(),
                ]
                .into_iter()
                .filter(|x| *x)
                .count();
                receipt.withheld += offered.saturating_sub(result.fields.len());
            }
            if let Some(v) = b.cgpa {
                receipt.cgpa_saved = authority.merge_cuims_cgpa(&ats, v, at).is_ok()
            }
        }
    }
    if section != Section::Profile && !b.rows.is_empty() {
        let expected = b
            .rows
            .iter()
            .map(|r| r.key.as_str())
            .collect::<BTreeSet<_>>();
        if let Ok(mut store) = AcademicStore::open_cuims(root, alias, at) {
            if let Ok(keys) = store.commit_visible(scope, section, &b.rows) {
                if keys.iter().all(|k| expected.contains(k.as_str())) {
                    receipt.saved = keys.len()
                }
            }
        }
    }
    if receipt.saved == 0 && !receipt.cgpa_saved {
        return Err(Error::NotSaved);
    }
    Ok(receipt)
}
