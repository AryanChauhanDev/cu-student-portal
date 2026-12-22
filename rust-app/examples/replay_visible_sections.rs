//! Replay intercepted synthetic Chromium fixtures through the real staged
//! CUIMS save and owner-bound SQLite projection. Never opens the live portal.
use cu_portal::{
    account_alias::existing_binding,
    auto_sections::{AutoRead, AutoSections},
    sync::Section,
};
use cu_store::{ScopedStore, SectionObservation, StoreSection};
use std::{env, fs, path::PathBuf, time::Instant};

const ORIGIN: &str = "https://students.cuchd.in";
const OBSERVATIONS: [StoreSection; 11] = [
    StoreSection::Attendance,
    StoreSection::Timetable,
    StoreSection::Marks,
    StoreSection::Result,
    StoreSection::Syllabus,
    StoreSection::DateSheet,
    StoreSection::Notices,
    StoreSection::Messages,
    StoreSection::Fees,
    StoreSection::Leaves,
    StoreSection::HostelMess,
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    if args.len() != 2 || args[1].exists() {
        return Err("supply the captured fixture directory and a new disposable store path".into());
    }
    let now = Instant::now();
    let mut auto = AutoSections::default();
    assert!(auto.begin(ORIGIN, now));
    for (i, section) in Section::ALL.into_iter().enumerate() {
        let raw = fs::read_to_string(args[0].join(format!("{}.json", section.capture_key())))?;
        assert_eq!(auto.stage(section, &raw, ORIGIN, i as u64 + 1, now), AutoRead::Ready, "{section:?}");
    }
    let groups = auto.summary(now).expect("all observed sections staged");
    assert_eq!(groups.len(), Section::ALL.len());
    assert!(groups.iter().all(|group| group.collected && group.rows > 0));
    assert!(groups.iter().find(|g| g.section == Section::Result).unwrap().has_cgpa);
    assert!(!args[1].exists(), "review created any durable data");
    fs::create_dir(&args[1])?;
    let identity = fs::read_to_string(args[0].join("identity.json"))?;
    let saved = auto.confirm(&identity, ORIGIN, Section::ALL.len() as u64, &args[1], 1, now)
        .expect("synthetic user review confirmed");
    assert_eq!(saved.groups.len(), Section::ALL.len());
    assert!(saved.groups.iter().all(|(_, receipt)| receipt.is_some_and(|r| r.saved > 0)));
    let binding = existing_binding(&args[1], "TEST001").expect("synthetic capture verified")
        .expect("synthetic account was not bound");
    let verified = ScopedStore::open_cuims_read_only(&args[1], binding)?;
    assert!(verified.cuims_profile(binding)?.student_name.is_some());
    assert_eq!(verified.cuims_cgpa(binding)?, Some((8.25, 1)));
    for section in OBSERVATIONS {
        assert!(matches!(
            verified.section_observation(binding, section)?,
            SectionObservation::Saved { .. }
        ), "{section:?} not reopened from the CUIMS store");
    }
    assert!(ScopedStore::open_existing_read_only(&args[1], binding).is_err());
    println!("Observed, reviewed, saved and reopened 12/12 intercepted synthetic sections and explicit CGPA in the CUIMS-only store. No live CUIMS.");
    Ok(())
}
