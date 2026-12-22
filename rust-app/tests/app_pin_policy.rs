#![cfg(unix)]
//! Independent app-local PIN lifecycle tests. All account/PIN inputs synthetic.
use cu_portal::account_alias::bind_confirmed;
use cu_portal::app_pin::{AppPinStore, Attempt, PinError, PinPolicy, PlatformProof};
use std::{
    fs::{self, DirBuilder, Permissions},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(1);
struct Fixture(PathBuf);
impl Fixture {
    fn new(uid: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "cu-local-pin-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        DirBuilder::new().mode(0o700).create(&p).unwrap();
        bind_confirmed(&p, uid).unwrap();
        Self(p)
    }
    fn open(&self) -> AppPinStore {
        AppPinStore::open_after_system_verification(&self.0).unwrap()
    }
    fn db(&self) -> PathBuf {
        self.0.join("cu-app-pin-v1/policy.sqlite")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn enroll(s: &AppPinStore) {
    let (mut a, mut b) = (*b"2580", *b"2580");
    s.enroll(&mut a, &mut b).unwrap();
    assert_eq!((a, b), ([0; 4], [0; 4]));
}

#[test]
fn setup_requires_explicit_choice_and_slot_can_never_be_silently_disarmed() {
    let f = Fixture::new("QAPIN101");
    let s = f.open();
    assert_eq!(s.policy(), Ok(PinPolicy::SetupRequired));
    assert!(!s
        .policy()
        .unwrap()
        .admits_platform(PlatformProof::SystemCredential));
    assert!(!f.db().exists());
    s.explicitly_skip_initial_setup().unwrap();
    assert_eq!(f.open().policy(), Ok(PinPolicy::SystemOnly));
    assert!(s
        .policy()
        .unwrap()
        .admits_platform(PlatformProof::SystemCredential));
    enroll(&s);
    assert_eq!(
        s.explicitly_skip_initial_setup(),
        Err(PinError::AlreadyConfigured)
    );
    let p = s.policy().unwrap();
    assert!(!p.admits_platform(PlatformProof::SystemCredential));
    assert!(!p.admits_platform(PlatformProof::VerifiedStrongBiometric));
    fs::remove_file(f.db()).unwrap(); // Synthetic damaged state in a disposable fixture only.
    assert_eq!(f.open().policy(), Err(PinError::Unavailable));
    assert_eq!(
        s.explicitly_skip_initial_setup(),
        Err(PinError::Unavailable)
    );
}

#[test]
fn pin_lifecycle_restarts_and_reaches_non_destructive_lockout() {
    let f = Fixture::new("QAPIN102");
    enroll(&f.open());
    let protector = f.0.join("untouched-synthetic-academic-record");
    fs::write(&protector, b"do not remove").unwrap();
    for n in 1..=4 {
        let mut wrong = *b"7777";
        assert_eq!(
            f.open().verify(&mut wrong),
            Ok(Attempt::Wrong {
                remaining: 5 - n,
                warn: n >= 3
            })
        );
        assert_eq!(wrong, [0; 4]);
    }
    let mut wrong = *b"7777";
    assert_eq!(f.open().verify(&mut wrong), Ok(Attempt::LockedOut));
    let reopened = f.open();
    assert_eq!(reopened.policy(), Ok(PinPolicy::LockedOut));
    assert!(!reopened
        .policy()
        .unwrap()
        .admits_platform(PlatformProof::VerifiedStrongBiometric));
    let mut correct = *b"2580";
    assert_eq!(reopened.verify(&mut correct), Ok(Attempt::LockedOut));
    assert_eq!(correct, [0; 4]);
    assert_eq!(
        reopened.disarm(&mut (*b"2580").clone()),
        Ok(Attempt::LockedOut)
    );
    assert_eq!(fs::read(protector).unwrap(), b"do not remove");
}

#[test]
fn biometric_alternative_is_explicit_and_current_pin_keeps_its_authority() {
    let f = Fixture::new("QAPIN103");
    let s = f.open();
    enroll(&s);
    assert_eq!(
        s.set_strong_biometric_alternative(&mut (*b"7777").clone(), true),
        Ok(Attempt::Wrong {
            remaining: 4,
            warn: false
        })
    );
    assert!(!s
        .policy()
        .unwrap()
        .admits_platform(PlatformProof::VerifiedStrongBiometric));
    assert_eq!(
        s.set_strong_biometric_alternative(&mut (*b"2580").clone(), true),
        Ok(Attempt::Verified)
    );
    assert!(!s
        .policy()
        .unwrap()
        .admits_platform(PlatformProof::SystemCredential));
    assert!(s
        .policy()
        .unwrap()
        .admits_platform(PlatformProof::VerifiedStrongBiometric));
    let mut authorized_old = *b"2580";
    let mut next = *b"823132";
    let mut repeated = next;
    assert_eq!(
        s.change(&mut authorized_old, &mut next, &mut repeated),
        Ok(Attempt::Verified)
    );
    assert_eq!((authorized_old, next, repeated), ([0; 4], [0; 6], [0; 6]));
    assert!(!s
        .policy()
        .unwrap()
        .admits_platform(PlatformProof::VerifiedStrongBiometric));
    assert_eq!(
        s.verify(&mut (*b"2580").clone()),
        Ok(Attempt::Wrong {
            remaining: 4,
            warn: false
        })
    );
    assert_eq!(s.disarm(&mut (*b"823132").clone()), Ok(Attempt::Verified));
    assert_eq!(f.open().policy(), Ok(PinPolicy::SystemOnly));
}

#[test]
fn invalid_setup_and_foreign_policy_fail_closed() {
    let f = Fixture::new("QAPIN104");
    let s = f.open();
    let mut a = *b"12A4";
    let mut b = *b"1234";
    assert_eq!(s.enroll(&mut a, &mut b), Err(PinError::InvalidNewPin));
    assert_eq!((a, b), ([0; 4], [0; 4]));
    assert!(!f.db().exists());
    enroll(&s);
    let other = Fixture::new("QAPIN105");
    other.open().explicitly_skip_initial_setup().unwrap();
    fs::copy(f.db(), other.db()).unwrap(); // Corrupt synthetic fixture, not an authorized legacy import.
    assert_eq!(other.open().policy(), Err(PinError::DifferentAccount));
    fs::set_permissions(f.db(), Permissions::from_mode(0o644)).unwrap();
    assert_eq!(s.policy(), Err(PinError::Unavailable));
}

#[test]
fn stored_records_hold_distinct_salts_and_only_verifiers() {
    let a = Fixture::new("QAPIN106");
    let b = Fixture::new("QAPIN107");
    enroll(&a.open());
    enroll(&b.open());
    fn envelope(f: &Fixture) -> (Vec<u8>, Vec<u8>) {
        let db = rusqlite::Connection::open_with_flags(
            f.db(),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        db.query_row(
            "SELECT salt,verifier FROM pin_policy WHERE slot=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    }
    let ((sa, ha), (sb, hb)) = (envelope(&a), envelope(&b));
    assert_eq!((sa.len(), ha.len(), sb.len(), hb.len()), (16, 32, 16, 32));
    assert_ne!(sa, sb);
    assert_ne!(ha, hb);
}
