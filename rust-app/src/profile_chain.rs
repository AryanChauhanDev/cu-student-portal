//! Foreground same-WebView evidence chain for official pages which omit UID.
//! No page data is assigned a fabricated UID. UID-less observations stay in a
//! separate pending map until a fresh GET of the original Profile proves the
//! same account. Android additionally owns live view/lease/lock/redirect guards.
use crate::{
    auto_sections::{AutoRead, BatchReceipt, Group},
    section_review::{prepare_observation, prepared, save_batch, Batch, Error},
    sync::{wire::{canonical_document_path, confirmed_visible_identity, observed_link,
        provisional_capture, provisional_link, readonly_route, seal_official_capture, WireError}, Section},
};
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}, time::{Duration, Instant}};

/// This reserved non-path value is emitted only by trusted native transport;
/// observed page routes can never produce it. Android must cancel immediately.
pub(crate) const LINK_ACCOUNT_BOUNDARY: &str = "!account-boundary";
pub(crate) enum LinkOutcome {
    Path(String),
    Unavailable,
    AccountBoundary,
}

pub(crate) struct ProfileChain {
    origin: String,
    root: PathBuf,
    uid: String,
    anchor: String,
    current_path: String,
    epoch: u64,
    until: Instant,
    alive: bool,
    next_get: Option<(Section, String)>,
    visited: BTreeSet<Section>,
    last: Option<Section>,
    positive: BTreeMap<Section, Batch>,
    pending: BTreeMap<Section, Batch>,
    returning: bool,
    returned: bool,
    shown: bool,
}
impl ProfileChain {
    pub(crate) fn begin(origin: &str, identity: &str, root: &Path, path: &str, epoch: u64, now: Instant) -> Option<Self> {
        if epoch == 0 || !root.is_absolute() || !root.is_dir() || !readonly_route(Section::Profile, path) { return None; }
        let uid = confirmed_visible_identity(origin, identity).ok()?;
        match crate::account_alias::bound_after_system_unlock(root) {
            Ok(None) => {},
            Ok(Some(alias)) if crate::account_alias::existing_binding(root, &uid).is_ok_and(|v| v == Some(alias)) => {},
            _ => return None,
        }
        Some(Self {origin:origin.into(), root:root.into(), uid, anchor:path.into(), current_path:path.into(), epoch,
            until:now.checked_add(Duration::from_secs(300))?, alive:true, next_get:None,
            visited:Default::default(),last:None, positive:Default::default(),pending:Default::default(),
            returning:false,returned:false,shown:false})
    }
    fn abort(&mut self) { self.alive=false; self.next_get=None; self.positive.clear(); self.pending.clear(); }
    fn fresh(&mut self, origin:&str, now:Instant) -> bool {
        if !self.alive || origin!=self.origin || now>=self.until { self.abort(); return false; } true
    }
    fn same_document(&mut self, origin:&str,path:&str,epoch:u64,now:Instant)->bool {
        if !self.fresh(origin,now) || !canonical_document_path(path) || self.current_path!=path || self.epoch!=epoch || epoch==0 {
            self.abort(); return false;
        } true
    }
    fn stage_document(&mut self, section:Section,origin:&str,path:&str,epoch:u64,now:Instant)->bool {
        if !self.fresh(origin,now) || self.returning || self.returned || self.shown || !canonical_document_path(path) {
            self.abort(); return false;
        }
        if let Some((expected_section,expected_path))=self.next_get.take() {
            if section!=expected_section || path!=expected_path || epoch<=self.epoch {
                self.abort(); return false;
            }
            self.current_path=path.into(); self.epoch=epoch;
            true
        } else { self.same_document(origin,path,epoch,now) }
    }
    pub(crate) fn stage(&mut self,section:Section,raw:&str,origin:&str,path:&str,epoch:u64,now:Instant)->AutoRead {
        if !self.stage_document(section,origin,path,epoch,now) {return AutoRead::WrongAccount;}
        let position=Section::ALL.iter().position(|s| *s==section).unwrap_or(usize::MAX);
        if self.last.is_some_and(|last| last!=section && position!=self.visited.len())
            || self.last.is_none() && section!=Section::Profile
            || self.positive.contains_key(&section) || self.pending.contains_key(&section) {
            self.abort(); return AutoRead::WrongAccount;
        }
        self.last=Some(section); self.visited.insert(section);
        match seal_official_capture(section,origin,raw) {
            Ok(seal)=>{
                if seal.observed_uid()!=self.uid {self.abort();return AutoRead::WrongAccount;}
                match prepared(&seal,section) {
                    Ok(batch)=>{self.positive.insert(section,batch);AutoRead::Ready},
                    Err(_)=>AutoRead::Unavailable,
                }
            },
            Err(WireError::Malformed)=>{
                // This alternate shape is never accepted by the ordinary
                // capture API. Only an exact approved section route admits it.
                match provisional_capture(section,origin,raw) {
                    Ok(provisional) if readonly_route(section,path) && provisional.identity.agrees_with(&self.uid)=>{
                        match prepare_observation(provisional.observation,section,&self.uid) {
                            Ok(batch)=>{self.pending.insert(section,batch);AutoRead::Ready},
                            Err(_)=>AutoRead::Unavailable,
                        }
                    },
                    Ok(_)=>{self.abort();AutoRead::WrongAccount},
                    Err(error)=>self.read_error(error),
                }
            },
            Err(error)=>self.read_error(error),
        }
    }
    fn read_error(&mut self,error:WireError)->AutoRead {
        match error {
            WireError::SignInRequired=>{self.abort();AutoRead::HumanStep},
            WireError::WrongAccount|WireError::WrongOrigin|WireError::Malformed|WireError::TooLarge=>{self.abort();AutoRead::WrongAccount},
            WireError::WrongSection=>AutoRead::NeedLink,
            WireError::Unavailable=>AutoRead::Retry,
        }
    }
    pub(crate) fn link(&mut self,section:Section,raw:&str,origin:&str,path:&str,epoch:u64,now:Instant)->Option<String> {
        if !self.same_document(origin,path,epoch,now) || self.returning || self.returned || self.shown
            || self.next_get.is_some() || self.last!=Some(section)
            || self.positive.contains_key(&section) || self.pending.contains_key(&section) {self.abort();return None;}
        let candidate=match observed_link(section,origin,raw) {
            Ok((uid,route))=>{if uid!=self.uid {self.abort();return None;} Ok(route)},
            Err(WireError::Malformed)=>provisional_link(section,origin,raw).and_then(|(identity,route)| {
                if identity.agrees_with(&self.uid) {Ok(route)} else {Err(WireError::WrongAccount)}
            }),
            Err(error)=>Err(error),
        };
        let route=match candidate {
            Ok(route)=>route,
            Err(WireError::SignInRequired|WireError::WrongAccount|WireError::WrongOrigin|WireError::Malformed|WireError::TooLarge)=>{self.abort();return None;},
            Err(_)=>return None,
        };
        if route.eq_ignore_ascii_case(path) {return None;}
        self.next_get=Some((section,route.clone()));
        Some(route)
    }
    /// Preserve terminal account/navigation failures across the String JNI
    /// adapter. `None` alone cannot distinguish them from an absent menu link.
    pub(crate) fn link_outcome(&mut self,section:Section,raw:&str,origin:&str,path:&str,epoch:u64,now:Instant)->LinkOutcome {
        let route = self.link(section,raw,origin,path,epoch,now);
        if !self.alive { LinkOutcome::AccountBoundary }
        else { route.map_or(LinkOutcome::Unavailable, LinkOutcome::Path) }
    }
    pub(crate) fn return_path(&mut self,origin:&str,path:&str,epoch:u64,now:Instant)->Option<String> {
        if !self.same_document(origin,path,epoch,now) || self.returning || self.returned || self.next_get.is_some()
            || self.visited.len()!=Section::ALL.len() || self.positive.is_empty() && self.pending.is_empty() {
            self.abort();return None;
        }
        self.returning=true;
        Some(self.anchor.clone())
    }
    pub(crate) fn verify_return(&mut self,identity:&str,origin:&str,path:&str,epoch:u64,now:Instant)->bool {
        if !self.fresh(origin,now) || !self.returning || self.returned || self.next_get.is_some()
            || path!=self.anchor || epoch==0
            || (self.current_path==self.anchor && epoch!=self.epoch)
            || (self.current_path!=self.anchor && epoch<=self.epoch)
            || !confirmed_visible_identity(origin,identity).is_ok_and(|uid| uid==self.uid) {
            self.abort();return false;
        }
        self.current_path=path.into();self.epoch=epoch;self.returning=false;self.returned=true;
        // Pending stays a distinct type/map until the later guarded commit.
        true
    }
    pub(crate) fn summary(&mut self,now:Instant)->Result<Vec<Group>,Error> {
        if !self.alive || now>=self.until || !self.returned || self.visited.len()!=Section::ALL.len() {return Err(Error::Stale);}
        self.shown=true;
        Ok(Section::ALL.into_iter().map(|section| {
            let batch=self.positive.get(&section).or_else(||self.pending.get(&section));
            Group{section,rows:batch.map_or(0,|b|b.rows.len()),withheld:batch.map_or(0,|b|b.withheld),
                has_cgpa:batch.is_some_and(|b|b.cgpa.is_some()),collected:batch.is_some()}
        }).collect())
    }
    pub(crate) fn can_confirm(&mut self,identity:&str,origin:&str,epoch:u64,now:Instant)->bool {
        let valid = self.alive && now<self.until && self.returned && self.shown && !self.returning && self.next_get.is_none()
            && origin==self.origin && epoch==self.epoch
            && confirmed_visible_identity(origin,identity).is_ok_and(|uid|uid==self.uid);
        // A failed final preflight is a terminal boundary, not a retry which
        // could resurrect earlier provisional rows after an account change.
        if !valid { self.abort(); }
        valid
    }
    pub(crate) fn confirm(&mut self,identity:&str,origin:&str,epoch:u64,root:&Path,at:i64,now:Instant)->Result<BatchReceipt,Error> {
        if !self.can_confirm(identity,origin,epoch,now) {self.abort();return Err(Error::Stale);}
        self.alive=false; // consume before any store work, including failures
        if at<=0 || root!=self.root || !root.is_absolute() || !root.is_dir() {self.abort();return Err(Error::NotSaved);}
        let current=confirmed_visible_identity(origin,identity).map_err(|_|Error::Stale)?;
        let groups=Section::ALL.into_iter().map(|section| {
            let batch=self.positive.remove(&section).or_else(||self.pending.remove(&section));
            (section,batch.and_then(|batch|save_batch(batch,&self.uid,&current,root,at).ok()))
        }).collect();
        Ok(BatchReceipt{groups})
    }
}

#[cfg(all(test, unix))]
mod tests;
