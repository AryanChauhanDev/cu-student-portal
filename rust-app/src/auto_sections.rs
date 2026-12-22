//! Explicit foreground batch of section observations. This is not a network
//! crawler: the Android host performs only allowlisted, already visible academic
//! GET navigation; credentials and human sign-in challenges remain in CUIMS.
//! Merely checking or staging sections cannot bind, save or clear an account.
use crate::{
    section_review::{prepared, save_batch, Batch, Error, Receipt},
    sync::{
        wire::{confirmed_visible_identity, observed_link, seal_official_capture, WireError},
        OfficialOrigin, Section,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::{Duration, Instant},
};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum AutoRead {
    Ready = 0,
    Unavailable = 1,
    Retry = 2,
    NeedLink = 3,
    HumanStep = 4,
    WrongAccount = 5,
}
#[derive(Debug, Clone, Copy)]
pub struct Group {
    pub section: Section,
    pub rows: usize,
    pub withheld: usize,
    pub has_cgpa: bool,
    pub collected: bool,
}
pub struct BatchReceipt {
    pub groups: Vec<(Section, Option<Receipt>)>,
}
struct State {
    origin: String,
    uid: Option<String>,
    until: Instant,
    visited: BTreeSet<Section>,
    batches: BTreeMap<Section, Batch>,
    last_epoch: u64,
    last: Option<Section>,
    shown: bool,
}
impl State {
    fn matching_ready_identity(
        &self,
        identity: &str,
        origin: &str,
        epoch: u64,
        now: Instant,
    ) -> Option<String> {
        if now >= self.until || !self.shown || epoch != self.last_epoch
            || self.origin != origin || self.batches.is_empty()
        {
            return None;
        }
        let current = confirmed_visible_identity(origin, identity).ok()?;
        (self.uid.as_deref() == Some(current.as_str())).then_some(current)
    }
}

#[derive(Default)]
pub struct AutoSections {
    state: Option<State>,
}
impl AutoSections {
    pub fn end(&mut self) {
        self.state = None
    }
    pub fn begin(&mut self, origin: &str, now: Instant) -> bool {
        self.end();
        if OfficialOrigin::parse(origin).is_none() {
            return false;
        };
        let Some(until) = now.checked_add(Duration::from_secs(300)) else {
            return false;
        };
        self.state = Some(State {
            origin: origin.into(),
            uid: None,
            until,
            visited: Default::default(),
            batches: Default::default(),
            last_epoch: 0,
            last: None,
            shown: false,
        });
        true
    }
    /// One-shot automatic preview starts only after a fresh verified official
    /// identity. This read-only check never binds a new account or opens its
    /// academic store; a final confirmed write is still independently guarded.
    pub(crate) fn begin_after_identity(
        &mut self,
        origin: &str,
        wire: &str,
        root: &Path,
        epoch: u64,
        now: Instant,
    ) -> bool {
        self.end();
        let Ok(uid) = confirmed_visible_identity(origin, wire) else {
            return false;
        };
        if epoch == 0 {
            return false;
        }
        match crate::account_alias::bound_after_system_unlock(root) {
            Ok(None) => {}
            Ok(Some(alias))
                if crate::account_alias::existing_binding(root, &uid)
                    .is_ok_and(|found| found == Some(alias)) => {}
            _ => return false,
        }
        if !self.begin(origin, now) {
            return false;
        }
        let Some(state) = self.state.as_mut() else {
            return false;
        };
        state.uid = Some(uid);
        state.last_epoch = epoch;
        true
    }

    fn current(&mut self, origin: &str, epoch: u64, now: Instant) -> Option<&mut State> {
        if !self.state.as_ref().is_some_and(|s| {
            origin == s.origin && now < s.until && epoch > 0 && epoch >= s.last_epoch
        }) {
            self.end();
            return None;
        };
        self.state.as_mut()
    }
    fn same_or_set(s: &mut State, uid: &str) -> bool {
        match &s.uid {
            None => {
                s.uid = Some(uid.into());
                true
            }
            Some(existing) => existing == uid,
        }
    }
    pub fn stage(
        &mut self,
        section: Section,
        raw: &str,
        origin: &str,
        epoch: u64,
        now: Instant,
    ) -> AutoRead {
        let Some(s) = self.current(origin, epoch, now) else {
            return AutoRead::WrongAccount;
        };
        let i = Section::ALL
            .iter()
            .position(|x| *x == section)
            .unwrap_or(99);
        if s.shown
            || s.last.is_some_and(|p| p != section && i != s.visited.len())
            || s.last.is_none() && i != 0
        {
            self.end();
            return AutoRead::WrongAccount;
        }
        s.last = Some(section);
        s.last_epoch = epoch;
        s.visited.insert(section);
        if s.batches.contains_key(&section) {
            self.end();
            return AutoRead::WrongAccount;
        }
        let seal = match seal_official_capture(section, origin, raw) {
            Ok(v) => v,
            Err(WireError::SignInRequired) => {
                self.end();
                return AutoRead::HumanStep;
            }
            Err(WireError::WrongAccount | WireError::WrongOrigin) => {
                self.end();
                return AutoRead::WrongAccount;
            }
            Err(WireError::WrongSection) => return AutoRead::NeedLink,
            Err(WireError::Unavailable) => return AutoRead::Retry,
            Err(_) => return AutoRead::Unavailable,
        };
        if !Self::same_or_set(s, seal.observed_uid()) {
            self.end();
            return AutoRead::WrongAccount;
        }
        match prepared(&seal, section) {
            Ok(b) => {
                s.batches.insert(section, b);
                AutoRead::Ready
            }
            Err(_) => AutoRead::Unavailable,
        }
    }
    pub fn link(
        &mut self,
        section: Section,
        raw: &str,
        origin: &str,
        path: &str,
        epoch: u64,
        now: Instant,
    ) -> Option<String> {
        let s = self.current(origin, epoch, now)?;
        if s.last != Some(section)
            || s.shown
            || s.last_epoch != epoch
            || s.batches.contains_key(&section)
            || !path.starts_with('/')
            || path.starts_with("//")
            || path.len() > 1024
        {
            return None;
        };
        let (uid, route) = match observed_link(section, origin, raw) {
            Ok(v) => v,
            Err(WireError::SignInRequired | WireError::WrongAccount | WireError::WrongOrigin) => {
                self.end();
                return None;
            }
            Err(_) => return None,
        };
        if !Self::same_or_set(s, &uid) {
            self.end();
            return None;
        };
        (route != path).then_some(route)
    }
    pub fn summary(&mut self, now: Instant) -> Result<Vec<Group>, Error> {
        let s = self.state.as_mut().ok_or(Error::Stale)?;
        if now >= s.until || s.visited.len() != Section::ALL.len() {
            return Err(Error::Stale);
        }
        s.shown = true;
        Ok(Section::ALL
            .into_iter()
            .map(|section| {
                let b = s.batches.get(&section);
                Group {
                    section,
                    rows: b.map_or(0, |b| b.rows.len()),
                    withheld: b.map_or(0, |b| b.withheld),
                    has_cgpa: b.is_some_and(|b| b.cgpa.is_some()),
                    collected: b.is_some(),
                }
            })
            .collect())
    }
    /// A read-only preflight before Android consumes the user's one-shot
    /// permission. The actual write must still check the same conditions.
    pub(crate) fn can_confirm_identity(
        &self,
        identity: &str,
        origin: &str,
        epoch: u64,
        now: Instant,
    ) -> bool {
        self.state.as_ref().is_some_and(|s| {
            s.matching_ready_identity(identity, origin, epoch, now).is_some()
        })
    }

    pub fn confirm(
        &mut self,
        identity: &str,
        origin: &str,
        epoch: u64,
        root: &Path,
        at: i64,
        now: Instant,
    ) -> Result<BatchReceipt, Error> {
        let mut s = self.state.take().ok_or(Error::Stale)?;
        let current = s
            .matching_ready_identity(identity, origin, epoch, now)
            .ok_or(Error::Stale)?;
        let uid = s.uid.take().ok_or(Error::Stale)?;
        if at <= 0 || !root.is_absolute() || !root.is_dir() {
            return Err(Error::NotSaved);
        }
        let groups = Section::ALL
            .into_iter()
            .map(|sec| {
                (
                    sec,
                    s.batches
                        .remove(&sec)
                        .and_then(|batch| save_batch(batch, &uid, &current, root, at).ok()),
                )
            })
            .collect();
        Ok(BatchReceipt { groups })
    }
}

#[cfg(all(test, unix))]
mod handoff_tests {
    use super::*;
    use serde_json::json;
    use std::{os::unix::fs::DirBuilderExt, path::PathBuf};

    const ORIGIN: &str = "https://students.cuchd.in";
    const OWNER: &str = "QAPORTAL771";
    const OTHER: &str = "QAPORTAL772";

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static ID: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "cu-auto-handoff-{}-{}",
                std::process::id(),
                ID.fetch_add(1, Ordering::Relaxed),
            ));
            std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn identity(uid: &str) -> String {
        json!({"ok":true, "origin":ORIGIN, "studentUid":uid}).to_string()
    }
    fn profile(uid: &str) -> String {
        json!({"ok":true,"origin":ORIGIN,"studentUid":uid,"section":"profile",
            "selectedSemester":null,"officialCgpa":null,
            "profile":[["Student Name","Synthetic Student"]],
            "tables":[],"truncated":false,"rejectedRows":0}).to_string()
    }

    #[test]
    fn post_login_auto_handoff_is_read_only_and_pins_student_and_epoch() {
        let f = Fixture::new();
        let now = Instant::now();
        let mut flow = AutoSections::default();
        let android_wire = serde_json::to_string(&identity(OWNER)).unwrap();
        assert!(flow.begin_after_identity(ORIGIN, &android_wire, &f.0, 9, now));
        assert!(std::fs::read_dir(&f.0).unwrap().next().is_none());
        assert_eq!(flow.stage(Section::Profile, &profile(OWNER), ORIGIN, 8, now), AutoRead::WrongAccount);
        assert!(!flow.begin_after_identity(ORIGIN, &android_wire, &f.0, 0, now));

        assert!(flow.begin_after_identity(ORIGIN, &android_wire, &f.0, 9, now));
        assert_eq!(flow.stage(Section::Profile, &profile(OTHER), ORIGIN, 9, now), AutoRead::WrongAccount);
        assert!(flow.summary(now).is_err());

        assert!(flow.begin_after_identity(ORIGIN, &android_wire, &f.0, 9, now));
        assert_eq!(flow.stage(Section::Profile, &profile(OWNER), ORIGIN, 9, now), AutoRead::Ready);
        assert!(std::fs::read_dir(&f.0).unwrap().next().is_none());
    }

    #[test]
    fn final_preflight_is_read_only_and_checks_current_account_before_single_commit() {
        let f = Fixture::new();
        let now = Instant::now();
        let mut flow = AutoSections::default();
        let epoch = 9;
        assert!(flow.begin_after_identity(ORIGIN, &identity(OWNER), &f.0, epoch, now));
        assert!(!flow.can_confirm_identity(&identity(OWNER), ORIGIN, epoch, now));
        assert_eq!(flow.stage(Section::Profile, &profile(OWNER), ORIGIN, epoch, now), AutoRead::Ready);
        for section in Section::ALL.into_iter().skip(1) {
            assert_eq!(flow.stage(section, r#"{"ok":false,"error":"wrong_section"}"#, ORIGIN, epoch, now),
                       AutoRead::NeedLink);
        }
        assert!(flow.summary(now).is_ok());
        assert!(!flow.can_confirm_identity(&identity(OWNER), ORIGIN, epoch - 1, now));
        assert!(!flow.can_confirm_identity(&identity(OTHER), ORIGIN, epoch, now));
        assert!(!flow.can_confirm_identity(r#"{"ok":false,"error":"sign_in"}"#, ORIGIN, epoch, now));
        assert!(!flow.can_confirm_identity(r#"{"ok":false,"error":"missing_student_uid"}"#, ORIGIN, epoch, now));
        assert!(flow.can_confirm_identity(&identity(OWNER), ORIGIN, epoch, now));
        assert!(std::fs::read_dir(&f.0).unwrap().next().is_none());
        assert!(flow.confirm(&identity(OWNER), ORIGIN, epoch, &f.0, 99, now).is_ok());
        assert!(!flow.can_confirm_identity(&identity(OWNER), ORIGIN, epoch, now));
        assert!(flow.confirm(&identity(OWNER), ORIGIN, epoch, &f.0, 100, now).is_err());
    }

    #[test]
    fn post_login_auto_handoff_denies_foreign_malformed_and_signed_out_documents() {
        let f = Fixture::new();
        let now = Instant::now();
        let binding = crate::account_alias::bind_confirmed(&f.0, OWNER).unwrap();
        let dir = f.0.join("cu-account-alias-v1");
        let database = std::fs::read(dir.join("aliases.sqlite")).unwrap();
        let lock = std::fs::read(dir.join("registry.lock")).unwrap();
        let mut flow = AutoSections::default();
        assert!(flow.begin_after_identity(ORIGIN, &identity(OWNER), &f.0, 1, now));
        for denied in [
            identity(OTHER),
            identity(OWNER).replace(ORIGIN, "https://uims.cuchd.in"),
            json!({"ok":false,"error":"sign_in"}).to_string(),
            json!({"ok":false,"error":"missing_student_uid"}).to_string(),
            json!({"ok":false,"error":"ambiguous_student_uid"}).to_string(),
            "{}".into(),
        ] {
            assert!(!flow.begin_after_identity(ORIGIN, &denied, &f.0, 1, now));
            assert_eq!(flow.stage(Section::Profile, &profile(OWNER), ORIGIN, 1, now), AutoRead::WrongAccount);
        }
        assert_eq!(crate::account_alias::existing_binding(&f.0, OWNER).unwrap(), Some(binding));
        assert_eq!(std::fs::read(dir.join("aliases.sqlite")).unwrap(), database);
        assert_eq!(std::fs::read(dir.join("registry.lock")).unwrap(), lock);
        assert_eq!(std::fs::read_dir(&f.0).unwrap().count(), 1);
    }
}
