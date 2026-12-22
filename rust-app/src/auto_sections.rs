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
        if now >= s.until
            || !s.shown
            || epoch != s.last_epoch
            || s.origin != origin
            || s.batches.is_empty()
        {
            return Err(Error::Stale);
        }
        let current = confirmed_visible_identity(origin, identity).map_err(|_| Error::Stale)?;
        let uid = s.uid.take().ok_or(Error::Stale)?;
        if uid != current {
            return Err(Error::Stale);
        }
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
