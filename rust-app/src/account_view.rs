//! Read only the local rows required by the currently admitted native screen.
//! Never infer a logged-in identity from a route, a displayed name or a DB file.
//! This adapter is not an authentication mechanism: Android must supply the
//! current account from a separately verified, unlocked local session.
use crate::sync::StudentScope;
use cu_store::{Error, ScopedStore, SectionObservation, StoreSection};
use cu_ui_model::{
    AccountScreens, AssessmentEntry, GradeEntry, Module, ModuleEntry, Route, ScheduleEntry, Shell,
    SubjectRow, Surface, Weekday,
};

/// Copies a read-only view for **one** display pass. On lock, logout, account
/// switch or query failure the host discards the old document and snapshot.
/// A successful zero-row query describes *local storage*, never university
/// coverage. Without an explicit per-section empty receipt it is left unavailable.
pub fn read_current(
    store: &ScopedStore,
    shell: &Shell,
    current: StudentScope,
) -> cu_store::Result<AccountScreens> {
    let Surface::Screen(route) = shell.surface() else {
        return Err(Error::Invalid("screen is not unlocked"));
    };
    if !shell.tabs_visible() {
        return Err(Error::Invalid("no locally verified academic session"));
    }
    let binding = current.storage_binding();
    store.verify_scope(binding)?;
    let empty_seen = |k| -> cu_store::Result<bool> {
        Ok(matches!(
            store.section_observation(binding, k)?,
            SectionObservation::ConfirmedEmpty { .. }
        ))
    };
    let mut view = AccountScreens::default();
    let mut codes = std::collections::BTreeMap::new();
    if matches!(
        route,
        Route::Home | Route::Subjects | Route::Subject(_) | Route::Prediction
    ) {
        let mut subjects = Vec::new();
        for s in store.summaries(binding)? {
            if matches!(route, Route::Subject(_)) && !s.code.trim().is_empty() {
                *codes
                    .entry(s.code.trim().to_ascii_lowercase())
                    .or_insert(0usize) += 1;
            }
            if matches!(route,Route::Subject(i) if s.id!=i) {
                continue;
            }
            let attendance = match (u32::try_from(s.attended), u32::try_from(s.total)) {
                (Ok(a), Ok(n)) if a <= n && n > 0 => Some((a, n)),
                _ => None,
            };
            let info = store.subject_info(binding, s.id)?;
            if let Some(t) = info
                .as_ref()
                .and_then(|x| x.target)
                .and_then(|n| u8::try_from(n).ok())
                .filter(|n| (1..=100).contains(n))
            {
                view.local.attendance_targets.insert(s.id, t);
            }
            subjects.push(SubjectRow {
                id: s.id,
                name: s.name,
                code: s.code,
                attendance,
                credits: info
                    .and_then(|v| v.credits)
                    .and_then(|n| u16::try_from(n).ok()),
            });
        }
        view.subjects =
            (!subjects.is_empty() || empty_seen(StoreSection::Attendance)?).then_some(subjects);
    }
    if matches!(
        route,
        Route::Timetable | Route::Home | Route::Subject(_) | Route::Prediction
    ) {
        let mut slots = Vec::new();
        for t in store.timetable(binding)? {
            if matches!(route,Route::Subject(i) if t.subject_id!=i) {
                continue;
            }
            let Some(day) = u8::try_from(t.weekday).ok().and_then(Weekday::new) else {
                return Err(Error::Invalid("unreadable timetable weekday"));
            };
            let (Ok(start), Ok(end)) = (u16::try_from(t.start_min), u16::try_from(t.end_min))
            else {
                return Err(Error::Invalid("unreadable timetable time"));
            };
            if start >= end || end > 1440 {
                return Err(Error::Invalid("invalid timetable interval"));
            }
            if matches!(route, Route::Prediction | Route::Subject(_)) {
                view.local
                    .weekdays
                    .entry(t.subject_id)
                    .or_default()
                    .push(day);
                if matches!(route, Route::Subject(_)) {
                    view.local
                        .subject_slots
                        .entry(t.subject_id)
                        .or_default()
                        .push((day, start, end, t.room.clone()));
                }
            }
            slots.push(ScheduleEntry {
                day,
                start,
                end,
                subject: t.subject_name,
                code: t.subject_code,
                room: t.room,
                teacher: t.teacher,
                teacher_code: t.teacher_code,
                group: t.group_name,
                kind: t.kind,
            })
        }
        view.timetable =
            (!slots.is_empty() || empty_seen(StoreSection::Timetable)?).then_some(slots);
    }
    if matches!(route, Route::Marks | Route::Subject(_)) {
        let rows: Vec<_> = store
            .marks(binding)?
            .into_iter()
            .filter(|m| !matches!(route,Route::Subject(i) if m.subject_id!=i))
            .map(|m| AssessmentEntry {
                subject_id: m.subject_id,
                subject: m.subject_name,
                code: m.subject_code,
                exam: m.assessment,
                date: m.date,
                earned: m.earned,
                maximum: m.maximum,
            })
            .collect();
        if route == Route::Marks {
            view.local.marks_roster = Some(store.marks_roster(binding)?);
            view.local.saved_assessments = Some(rows.len());
            view.local.marks_syllabus = Some(
                store
                    .module_items(binding, "syllabus")?
                    .into_iter()
                    .map(|r| (r.title, r.body))
                    .collect(),
            );
        }
        view.marks = (!rows.is_empty() || empty_seen(StoreSection::Marks)?).then_some(rows)
    }
    if route == Route::Result {
        let rows: Vec<_> = store
            .results(binding)?
            .into_iter()
            .map(|r| GradeEntry {
                semester: u8::try_from(r.semester).ok().filter(|n| *n > 0),
                subject: r.name,
                code: r.code,
                grade: r.grade.unwrap_or_default(),
                points: r.points,
                credits: r.credits.and_then(|c| u16::try_from(c).ok()),
            })
            .collect();
        view.results = (!rows.is_empty() || empty_seen(StoreSection::Result)?).then_some(rows)
    }
    if let Route::Module(m) = route {
        let rows: Vec<_> = store
            .module_items(binding, m.id())?
            .into_iter()
            .map(|r| ModuleEntry {
                module: m,
                title: r.title,
                body: r.body,
                date: r.date,
                status: r.status,
                amount_paise: if m == Module::Fees {
                    r.amount.and_then(known_paise)
                } else {
                    None
                },
                recorded_due_paise: r.reported_due_paise,
                current_fee_snapshot: r.current_fee_snapshot,
                paid_paise: if m == Module::Fees {
                    r.paid.and_then(known_paise)
                } else {
                    None
                },
            })
            .collect();
        let section = match m {
            Module::Fees => StoreSection::Fees,
            Module::DateSheet => StoreSection::DateSheet,
            Module::Messages => StoreSection::Messages,
            Module::Leaves => StoreSection::Leaves,
            Module::Hostel => StoreSection::HostelMess,
            Module::Notices => StoreSection::Notices,
        };
        view.modules = (!rows.is_empty() || empty_seen(section)?).then_some(rows);
    }
    if matches!(route, Route::Home | Route::Subjects) {
        for r in store.local_attendance(binding)? {
            let v = view.local.latest_local.entry(r.subject_id).or_default();
            if v.len() < 5 {
                v.push((
                    r.date,
                    match r.mark {
                        cu_store::AttendanceMark::Present => "Present",
                        cu_store::AttendanceMark::Absent => "Absent",
                        cu_store::AttendanceMark::Cancelled => "Cancelled",
                    }
                    .to_owned(),
                ));
            }
        }
    }
    if let Route::Subject(id) = route {
        if let Some(code) = view
            .subjects
            .as_ref()
            .and_then(|rows| rows.iter().find(|s| s.id == id))
            .map(|s| s.code.trim())
            .filter(|c| codes.get(&c.to_ascii_lowercase()) == Some(&1))
        {
            // Require a complete code in a plan title; avoid matching an incidental mention in body text.
            let plans = store
                .module_items(binding, "syllabus")?
                .into_iter()
                .filter(|r| {
                    r.title
                        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
                        .any(|token| token.eq_ignore_ascii_case(code))
                })
                .map(|r| (r.title, r.body))
                .collect();
            view.local.course_plan = Some(plans);
        }
        let rows = store
            .local_attendance_for(binding, id)?
            .into_iter()
            .take(10)
            .map(|r| {
                (
                    r.date,
                    match r.mark {
                        cu_store::AttendanceMark::Present => "Present",
                        cu_store::AttendanceMark::Absent => "Absent",
                        cu_store::AttendanceMark::Cancelled => "Cancelled",
                    }
                    .to_owned(),
                )
            })
            .collect();
        view.local.recent_attendance = Some(rows);
    }
    Ok(view)
}

/// Fresh display pass with per-account preferences. The current local scope and
/// every store read are checked; it never infers a trusted identity or reads a photo file.
pub fn read_current_with_settings(
    store: &ScopedStore,
    prefs: &cu_store::ScopedPreferences,
    shell: &Shell,
    current: StudentScope,
) -> cu_store::Result<AccountScreens> {
    let mut view = read_current(store, shell, current)?;
    let Surface::Screen(route) = shell.surface() else {
        return Err(Error::Invalid("screen is not unlocked"));
    };
    if matches!(
        route,
        Route::Home
            | Route::IdCard
            | Route::Settings
            | Route::Subject(_)
            | Route::Prediction
            | Route::Subjects
            | Route::Result
    ) {
        let state = prefs.profile_snapshot(current.storage_binding())?.displayed;
        view.local.target = Some(state.target);
        view.local.dark_theme = Some(state.dark);
        view.cgpa_hidden = state.cgpa_hidden;
        if matches!(route, Route::Home | Route::Result) && !state.cgpa_hidden {
            view.cgpa = prefs.verified_cgpa(current.storage_binding())?.map(|c| c.0);
        }
        if matches!(route, Route::Home | Route::IdCard | Route::Settings) {
            let present = |s: String| (!s.trim().is_empty()).then_some(s);
            view.display_name = present(state.name);
            view.course = present(state.course);
            view.mentor = present(state.mentor);
            view.local.section = present(state.section);
        }
    }
    Ok(view)
}

// Store read models resolve historical ambiguous zeros. A confirmed numeric
// zero is displayable. Never silently round away sub-paise amounts.
fn known_paise(n: f64) -> Option<u64> {
    if !n.is_finite() || n < 0.0 || n > 90_000_000_000.0 {
        return None;
    }
    let cents = n * 100.;
    let rounded = cents.round();
    ((cents - rounded).abs() < 0.00001).then_some(rounded as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsupported_and_ambiguous_currency_is_not_reported_as_real_zero() {
        assert_eq!(known_paise(0.), Some(0));
        assert_eq!(known_paise(-3.), None);
        assert_eq!(known_paise(f64::NAN), None);
        assert_eq!(known_paise(20.55), Some(2055));
        assert_eq!(known_paise(1.001), None);
    }
}

/// Opt in only after the host has wired native editors and a separate delete
/// confirmation. Identifiers returned here refer only to editable local rows.
pub fn read_with_editors(
    store: &ScopedStore,
    prefs: &cu_store::ScopedPreferences,
    shell: &Shell,
    scope: StudentScope,
) -> cu_store::Result<AccountScreens> {
    let mut v = read_current_with_settings(store, prefs, shell, scope)?;
    let Surface::Screen(r) = shell.surface() else {
        return Err(Error::Invalid("screen is not unlocked"));
    };
    add_manual_controls(store, scope, r, &mut v)?;
    Ok(v)
}
/// Called only after a correctly admitted route snapshot; no private reads for unrelated routes.
pub(crate) fn add_manual_controls(
    store: &ScopedStore,
    scope: StudentScope,
    r: Route,
    v: &mut AccountScreens,
) -> cu_store::Result<()> {
    use cu_store::{ManualKind as K, ManualRecord as M};
    let k = match r {
        Route::Prediction => {
            v.local.native.horizon_picker = true;
            return Ok(());
        }
        Route::Subject(id) => {
            v.local.native.attendance_note = store
                .manual_subject_revision(scope.storage_binding(), id)?
                .is_some();
            return Ok(());
        }
        Route::Subjects => K::Subject,
        Route::Timetable => K::Slot,
        Route::Marks => K::Assessment,
        Route::Result => K::Result,
        Route::Module(_) => K::Module,
        Route::Settings => {
            v.local.native.profile = true;
            v.local.native.preferences = true;
            return Ok(());
        }
        _ => return Ok(()),
    };
    v.local.manual_ids.clear();
    for row in store.manual_rows(scope.storage_binding(), k)? {
        let (kind, label) = match row.record {
            M::Subject { name, .. } => ("subject".into(), name),
            M::Slot {
                room, start, day, ..
            } => (
                "slot".into(),
                format!("Day {day}, {:02}:{:02} {room}", start / 60, start % 60),
            ),
            M::Assessment { name, .. } => ("assessment".into(), name),
            M::Result { name, .. } => ("result".into(), name),
            M::Module { kind, title, .. } if matches!(r,Route::Module(m) if m.id()==kind) => {
                (kind, title)
            }
            _ => continue,
        };
        v.local.manual_ids.push((kind, row.version.id, label));
    }
    v.local.native.editors = true;
    Ok(())
}
