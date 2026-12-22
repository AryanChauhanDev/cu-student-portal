#![cfg(unix)]
use cu_portal::account_alias::bind_confirmed;
use cu_portal::app_pin::{AppPinStore, Attempt};
use cu_portal::offline_session::{OfflineError, OfflineSession, PinStage};
use cu_store::{AttendanceInput, ScopedStore};
use std::path::PathBuf;
use std::time::{Duration, Instant};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static ID: AtomicU64 = AtomicU64::new(1);
        let p = std::env::temp_dir().join(format!(
            "cu-offline-scope-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn seed_without_pin_policy(&self) -> [u8; 16] {
        let alias = bind_confirmed(&self.0, "SYN123").unwrap();
        let mut db = ScopedStore::open_cuims_private(&self.0, alias).unwrap();
        db.commit_attendance(
            alias,
            &[(
                "one",
                AttendanceInput {
                    name: "Synthetic Software",
                    code: "SW1",
                    attended: 0,
                    total: 8,
                },
            )],
            1000,
        )
        .unwrap();
        alias
    }
    fn seed(&self) -> [u8; 16] {
        let alias = self.seed_without_pin_policy();
        AppPinStore::open_after_system_verification(&self.0)
            .unwrap()
            .explicitly_skip_initial_setup()
            .unwrap();
        alias
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn no_storage_or_identity_is_created_by_unlock_or_read() {
    let f = Fixture::new();
    let now = Instant::now();
    let mut s = OfflineSession::new();
    assert!(s.snapshot("home", &f.0, now).is_err());
    let id = s.request(now).unwrap();
    assert_eq!(
        s.accept_verified_unlock(id, &f.0, now),
        Err(OfflineError::NoConfirmedAccount)
    );
    assert_eq!(std::fs::read_dir(&f.0).unwrap().count(), 0);
    let alias = bind_confirmed(&f.0, "SYN123").unwrap();
    AppPinStore::open_after_system_verification(&f.0)
        .unwrap()
        .explicitly_skip_initial_setup()
        .unwrap();
    let mut legacy = ScopedStore::open_private(&f.0, alias).unwrap();
    legacy.commit_attendance(alias, &[("old", AttendanceInput {
        name: "Old cached example",
        code: "OLD01",
        attended: 2,
        total: 3,
    })], 1000).unwrap();
    let before = legacy.summaries(alias).unwrap();
    let id = s.request(now).unwrap();
    assert_eq!(
        s.accept_verified_unlock(id, &f.0, now),
        Err(OfflineError::NoConfirmedAccount)
    );
    assert!(!ScopedStore::validate_cuims_file_for_reset(&f.0, alias).unwrap());
    assert_eq!(legacy.summaries(alias).unwrap(), before);
}
#[test]
fn disk_rows_only_after_one_use_unlock_and_only_for_current_view() {
    let f = Fixture::new();
    f.seed();
    let now = Instant::now();
    let mut s = OfflineSession::new();
    let n = s.request(now).unwrap();
    assert!(s.accept_verified_unlock(n, &f.0, now).is_ok());
    let v = s.snapshot("home", &f.0, now).unwrap();
    let rows = v.subjects.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Synthetic Software");
    assert_eq!(rows[0].attendance, Some((0, 8)));
    assert!(s.snapshot("marks", &f.0, now).unwrap().subjects.is_none());
    assert!(s.snapshot("login", &f.0, now).is_err());
    assert_eq!(s.remaining_millis(now), 60_000);
    assert_eq!(s.remaining_millis(now + Duration::from_secs(60)), 0);
    assert!(s.snapshot("home", &f.0, now).is_err());
    assert_eq!(
        s.accept_verified_unlock(n, &f.0, now),
        Err(OfflineError::StaleChallenge)
    );
}
#[test]
fn challenge_may_not_cross_activity_root_or_lock() {
    let a = Fixture::new();
    let b = Fixture::new();
    a.seed();
    b.seed();
    let now = Instant::now();
    let (mut one, mut two) = (OfflineSession::new(), OfflineSession::new());
    let n = one.request(now).unwrap();
    let other = two.request(now).unwrap();
    assert_ne!(n, other);
    assert_eq!(
        two.accept_verified_unlock(n, &a.0, now),
        Err(OfflineError::StaleChallenge)
    );
    assert!(one.accept_verified_unlock(n, &a.0, now).is_ok());
    assert!(one.snapshot("home", &b.0, now).is_err());
    assert!(one.snapshot("home", &a.0, now).is_err());
    let n = one.request(now).unwrap();
    one.lock();
    assert_eq!(
        one.accept_verified_unlock(n, &a.0, now),
        Err(OfflineError::StaleChallenge)
    );
    let n = one.request(now).unwrap();
    assert_eq!(
        one.accept_verified_unlock(n, &a.0, now + Duration::from_secs(120)),
        Err(OfflineError::StaleChallenge)
    );
}
#[test]
fn read_only_store_cannot_commit_against_reopened_user_data() {
    let f = Fixture::new();
    let alias = f.seed();
    let mut db = ScopedStore::open_cuims_read_only(&f.0, alias).unwrap();
    assert!(db
        .commit_attendance(
            alias,
            &[(
                "one",
                AttendanceInput {
                    name: "Overwrite",
                    code: "SW1",
                    attended: 8,
                    total: 8
                }
            )],
            1001
        )
        .is_err());
    drop(db);
    let again = ScopedStore::open_cuims_read_only(&f.0, alias).unwrap();
    assert_eq!(again.summaries(alias).unwrap()[0].attended, 0);
}

#[test]
fn uncertain_registry_revokes_lease_even_after_fixture_restoration() {
    let f = Fixture::new();
    f.seed();
    let mut s = OfflineSession::new();
    let now = Instant::now();
    let n = s.request(now).unwrap();
    s.accept_verified_unlock(n, &f.0, now).unwrap();
    let registry = f.0.join("cu-account-alias-v1").join("aliases.sqlite");
    let hold = registry.with_extension("hold");
    std::fs::rename(&registry, &hold).unwrap();
    assert!(s.snapshot("home", &f.0, now).is_err());
    std::fs::rename(&hold, &registry).unwrap();
    assert!(s.snapshot("home", &f.0, now).is_err());
    let n = s.request(now).unwrap();
    s.accept_verified_unlock(n, &f.0, now).unwrap();
    assert!(s.snapshot("home", &f.0, now).is_ok());
}

#[test]
fn unconfigured_account_demands_a_real_stage_and_recreated_session_requires_enrolled_pin() {
    let root = Fixture::new();
    root.seed_without_pin_policy();
    let now = Instant::now();
    let mut s = OfflineSession::new();
    let mut unauth = *b"2580";
    assert!(s.submit_pin(&root.0, 1, now, &mut unauth).is_err());
    assert_eq!(unauth, [0; 4]);
    assert!(s.skip_pin_setup(&root.0, 1, now).is_err());
    let n = s.request(now).unwrap();
    assert_eq!(
        s.accept_verified_unlock(n, &root.0, now),
        Err(OfflineError::PinSetupRequired)
    );
    assert_eq!(s.pin_stage(&root.0, n, now), Ok(PinStage::SetupRequired));
    assert!(s.snapshot("home", &root.0, now).is_err());
    let mut a = *b"2580";
    let mut b = a;
    s.enroll_initial_pin(&root.0, n, now, &mut a, &mut b)
        .unwrap();
    assert_eq!((a, b), ([0; 4], [0; 4]));
    assert!(s.snapshot("home", &root.0, now).is_ok());
    drop(s);
    let mut reboot = OfflineSession::new();
    let ordinary = reboot.request(now).unwrap();
    assert_eq!(
        reboot.accept_verified_unlock(ordinary, &root.0, now),
        Err(OfflineError::PinRequired)
    );
    assert_eq!(
        reboot.pin_stage(&root.0, ordinary, now),
        Ok(PinStage::Required {
            length: 4,
            remaining: 5
        })
    );
    assert!(reboot.snapshot("home", &root.0, now).is_err());
    let mut invalid = *b"5555";
    assert_eq!(
        reboot.submit_pin(&root.0, ordinary, now, &mut invalid),
        Ok(Attempt::Wrong {
            remaining: 4,
            warn: false
        })
    );
    assert_eq!(invalid, [0; 4]);
    assert!(reboot.snapshot("home", &root.0, now).is_err());
    let mut pin = *b"2580";
    assert_eq!(
        reboot.submit_pin(&root.0, ordinary, now, &mut pin),
        Ok(Attempt::Verified)
    );
    assert_eq!(pin, [0; 4]);
    assert!(reboot.snapshot("home", &root.0, now).is_ok());
    let mut replay = *b"2580";
    assert!(reboot
        .submit_pin(&root.0, ordinary, now, &mut replay)
        .is_err());
}
#[test]
fn setup_disarm_stage_is_bound_to_the_exact_foreground_ticket_and_root() {
    let a = Fixture::new();
    let b = Fixture::new();
    a.seed_without_pin_policy();
    b.seed_without_pin_policy();
    let now = Instant::now();
    let mut s = OfflineSession::new();
    let n = s.request(now).unwrap();
    assert_eq!(
        s.accept_verified_unlock(n, &a.0, now),
        Err(OfflineError::PinSetupRequired)
    );
    assert!(s.skip_pin_setup(&b.0, n, now).is_err());
    assert!(s.skip_pin_setup(&a.0, n, now).is_err());
    let n = s.request(now).unwrap();
    assert_eq!(
        s.accept_verified_unlock(n, &a.0, now),
        Err(OfflineError::PinSetupRequired)
    );
    assert!(s
        .skip_pin_setup(&a.0, n, now + Duration::from_secs(61))
        .is_err());
    let n = s.request(now).unwrap();
    assert_eq!(
        s.accept_verified_unlock(n, &a.0, now),
        Err(OfflineError::PinSetupRequired)
    );
    s.lock();
    assert!(s.skip_pin_setup(&a.0, n, now).is_err());
    assert!(!a.0.join("cu-app-pin-v1").exists());
    assert!(!b.0.join("cu-app-pin-v1").exists());
    let n = s.request(now).unwrap();
    assert_eq!(
        s.accept_verified_unlock(n, &a.0, now),
        Err(OfflineError::PinSetupRequired)
    );
    s.skip_pin_setup(&a.0, n, now).unwrap();
    assert!(s.snapshot("home", &a.0, now).is_ok());
    assert!(!b.0.join("cu-app-pin-v1").exists());
}

#[test]
fn actual_private_routes_cover_every_module_and_sync_landing_but_no_login() {
    let f = Fixture::new();
    f.seed();
    let now = Instant::now();
    let mut s = OfflineSession::new();
    let n = s.request(now).unwrap();
    s.accept_verified_unlock(n, &f.0, now).unwrap();
    for m in cu_ui_model::Module::ALL {
        assert!(s.snapshot(m.id(), &f.0, now).is_ok(), "{}", m.id())
    }
    for page in ["sync", "autosync"] {
        let v = s.snapshot(page, &f.0, now).unwrap();
        assert!(v.subjects.is_none() && v.display_name.is_none())
    }
    assert!(s.snapshot("login", &f.0, now).is_err());
    s.lock();
    assert!(s.snapshot("sync", &f.0, now).is_err());
}

#[test]
fn copyable_status_has_no_account_identity_titles_or_grades_and_requires_owner_unlock() {
    use cu_store::{ConfirmedProfileScope, ObservedProfile, ScopedPreferences, StoreSection};

    let f = Fixture::new();
    let alias = f.seed();
    let scope = ConfirmedProfileScope::from_verified_page("SYN123", "SYN123", |_| Some(alias))
        .unwrap();
    let mut legacy = ScopedStore::open_private(&f.0, alias).unwrap();
    legacy.confirm_observed_empty(alias, StoreSection::Fees, 1_100).unwrap();
    drop(legacy);
    let mut legacy_prefs = ScopedPreferences::open_private(&f.0, alias).unwrap();
    legacy_prefs.merge_verified_profile(&scope, &ObservedProfile {
        student_name: "Legacy cached student".into(),
        ..Default::default()
    }, 1_100).unwrap();
    legacy_prefs.merge_verified_cgpa(&scope, 8.11, 1_100).unwrap();
    drop(legacy_prefs);

    let now = Instant::now();
    let mut s = OfflineSession::new();
    assert!(cu_portal::receipt_text::confirmed_status(&mut s, &f.0, now, 60_000).is_err());
    let n = s.request(now).unwrap();
    s.accept_verified_unlock(n, &f.0, now).unwrap();
    let summary = cu_portal::receipt_text::confirmed_status(&mut s, &f.0, now, 60_000).unwrap();
    assert!(summary.contains("Attendance: 1 row confirmed"));
    assert!(summary.contains("Fees: no confirmed save"));
    assert!(summary.contains("Profile: no confirmed save"));
    assert!(!summary.contains("Official cumulative GPA:"));
    assert!(!summary.contains("Synthetic Software"));
    assert!(!summary.contains("SYN123"));
    assert!(!summary.contains("0/8"));

    let mut official = ScopedStore::open_cuims_private(&f.0, alias).unwrap();
    official.merge_cuims_profile(&scope, &ObservedProfile {
        student_name: "Reviewed student label".into(),
        section: "Reviewed section label".into(),
        ..Default::default()
    }, 1_000).unwrap();
    official.merge_cuims_cgpa(&scope, 9.47, 1_000).unwrap();
    drop(official);
    let summary = cu_portal::receipt_text::confirmed_status(&mut s, &f.0, now, 60_000).unwrap();
    assert!(summary.contains("Profile: 2 observed fields"));
    assert!(summary.contains("Official cumulative GPA: confirmed within the last minute; value omitted"));
    for private in ["SYN123", "Synthetic Software", "0/8", "Legacy cached student", "Reviewed student label", "Reviewed section label", "8.11", "9.47"] {
        assert!(!summary.contains(private));
    }
    s.lock();
    assert!(cu_portal::receipt_text::confirmed_status(&mut s, &f.0, now, 60_000).is_err());
}
