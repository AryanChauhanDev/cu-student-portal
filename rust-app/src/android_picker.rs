//! Ephemeral same-account continuity across an Android-owned picker and a fresh
//! OS/app-PIN authentication. This is a comparison receipt, not a data capability.
use super::android_offline::try_session;
use jni::{
    objects::JClass,
    sys::{jboolean, jint, jlong},
    JNIEnv,
};
use std::sync::atomic::{AtomicI64, Ordering};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
const EXPORT: i32 = 1;
type Stamp = (PathBuf, [u8; 16], u64);
struct Ticket {
    old_handle: i64,
    scope: Stamp,
    nonce: i32,
    until: Instant,
    accepted: Option<(i64, u64)>,
}
#[derive(Default)]
struct Tickets {
    last: i64,
    pending: BTreeMap<i64, Ticket>,
}
impl Tickets {
    fn begin(&mut self, h: i64, op: i32, n: i32, scope: Stamp, now: Instant) -> Option<i64> {
        self.pending.retain(|_, item| now < item.until);
        if h <= 0
            || op != EXPORT
            || !(0x4000..0x7fff).contains(&n)
            || self.pending.len() >= 16
            || self.pending.values().any(|item| item.nonce == n)
        {
            return None;
        }
        let seq = self.last.checked_add(1)?;
        let id = seq.checked_mul(32768)?.checked_add(i64::from(n))?;
        let until = now.checked_add(Duration::from_secs(240))?;
        self.pending.insert(
            id,
            Ticket {
                old_handle: h,
                scope,
                nonce: n,
                until,
                accepted: None,
            },
        );
        self.last = seq;
        Some(id)
    }
    fn verify(&mut self, id: i64, n: i32, h: i64, fresh: Stamp, now: Instant) -> bool {
        let Some(t) = self.pending.get_mut(&id) else {
            return false;
        };
        if now >= t.until
            || n != t.nonce
            || h <= 0
            || h == t.old_handle
            || t.scope.0 != fresh.0
            || t.scope.1 != fresh.1
            || fresh.2 <= t.scope.2
        {
            return false;
        }
        match t.accepted {
            Some(pair) => pair == (h, fresh.2),
            None => {
                t.accepted = Some((h, fresh.2));
                true
            }
        }
    }
    fn release(&mut self, id: i64, n: i32) {
        if self.pending.get(&id).is_some_and(|t| t.nonce == n) {
            self.pending.remove(&id);
        }
    }
}
fn tickets() -> &'static Mutex<Tickets> {
    static T: OnceLock<Mutex<Tickets>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(Tickets::default()))
}
// At most 16 live receipts. Atomically revoke without waiting on the UI thread.
// Low ID bits encode only the single-use Android request code, never the account.
static LIVE: [AtomicI64; 16] = [const { AtomicI64::new(0) }; 16];
fn live(id: i64, n: i32) -> bool {
    id > 0 && id % 32768 == i64::from(n) && LIVE.iter().any(|x| x.load(Ordering::Acquire) == id)
}
fn revoke(id: i64, n: i32) {
    if id <= 0 || id % 32768 != i64::from(n) {
        return;
    }
    for slot in &LIVE {
        let _ = slot.compare_exchange(id, 0, Ordering::AcqRel, Ordering::Relaxed);
    }
}
fn stamp(handle: i64, now: Instant) -> Option<Stamp> {
    try_session(handle)?.try_lock().ok()?.picker_stamp(now)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativePinAccountForPicker(
    _: JNIEnv,
    _: JClass,
    h: jlong,
    op: jint,
    nonce: jint,
) -> jlong {
    if op != EXPORT {
        return 0;
    }
    let now = Instant::now();
    stamp(h, now)
        .and_then(|s| {
            let mut t = tickets().try_lock().ok()?;
            t.pending
                .retain(|id, item| now < item.until && live(*id, item.nonce));
            for slot in &LIVE {
                let id = slot.load(Ordering::Acquire);
                if id > 0 && !t.pending.contains_key(&id) {
                    let _ = slot.compare_exchange(id, 0, Ordering::AcqRel, Ordering::Relaxed);
                }
            }
            let id = t.begin(h, op, nonce, s, now)?;
            let registered = LIVE.iter().any(|x| {
                x.compare_exchange(0, id, Ordering::AcqRel, Ordering::Relaxed)
                    .is_ok()
            });
            if !registered {
                t.release(id, nonce);
                return None;
            }
            Some(id)
        })
        .unwrap_or(0)
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeVerifyPickerLease(
    _: JNIEnv,
    _: JClass,
    id: jlong,
    nonce: jint,
    h: jlong,
) -> jboolean {
    let now = Instant::now();
    let Some(s) = stamp(h, now) else {
        return 0;
    };
    u8::from(
        tickets().try_lock().ok().is_some_and(|mut t| {
            live(id, nonce) && t.verify(id, nonce, h, s, now) && live(id, nonce)
        }),
    )
}
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_rustpreview_MainActivity_nativeReleasePickerTicket(
    _: JNIEnv,
    _: JClass,
    id: jlong,
    nonce: jint,
) {
    revoke(id, nonce); // Always effective, even if map cleanup must wait.
    if let Ok(mut t) = tickets().try_lock() {
        t.release(id, nonce)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_free_release_revokes_only_exact_request() {
        let id = 901 * 32768 + 0x4055;
        let slot = &LIVE[0];
        assert!(slot
            .compare_exchange(0, id, Ordering::AcqRel, Ordering::Relaxed)
            .is_ok());
        revoke(id, 0x4044);
        assert!(live(id, 0x4055));
        revoke(id, 0x4055);
        assert!(!live(id, 0x4055));
    }
    fn s(root: &str, a: u8, epoch: u64) -> Stamp {
        (root.into(), [a; 16], epoch)
    }
    #[test]
    fn continuity_requires_distinct_newer_exact_scope_then_pins_one_session() {
        let now = Instant::now();
        let mut t = Tickets::default();
        let id = t.begin(1, EXPORT, 0x4000, s("a", 1, 4), now).unwrap();
        for (h, scope) in [
            (1, s("a", 1, 6)),
            (2, s("b", 1, 6)),
            (2, s("a", 2, 6)),
            (2, s("a", 1, 4)),
        ] {
            assert!(!t.verify(id, 0x4000, h, scope, now));
        }
        assert!(!t.verify(id, 0x4001, 2, s("a", 1, 6), now));
        assert!(t.verify(id, 0x4000, 2, s("a", 1, 6), now));
        assert!(t.verify(id, 0x4000, 2, s("a", 1, 6), now));
        assert!(!t.verify(id, 0x4000, 2, s("a", 1, 7), now));
        assert!(!t.verify(id, 0x4000, 3, s("a", 1, 6), now));
        t.release(id, 0x4001);
        assert!(t.verify(id, 0x4000, 2, s("a", 1, 6), now));
        t.release(id, 0x4000);
        assert!(!t.verify(id, 0x4000, 2, s("a", 1, 6), now));
    }
    #[test]
    fn rejects_expiry_nonce_reuse_invalid_op_and_unbounded_allocation() {
        let now = Instant::now();
        let mut t = Tickets::default();
        for retired in [0, 2, 3, 4, 5] {
            assert!(t.begin(1, retired, 0x4000, s("a", 1, 1), now).is_none());
        }
        assert!(t.begin(1, 1, 0x7fff, s("a", 1, 1), now).is_none());
        let id = t.begin(1, 1, 0x4000, s("a", 1, 1), now).unwrap();
        assert!(t.begin(1, 2, 0x4000, s("a", 1, 1), now).is_none());
        for n in 1..16 {
            assert!(t.begin(1, 1, 0x4000 + n, s("a", 1, 1), now).is_some())
        }
        assert!(t.begin(1, 1, 0x4050, s("a", 1, 1), now).is_none());
        let late = now + Duration::from_secs(240);
        assert!(!t.verify(id, 0x4000, 2, s("a", 1, 3), late));
        assert!(t.begin(1, 1, 0x4000, s("a", 1, 4), late).unwrap() > id);
    }
}
