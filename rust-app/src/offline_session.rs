//! Ephemeral, one-use unlock challenge and account-bound offline read lease.
//! A platform callback verifies the Android system credential or biometric.
//! There is no web page, query parameter, cookie or developer setting that
//! can grant that capability. Until explicit unlock nothing here opens a DB.
use crate::{
    account_alias::bound_after_system_unlock,
    account_view::{read_current, read_current_with_settings},
    app_pin::{AppPinStore, Attempt, PinPolicy, PlatformProof},
    sync::StudentScope,
};
use cu_store::{ScopedPreferences, ScopedStore};
use cu_ui_model::{AccountScreens, Route, SecuritySettings, Shell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use zeroize::Zeroize;

const PROMPT_WINDOW: Duration = Duration::from_secs(120);
const MAX_LEASE: Duration = Duration::from_secs(60);
const PIN_WINDOW: Duration = Duration::from_secs(60);
fn revisions() -> &'static Mutex<BTreeMap<PathBuf, u64>> {
    static STATE: OnceLock<Mutex<BTreeMap<PathBuf, u64>>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(BTreeMap::new()))
}
fn security_revision(root: &Path) -> u64 {
    revisions()
        .lock()
        .map_or(u64::MAX, |all| all.get(root).copied().unwrap_or(1))
}
fn changed_policy(root: &Path) {
    if let Ok(mut all) = revisions().lock() {
        let revision = all.entry(root.to_path_buf()).or_insert(1);
        *revision = revision.saturating_add(1);
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfflineError {
    Locked,
    StaleChallenge,
    NoConfirmedAccount,
    StorageUnavailable,
    InvalidRoute,
    PinSetupRequired,
    PinRequired,
    PinLockedOut,
}
struct Lease {
    root: PathBuf,
    alias: [u8; 16],
    epoch: u64,
    until: Instant,
    approval: Approval,
    revision: u64,
    purpose: UnlockPurpose,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum UnlockPurpose {
    Offline,
    Portal,
}
#[derive(Clone, Copy)]
enum Approval {
    Platform(PlatformProof),
    Pin,
}
#[derive(Clone)]
struct PinPhase {
    root: PathBuf,
    alias: [u8; 16],
    challenge: u64,
    deadline: Instant,
    revision: u64,
    purpose: UnlockPurpose,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PinStage {
    SetupRequired,
    Required { length: u8, remaining: u8 },
    LockedOut,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PinOperation {
    Enroll,
    Change,
    Disarm,
    BiometricOn,
    BiometricOff,
}
#[derive(Clone, Copy)]
struct SettingsAction {
    token: u64,
    epoch: u64,
    operation: PinOperation,
}
#[derive(Default)]
pub struct OfflineSession {
    pending: Option<(u64, Instant, UnlockPurpose)>,
    lease: Option<Lease>,
    pin: Option<PinPhase>,
    settings: Option<SettingsAction>,
}
pub(crate) fn next_nonce() -> Option<u64> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut n = NEXT.load(Ordering::Relaxed);
    loop {
        let next = n.checked_add(1)?;
        if n > i64::MAX as u64 {
            return None;
        }
        match NEXT.compare_exchange_weak(n, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return Some(n),
            Err(v) => n = v,
        }
    }
}
fn route_for(path: &str) -> Option<Route> {
    let r = cu_ui_model::destination(path)?.route();
    matches!(
        r,
        Route::Home
            | Route::Module(_)
            | Route::Sync
            | Route::AutoSync
            | Route::Subjects
            | Route::Subject(_)
            | Route::Timetable
            | Route::Marks
            | Route::Result
            | Route::Prediction
            | Route::IdCard
            | Route::Settings
            | Route::More
    )
    .then_some(r)
}
impl OfflineSession {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn lock(&mut self) {
        self.lease = None;
        self.pending = None;
        self.pin = None;
        self.settings = None;
    }
    pub fn request(&mut self, now: Instant) -> Option<u64> {
        self.request_for(now, UnlockPurpose::Offline)
    }
    pub(crate) fn request_portal(&mut self, now: Instant) -> Option<u64> {
        self.request_for(now, UnlockPurpose::Portal)
    }
    fn request_for(&mut self, now: Instant, purpose: UnlockPurpose) -> Option<u64> {
        self.lock();
        let n = next_nonce()?;
        self.pending = Some((n, now.checked_add(PROMPT_WINDOW)?, purpose));
        Some(n)
    }
    /// Android calls this only following its successful local credential prompt
    /// for this exact challenge, and rechecks foreground/device admission first.
    pub fn accept_verified_unlock(
        &mut self,
        challenge: u64,
        root: &Path,
        now: Instant,
    ) -> Result<(), OfflineError> {
        self.accept_platform(challenge, root, now, PlatformProof::SystemCredential)
    }

    /// Only an independently typed, verified strong biometric result may set
    /// this proof kind. Ambiguous/native device-credential results are ordinary.
    pub(crate) fn accept_platform(
        &mut self,
        challenge: u64,
        root: &Path,
        now: Instant,
        proof: PlatformProof,
    ) -> Result<(), OfflineError> {
        let pending = self.pending.take();
        self.lock();
        let (request, expires, purpose) = pending.ok_or(OfflineError::StaleChallenge)?;
        if request != challenge || now >= expires {
            return Err(OfflineError::StaleChallenge);
        }
        let alias = bound_after_system_unlock(root)
            .map_err(|_| OfflineError::StorageUnavailable)?
            .ok_or(OfflineError::NoConfirmedAccount)?;
        let state = Self::store(root, alias)?
            .policy()
            .map_err(|_| OfflineError::StorageUnavailable)?;
        if state.admits_platform(proof) {
            return self.grant(
                root,
                alias,
                challenge,
                now,
                Approval::Platform(proof),
                purpose,
            );
        }
        self.pin = Some(PinPhase {
            root: root.to_path_buf(),
            alias,
            challenge,
            deadline: now
                .checked_add(PIN_WINDOW)
                .ok_or(OfflineError::Locked)?
                .min(expires),
            revision: security_revision(root),
            purpose,
        });
        Err(match state {
            PinPolicy::SetupRequired => OfflineError::PinSetupRequired,
            PinPolicy::Required { .. } => OfflineError::PinRequired,
            PinPolicy::LockedOut => OfflineError::PinLockedOut,
            PinPolicy::SystemOnly => OfflineError::Locked,
        })
    }
    fn store(root: &Path, alias: [u8; 16]) -> Result<AppPinStore, OfflineError> {
        let store = AppPinStore::open_after_system_verification(root)
            .map_err(|_| OfflineError::StorageUnavailable)?;
        if !store.matches_binding(alias) {
            return Err(OfflineError::Locked);
        }
        Ok(store)
    }
    fn grant(
        &mut self,
        root: &Path,
        alias: [u8; 16],
        epoch: u64,
        now: Instant,
        approval: Approval,
        purpose: UnlockPurpose,
    ) -> Result<(), OfflineError> {
        self.lock();
        let revision = security_revision(root);
        if revision == u64::MAX {
            return Err(OfflineError::Locked);
        }
        // Opening academic content is deferred until app-PIN policy is satisfied.
        if purpose == UnlockPurpose::Offline {
            ScopedStore::open_existing_read_only(root, alias)
                .map_err(|_| OfflineError::NoConfirmedAccount)?;
        }
        self.lease = Some(Lease {
            root: root.to_path_buf(),
            alias,
            epoch,
            approval,
            revision,
            purpose,
            until: now.checked_add(MAX_LEASE).ok_or(OfflineError::Locked)?,
        });
        Ok(())
    }
    fn pin_scope(
        &mut self,
        root: &Path,
        challenge: u64,
        now: Instant,
    ) -> Result<(PinPhase, AppPinStore), OfflineError> {
        let Some(phase) = self.pin.clone() else {
            return Err(OfflineError::StaleChallenge);
        };
        if root != phase.root
            || challenge != phase.challenge
            || now >= phase.deadline
            || phase.revision != security_revision(root)
        {
            self.lock();
            return Err(OfflineError::StaleChallenge);
        }
        match Self::store(root, phase.alias) {
            Ok(store) => Ok((phase, store)),
            Err(e) => {
                self.lock();
                Err(e)
            }
        }
    }
    pub fn pin_stage(
        &mut self,
        root: &Path,
        challenge: u64,
        now: Instant,
    ) -> Result<PinStage, OfflineError> {
        let (_, store) = self.pin_scope(root, challenge, now)?;
        match store.policy() {
            Ok(PinPolicy::SetupRequired) => Ok(PinStage::SetupRequired),
            Ok(PinPolicy::Required {
                length, remaining, ..
            }) => Ok(PinStage::Required { length, remaining }),
            Ok(PinPolicy::LockedOut) => Ok(PinStage::LockedOut),
            _ => {
                self.lock();
                Err(OfflineError::StorageUnavailable)
            }
        }
    }
    pub fn pin_remaining_millis(&mut self, root: &Path, challenge: u64, now: Instant) -> u64 {
        self.pin_scope(root, challenge, now)
            .ok()
            .map_or(0, |(p, _)| {
                p.deadline.saturating_duration_since(now).as_millis() as u64
            })
    }
    pub fn skip_pin_setup(
        &mut self,
        root: &Path,
        challenge: u64,
        now: Instant,
    ) -> Result<(), OfflineError> {
        let (phase, store) = self.pin_scope(root, challenge, now)?;
        self.lock();
        store
            .explicitly_skip_initial_setup()
            .map_err(|_| OfflineError::StorageUnavailable)?;
        changed_policy(root);
        self.grant(
            root,
            phase.alias,
            challenge,
            now,
            Approval::Platform(PlatformProof::SystemCredential),
            phase.purpose,
        )
    }
    pub fn enroll_initial_pin(
        &mut self,
        root: &Path,
        challenge: u64,
        now: Instant,
        pin: &mut [u8],
        repeated: &mut [u8],
    ) -> Result<(), OfflineError> {
        let result = (|| {
            let (phase, store) = self.pin_scope(root, challenge, now)?;
            if store
                .policy()
                .map_err(|_| OfflineError::StorageUnavailable)?
                != PinPolicy::SetupRequired
            {
                self.lock();
                return Err(OfflineError::Locked);
            }
            self.lock();
            store
                .enroll(pin, repeated)
                .map_err(|_| OfflineError::StorageUnavailable)?;
            changed_policy(root);
            self.grant(
                root,
                phase.alias,
                challenge,
                now,
                Approval::Pin,
                phase.purpose,
            )
        })();
        pin.zeroize();
        repeated.zeroize();
        result
    }
    pub fn submit_pin(
        &mut self,
        root: &Path,
        challenge: u64,
        now: Instant,
        pin: &mut [u8],
    ) -> Result<Attempt, OfflineError> {
        let result = (|| {
            let (phase, store) = self.pin_scope(root, challenge, now)?;
            let attempt = store
                .verify(pin)
                .map_err(|_| OfflineError::StorageUnavailable)?;
            match attempt {
                Attempt::Verified => self.grant(
                    root,
                    phase.alias,
                    challenge,
                    now,
                    Approval::Pin,
                    phase.purpose,
                )?,
                Attempt::LockedOut => {
                    changed_policy(root);
                    self.lock();
                }
                Attempt::NotEnrolled => self.lock(),
                Attempt::Wrong { .. } => {}
            }
            Ok(attempt)
        })();
        pin.zeroize();
        result
    }
    pub(crate) fn request_pin_setting(
        &mut self,
        root: &Path,
        now: Instant,
        operation: PinOperation,
    ) -> Result<u64, OfflineError> {
        let (alias, epoch) = self.authorized_action(root, now)?;
        let state = Self::store(root, alias)?
            .policy()
            .map_err(|_| OfflineError::StorageUnavailable)?;
        let allowed = matches!(
            (operation, state),
            (PinOperation::Enroll, PinPolicy::SystemOnly)
                | (
                    PinOperation::Change
                        | PinOperation::Disarm
                        | PinOperation::BiometricOn
                        | PinOperation::BiometricOff,
                    PinPolicy::Required { .. }
                )
        );
        if !allowed {
            return Err(OfflineError::Locked);
        }
        let token = next_nonce().ok_or(OfflineError::Locked)?;
        self.settings = Some(SettingsAction {
            token,
            epoch,
            operation,
        });
        Ok(token)
    }
    pub(crate) fn apply_pin_setting(
        &mut self,
        root: &Path,
        token: u64,
        now: Instant,
        current: &mut [u8],
        proposed: &mut [u8],
        repeated: &mut [u8],
    ) -> Result<Attempt, OfflineError> {
        let result = (|| {
            let ticket = self.settings.take().ok_or(OfflineError::StaleChallenge)?;
            let (alias, epoch) = self.authorized_action(root, now)?;
            if ticket.token != token || ticket.epoch != epoch {
                return Err(OfflineError::StaleChallenge);
            }
            let s = Self::store(root, alias)?;
            let outcome = match ticket.operation {
                PinOperation::Enroll => s.enroll(proposed, repeated).map(|_| Attempt::Verified),
                PinOperation::Change => s.change(current, proposed, repeated),
                PinOperation::Disarm => s.disarm(current),
                PinOperation::BiometricOn => s.set_strong_biometric_alternative(current, true),
                PinOperation::BiometricOff => s.set_strong_biometric_alternative(current, false),
            }
            .map_err(|_| OfflineError::StorageUnavailable)?;
            if matches!(outcome, Attempt::Verified | Attempt::LockedOut) {
                changed_policy(root);
                self.lock();
            }
            Ok(outcome)
        })();
        current.zeroize();
        proposed.zeroize();
        repeated.zeroize();
        result
    }
    pub fn remaining_millis(&mut self, now: Instant) -> u64 {
        let ms = self
            .lease
            .as_ref()
            .filter(|l| l.revision == security_revision(&l.root))
            .and_then(|l| l.until.checked_duration_since(now))
            .map_or(0, |d| d.as_millis().min(60_000) as u64);
        if ms == 0 {
            self.lease = None
        };
        ms
    }
    /// Read only records belonging to the current display route, from the same
    /// registered no-backup directory. Never interpret a local view as live CUIMS.
    pub fn snapshot(
        &mut self,
        path: &str,
        root: &Path,
        now: Instant,
    ) -> Result<AccountScreens, OfflineError> {
        if self.remaining_millis(now) == 0 {
            return Err(OfflineError::Locked);
        }
        if self
            .lease
            .as_ref()
            .is_none_or(|l| l.purpose != UnlockPurpose::Offline)
        {
            return Err(OfflineError::Locked);
        }
        let route = route_for(path).ok_or(OfflineError::InvalidRoute)?;
        let alias = self.verified_binding(root, now)?;
        let Ok(store) = ScopedStore::open_existing_read_only(root, alias) else {
            self.lock();
            return Err(OfflineError::StorageUnavailable);
        };
        // These are protected landing screens only; do not project or admit
        // academic rows into the official JavaScript WebView. Its own pane
        // needs a separate foreground/portal-purpose authority.
        if route.is_portal() {
            return Ok(AccountScreens::default());
        }
        let current = StudentScope::from_local_binding(alias).ok_or(OfflineError::Locked)?;
        // This Shell is a presentation adapter for an ALREADY UNLOCKED lease.
        let mut shell = Shell::new();
        shell.set_rooted(false);
        shell.hydrate(
            SecuritySettings {
                setup_prompted: true,
                pin_enabled: true,
                ..Default::default()
            },
            true,
        );
        if !shell.unlock_verified() || !shell.go(route) {
            return Err(OfflineError::Locked);
        }
        let result = match ScopedPreferences::open_existing_read_only(root, alias) {
            Ok(Some(p)) => read_current_with_settings(&store, &p, &shell, current),
            Ok(None) => read_current(&store, &shell, current),
            Err(e) => Err(e),
        };
        let result = result.and_then(|mut view| {
            crate::account_view::add_manual_controls(&store, current, route, &mut view)?;
            Ok(view)
        });
        result.map_err(|_| {
            self.lock();
            OfflineError::StorageUnavailable
        })
    }
    /// Memory-only comparison stamp for a native user-initiated document picker.
    /// Never authorizes storage itself: all actual reads/writes recheck policy.
    #[cfg(any(target_os = "android", feature = "host-jni-qa"))]
    pub(crate) fn picker_stamp(&self, now: Instant) -> Option<(PathBuf,[u8;16],u64)> {
        let l=self.lease.as_ref()?;
        if l.purpose != UnlockPurpose::Offline || now >= l.until {return None;}
        let r=revisions().try_lock().ok()?;
        if l.revision != r.get(&l.root).copied().unwrap_or(1) {return None;}
        Some((l.root.clone(),l.alias,l.epoch))
    }
    pub(crate) fn authorized_action(
        &mut self,
        root: &Path,
        now: Instant,
    ) -> Result<([u8; 16], u64), OfflineError> {
        if self
            .lease
            .as_ref()
            .is_none_or(|l| l.purpose != UnlockPurpose::Offline)
        {
            return Err(OfflineError::Locked);
        }
        let alias = self.verified_binding(root, now)?;
        Ok((
            alias,
            self.lease.as_ref().ok_or(OfflineError::Locked)?.epoch,
        ))
    }
    /// A foreground portal may hold its own purpose-bound authorization or
    /// transfer a still-valid offline lease from the admitted Activity.
    pub(crate) fn authorized_portal_action(
        &mut self,
        root: &Path,
        now: Instant,
    ) -> Result<[u8; 16], OfflineError> {
        self.verified_binding(root, now)
    }
    /// Re-evaluate the OS-authenticated, non-sliding user/session at every
    /// private action. No caller chooses its own scope or storage namespace.
    pub(crate) fn verified_binding(
        &mut self,
        root: &Path,
        now: Instant,
    ) -> Result<[u8; 16], OfflineError> {
        if self.remaining_millis(now) == 0 {
            return Err(OfflineError::Locked);
        }
        let lease = self.lease.as_ref().ok_or(OfflineError::Locked)?;
        if root == lease.root && lease.revision == security_revision(root) {
            let alias = lease.alias;
            let active = Self::store(root, alias)
                .and_then(|store| store.policy().map_err(|_| OfflineError::StorageUnavailable));
            let allowed = matches!(
                (&active, lease.approval),
                (Ok(PinPolicy::Required { .. }), Approval::Pin)
            ) || match (&active, lease.approval) {
                (Ok(policy), Approval::Platform(proof)) => policy.admits_platform(proof),
                _ => false,
            };
            if allowed {
                return Ok(alias);
            }
        }
        self.lock();
        Err(OfflineError::Locked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account_alias::bind_confirmed;
    use cu_store::AttendanceInput;
    use std::os::unix::fs::DirBuilderExt;
    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let nonce = next_nonce().unwrap();
            let path = std::env::temp_dir().join(format!(
                "cu-pin-settings-{}-{}-{}",
                std::process::id(),
                nonce,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let mut builder = std::fs::DirBuilder::new();
            builder.mode(0o700);
            builder.create(&path).unwrap();
            let alias = bind_confirmed(&path, "QAPINSET01").unwrap();
            let mut db = ScopedStore::open_private(&path, alias).unwrap();
            db.commit_attendance(
                alias,
                &[(
                    "fixture",
                    AttendanceInput {
                        name: "Synthetic History",
                        code: "S111",
                        attended: 3,
                        total: 4,
                    },
                )],
                1000,
            )
            .unwrap();
            Self(path)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn prompt(
        s: &mut OfflineSession,
        dir: &TestDir,
        now: Instant,
        proof: PlatformProof,
    ) -> Result<(), OfflineError> {
        let challenge = s.request(now).unwrap();
        s.accept_platform(challenge, &dir.0, now, proof)
    }
    #[test]
    fn settings_are_lease_and_nonce_bound_and_revoke_peer_leases_on_policy_change() {
        let dir = TestDir::new();
        let now = Instant::now();
        AppPinStore::open_after_system_verification(&dir.0)
            .unwrap()
            .explicitly_skip_initial_setup()
            .unwrap();
        let (mut first, mut peer) = (OfflineSession::new(), OfflineSession::new());
        assert!(first
            .request_pin_setting(&dir.0, now, PinOperation::Enroll)
            .is_err());
        prompt(&mut first, &dir, now, PlatformProof::SystemCredential).unwrap();
        prompt(&mut peer, &dir, now, PlatformProof::SystemCredential).unwrap();
        let ticket = first
            .request_pin_setting(&dir.0, now, PinOperation::Enroll)
            .unwrap();
        let mut p = *b"2580";
        let mut r = p;
        assert!(peer
            .apply_pin_setting(&dir.0, ticket, now, &mut [], &mut p, &mut r)
            .is_err());
        assert_eq!((p, r), ([0; 4], [0; 4]));
        let mut p = *b"2580";
        let mut r = p;
        assert_eq!(
            first.apply_pin_setting(&dir.0, ticket, now, &mut [], &mut p, &mut r),
            Ok(Attempt::Verified)
        );
        assert!(first.snapshot("home", &dir.0, now).is_err());
        assert!(peer.snapshot("home", &dir.0, now).is_err());
        assert_eq!(
            prompt(&mut peer, &dir, now, PlatformProof::SystemCredential),
            Err(OfflineError::PinRequired)
        );
    }

    #[test]
    fn only_user_enabled_strong_biometric_can_replace_app_pin_and_not_locked_out() {
        let dir = TestDir::new();
        let now = Instant::now();
        let store = AppPinStore::open_after_system_verification(&dir.0).unwrap();
        let mut p = *b"2580";
        let mut r = p;
        store.enroll(&mut p, &mut r).unwrap();
        let mut s = OfflineSession::new();
        assert_eq!(
            prompt(&mut s, &dir, now, PlatformProof::VerifiedStrongBiometric),
            Err(OfflineError::PinRequired)
        );
        let mut current = *b"2580";
        assert_eq!(
            store.set_strong_biometric_alternative(&mut current, true),
            Ok(Attempt::Verified)
        );
        assert_eq!(
            prompt(&mut s, &dir, now, PlatformProof::SystemCredential),
            Err(OfflineError::PinRequired)
        );
        prompt(&mut s, &dir, now, PlatformProof::VerifiedStrongBiometric).unwrap();
        assert!(s.snapshot("home", &dir.0, now).is_ok());
        for _ in 0..5 {
            let mut wrong = *b"1234";
            store.verify(&mut wrong).unwrap();
        }
        assert!(s.snapshot("home", &dir.0, now).is_err());
        assert_eq!(
            prompt(&mut s, &dir, now, PlatformProof::VerifiedStrongBiometric),
            Err(OfflineError::PinLockedOut)
        );
    }

    #[test]
    fn portal_only_admission_requires_local_policy_without_creating_missing_academic_db() {
        let dir = TestDir::new();
        for path in std::fs::read_dir(&dir.0).unwrap().filter_map(|p| p.ok()) {
            let name = path.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("academic-") {
                std::fs::remove_file(path.path()).unwrap();
            }
        }
        let now = Instant::now();
        let store = AppPinStore::open_after_system_verification(&dir.0).unwrap();
        let mut p = *b"2580";
        let mut r = p;
        store.enroll(&mut p, &mut r).unwrap();
        let mut s = OfflineSession::new();
        let n = s.request_portal(now).unwrap();
        assert_eq!(
            s.accept_verified_unlock(n, &dir.0, now),
            Err(OfflineError::PinRequired)
        );
        assert!(s.authorized_portal_action(&dir.0, now).is_err());
        assert!(s.snapshot("home", &dir.0, now).is_err());
        let mut pin = *b"2580";
        assert_eq!(
            s.submit_pin(&dir.0, n, now, &mut pin),
            Ok(Attempt::Verified)
        );
        assert!(s.authorized_portal_action(&dir.0, now).is_ok());
        assert!(s.authorized_action(&dir.0, now).is_err());
        assert!(s.snapshot("home", &dir.0, now).is_err());
        assert!(!std::fs::read_dir(&dir.0)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("academic-")));
        s.lock();
        assert!(s.authorized_portal_action(&dir.0, now).is_err());
    }
}
