//! Replay the bounded outputs of the real headless-Chromium capture into Rust
//! and a disposable SQLite store. Arguments: fixture output dir, empty store dir.
use cu_portal::persistence::AcademicStore;
use cu_portal::sync::{
    wire::capture_from_wire, Capture, Context, Coordinator, Mode, Outcome, Section, StudentScope,
};
use std::{env, fs, path::PathBuf};

const ORIGIN: &str = "https://students.cuchd.in";
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    if args.len() != 2 || args[1].exists() {
        return Err("supply the captured fixture directory and a new disposable store path".into());
    }
    let binding = [113; 16];
    let scope = StudentScope::from_local_binding(binding).expect("fixture scope");
    let mut coordinator = Coordinator::new(scope, Mode::AutoSync);
    let mut observed = 0;
    for (index, section) in Section::ALL.into_iter().enumerate() {
        let current =
            Context::new(ORIGIN, ORIGIN, scope, index as u64 + 1).expect("fixture context");
        let raw = fs::read_to_string(args[0].join(format!("{}.json", section.capture_key())))?;
        let observation = capture_from_wire(current, section, ORIGIN, "TEST001", &raw)
            .unwrap_or_else(|error| panic!("{section:?}: {error:?}"));
        if section == Section::Result {
            assert_eq!(observation.official_cgpa, Some(8.25));
        } else {
            assert!(observation.official_cgpa.is_none());
        }
        assert!(
            matches!(&observation.capture,Capture::Rows { rows,.. } if !rows.is_empty()),
            "{section:?} typed observation is missing"
        );
        let request = coordinator.request(current).expect("current request");
        coordinator
            .receive(request, current, observation.capture)
            .expect("current document");
        assert!(
            matches!(
                coordinator.outcome(section),
                Some(Outcome::WaitingForSave { .. })
            ),
            "{section:?} did not stage a verified row"
        );
        observed += 1;
    }
    assert!(!args[1].exists(), "a read created storage");
    fs::create_dir(&args[1])?;
    let mut store = AcademicStore::open(&args[1], binding, 1)?;
    let last = Context::new(ORIGIN, ORIGIN, scope, 12).expect("fixture context");
    coordinator
        .commit(last, &mut store)
        .expect("authorized fixture commit");
    let saved = Section::ALL
        .into_iter()
        .filter(|section| {
            matches!(
                coordinator.outcome(*section),
                Some(Outcome::Saved { .. } | Outcome::Partial { .. })
            )
        })
        .count();
    // Exact 26dfb28 does not yet expose a durable profile write via this store.
    assert_eq!(
        coordinator.outcome(Section::Profile),
        Some(Outcome::UnconfirmedSave)
    );
    assert_eq!(saved, 11);
    let rediscovered = AcademicStore::open(&args[1], binding, 2)?.summaries(scope)?;
    assert!(
        !rediscovered.is_empty(),
        "attendance not reopened from SQLite"
    );
    let status = coordinator.copyable_status();
    assert!(!status.contains("TEST001") && !status.contains("Sample Student"));
    println!("Observed {observed}/12 sections from Browser fixtures. Truthful SQLite receipts: {saved}/12 (profile unconfirmed). Reopened saved attendance.");
    Ok(())
}
