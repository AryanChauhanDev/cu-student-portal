//! Redacted, locally confirmed per-section status; never prints profile labels,
//! course titles, portal URLs, identifiers, scores or a raw sync capture.
use crate::{
    offline_session::{OfflineError, OfflineSession},
    persistence::store_section,
    sync::Section,
};
use cu_store::{ScopedStore, SectionObservation};
use std::{fmt::Write, path::Path, time::Instant};
fn age(at: i64, now: i64) -> String {
    if at <= 0 || now < at {
        return "time unavailable".to_owned();
    }
    let minutes = (now - at) / 60000;
    match minutes {
        0 => "within the last minute".into(),
        1 => "1 minute ago".into(),
        2..=59 => format!("{minutes} minutes ago"),
        60..=1439 => {
            let h = minutes / 60;
            format!("{h} hour{} ago", if h == 1 { "" } else { "s" })
        }
        _ => {
            let d = minutes / 1440;
            format!("{d} day{} ago", if d == 1 { "" } else { "s" })
        }
    }
}
pub fn confirmed_status(
    session: &mut OfflineSession,
    root: &Path,
    now: Instant,
    wall_ms: i64,
) -> Result<String, OfflineError> {
    let (binding, _) = session.authorized_action(root, now)?;
    let store = ScopedStore::open_cuims_read_only(root, binding)
        .map_err(|_| OfflineError::StorageUnavailable)?;
    let mut out =
        String::from("Locally confirmed CUIMS sync receipts (not a live portal check).\n");
    for section in Section::ALL {
        let status = if section == Section::Profile {
            let v = store
                .cuims_profile(binding)
                .map_err(|_| OfflineError::StorageUnavailable)?;
            let stamps = [v.student_name, v.mentor_name, v.course, v.section]
                .into_iter()
                .flatten()
                .map(|f| f.observed_at)
                .collect::<Vec<_>>();
            match stamps.iter().max() {
                Some(at) => format!(
                    "{} observed fields; latest {}",
                    stamps.len(),
                    age(*at, wall_ms)
                ),
                None => "no confirmed save".into(),
            }
        } else {
            let s = store_section(section).ok_or(OfflineError::StorageUnavailable)?;
            match store
                .section_observation(binding, s)
                .map_err(|_| OfflineError::StorageUnavailable)?
            {
                SectionObservation::Never => "no confirmed save".into(),
                SectionObservation::Saved { at, rows: Some(n) } => {
                    format!("{n} {} confirmed {}",if n==1{"row"}else{"rows"}, age(at, wall_ms))
                }
                SectionObservation::Saved { at, rows: None } => {
                    format!("saved {}; row count unavailable", age(at, wall_ms))
                }
                SectionObservation::ConfirmedEmpty { at } => {
                    format!("confirmed empty {}; cached rows retained", age(at, wall_ms))
                }
            }
        };
        let _ = writeln!(out, "{}: {status}", section.label());
    }
    if let Some((_, at)) = store
        .cuims_cgpa(binding)
        .map_err(|_| OfflineError::StorageUnavailable)?
    {
        let _ = writeln!(
            out,
            "Official cumulative GPA: confirmed {}; value omitted",
            age(at, wall_ms)
        );
    }
    if session.remaining_millis(Instant::now()) == 0 {
        return Err(OfflineError::Locked);
    }
    Ok(out)
}
