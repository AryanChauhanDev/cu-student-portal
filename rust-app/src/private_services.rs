//! Android private-data bridge. An Android worker holds an exclusive,
//! foreground, authenticated account lease, closes academic handles around
//! wipe, and independently fences activity/generation for each operation.
//! Document and photo APIs accept bytes, never URIs or user-supplied file paths.
use crate::account_alias::bound_after_system_unlock;
use cu_store::{prepare_academic_backup, RestoreReceipt, ScopedPreferences, ScopedStore};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{
    fs::{self, File, OpenOptions},
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
pub const MAX_BACKUP_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_PHOTO_BYTES: usize = 2 * 1024 * 1024;
const MAX_DIM: u32 = 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceError {
    LeaseExpired,
    NoAcademicData,
    InvalidDocument,
    StorageUnavailable,
    InvalidPhoto,
    StateChanged,
    ExplicitFreshConfirmationRequired,
}
type Result<T> = std::result::Result<T, ServiceError>;
pub struct PrivateContext<'a> {
    root: &'a Path,
    alias: [u8; 16],
    generation: u64,
    lease_live: &'a dyn Fn() -> bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreFormat {
    EncryptedOnly,
    ExplicitLegacyJson,
}
impl<'a> PrivateContext<'a> {
    /// INTERNAL platform authority: call only while holding the exclusive
    /// verified lease. The alias is native-owned, not a JavaScript/UI argument.
    pub(crate) fn from_exclusive_lease(
        root: &'a Path,
        alias: [u8; 16],
        generation: u64,
        lease_live: &'a dyn Fn() -> bool,
    ) -> Result<Self> {
        if generation == 0 || alias == [0; 16] {
            return Err(ServiceError::LeaseExpired);
        }
        let c = Self {
            root,
            alias,
            generation,
            lease_live,
        };
        c.check()?;
        Ok(c)
    }
    fn check(&self) -> Result<()> {
        if !(self.lease_live)() {
            return Err(ServiceError::LeaseExpired);
        }
        if bound_after_system_unlock(self.root).map_err(|_| ServiceError::StorageUnavailable)?
            != Some(self.alias)
        {
            return Err(ServiceError::LeaseExpired);
        }
        Ok(())
    }
    fn hex(&self) -> String {
        self.alias.iter().map(|x| format!("{x:02x}")).collect()
    }
    pub fn export_backup(&self, passphrase: &str, at: i64) -> Result<Vec<u8>> {
        self.check()?;
        let mut store = ScopedStore::open_existing_read_only(self.root, self.alias)
            .map_err(|_| ServiceError::NoAcademicData)?;
        let out = store
            .export_encrypted_backup(self.alias, passphrase, at)
            .map_err(|_| ServiceError::InvalidDocument)?;
        self.check()?;
        Ok(out.into_bytes())
    }
    pub fn restore_backup(
        &self,
        file: &[u8],
        phrase: &str,
        format: RestoreFormat,
        at: i64,
    ) -> Result<RestoreReceipt> {
        self.check()?;
        if at <= 0 || file.len() > MAX_BACKUP_BYTES {
            return Err(ServiceError::InvalidDocument);
        }
        let text = std::str::from_utf8(file).map_err(|_| ServiceError::InvalidDocument)?;
        let prepared =
            prepare_academic_backup(text, phrase, format == RestoreFormat::ExplicitLegacyJson)
                .map_err(|_| ServiceError::InvalidDocument)?;
        self.check()?;
        let db = self.root.join(format!("academic-{}.db", self.hex()));
        let has_db = inspect(self, &db)?.is_some();
        for suffix in ["-journal", "-wal", "-shm"] {
            let sidecar = self
                .root
                .join(format!("academic-{}.db{suffix}", self.hex()));
            if inspect(self, &sidecar)?.is_some() && !has_db {
                return Err(ServiceError::StateChanged);
            }
        }
        if has_db {
            let reader = ScopedStore::open_existing_read_only(self.root, self.alias)
                .map_err(|_| ServiceError::StorageUnavailable)?;
            drop(reader);
        }
        let mut store = ScopedStore::open_private(self.root, self.alias)
            .map_err(|_| ServiceError::StorageUnavailable)?;
        store
            .merge_prepared_backup(self.alias, prepared, at)
            .map_err(|_| ServiceError::StorageUnavailable)
    }
    fn photo_names(&self) -> [String; 2] {
        [
            format!("portrait-{}-a.png", self.hex()),
            format!("portrait-{}-b.png", self.hex()),
        ]
    }
    fn read_photo_token(&self) -> Result<Option<String>> {
        let p = ScopedPreferences::open_existing_read_only(self.root, self.alias)
            .map_err(|_| ServiceError::StorageUnavailable)?;
        let Some(p) = p else { return Ok(None) };
        let reference = p
            .read(self.alias)
            .map_err(|_| ServiceError::StorageUnavailable)?
            .settings
            .photo_ref;
        if reference
            .as_ref()
            .is_some_and(|v| !self.photo_names().contains(v))
        {
            return Err(ServiceError::InvalidPhoto);
        }
        Ok(reference)
    }
    /// Returns an already-normalized local portrait, not a remote URL/generic
    /// browser file reader. Missing user selection is distinct from an error.
    pub fn read_photo(&self) -> Result<Option<Vec<u8>>> {
        self.check()?;
        let Some(n) = self.read_photo_token()? else {
            return Ok(None);
        };
        let p = self.root.join(n);
        let Some(st) = inspect(self, &p)? else {
            return Err(ServiceError::InvalidPhoto);
        };
        if st.len > MAX_PHOTO_BYTES as u64 {
            return Err(ServiceError::InvalidPhoto);
        }
        let mut data = Vec::new();
        File::open(p)
            .and_then(|f| f.take(MAX_PHOTO_BYTES as u64 + 1).read_to_end(&mut data))
            .map_err(|_| ServiceError::InvalidPhoto)?;
        // Return newly encoded pixels only, even if private cache bytes were replaced.
        normalized_png(&data).map(Some)
    }
    /// Android decodes the selected image honoring bounds/orientation, strips
    /// metadata and hands us only a PNG. We decode within dimensions, re-encode
    /// plain pixels (never copy ancillary chunks), and atomically change slots.
    pub fn save_reviewed_png(&self, bytes: &[u8], at: i64) -> Result<()> {
        self.check()?;
        if at <= 0 {
            return Err(ServiceError::StateChanged);
        }
        let clean = normalized_png(bytes)?;
        self.check()?;
        let names = self.photo_names();
        let old = self.read_photo_token()?;
        let next = &names[usize::from(old.as_deref() == Some(&names[0]))];
        let dst = self.root.join(next);
        let tmp = self.root.join(format!("{next}.stage"));
        inspect(self, &dst)?;
        let mut staged = open_new(&tmp)?;
        let staged_ok = staged.write_all(&clean).and_then(|_| staged.sync_all());
        drop(staged);
        if staged_ok.is_err() {
            let _ = fs::remove_file(&tmp);
            return Err(ServiceError::StorageUnavailable);
        }
        if let Err(e) = self.check() {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        if fs::rename(&tmp, &dst).is_err() {
            let _ = fs::remove_file(&tmp);
            return Err(ServiceError::StorageUnavailable);
        }
        // Sync the name before publishing the preferences reference. If the
        // metadata save fails the old active photo/reference remain intact.
        File::open(self.root)
            .and_then(|f| f.sync_all())
            .map_err(|_| ServiceError::StorageUnavailable)?;
        let mut p = ScopedPreferences::open_private(self.root, self.alias)
            .map_err(|_| ServiceError::StorageUnavailable)?;
        let prev = p
            .read(self.alias)
            .map_err(|_| ServiceError::StorageUnavailable)?;
        if prev.settings.photo_ref != old || at <= prev.revision {
            return Err(ServiceError::StateChanged);
        }
        let mut settings = prev.settings;
        settings.photo_ref = Some(next.clone());
        p.save(self.alias, prev.revision, &settings, at)
            .map_err(|_| ServiceError::StateChanged)?;
        // Do not delete the old slot during or after the DB commit. At most two
        // bounded private photos are retained; the account-data wipe covers both.
        Ok(())
    }
}
fn normalized_png(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.is_empty() || bytes.len() > MAX_PHOTO_BYTES {
        return Err(ServiceError::InvalidPhoto);
    }
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits {
        bytes: 8 * 1024 * 1024,
    });
    let mut rd = decoder
        .read_info()
        .map_err(|_| ServiceError::InvalidPhoto)?;
    let info = rd.info();
    if info.width == 0
        || info.height == 0
        || info.width > MAX_DIM
        || info.height > MAX_DIM
        || info.bit_depth != png::BitDepth::Eight
        || !matches!(info.color_type, png::ColorType::Rgb | png::ColorType::Rgba)
        || info.animation_control.is_some()
    {
        return Err(ServiceError::InvalidPhoto);
    }
    if rd.output_buffer_size() > 4 * 1024 * 1024 {
        return Err(ServiceError::InvalidPhoto);
    }
    let mut pix = vec![0; rd.output_buffer_size()];
    let out = rd
        .next_frame(&mut pix)
        .map_err(|_| ServiceError::InvalidPhoto)?;
    rd.finish().map_err(|_| ServiceError::InvalidPhoto)?;
    let mut data = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut data, out.width, out.height);
        enc.set_color(out.color_type);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|_| ServiceError::InvalidPhoto)?;
        w.write_image_data(&pix[..out.buffer_size()])
            .map_err(|_| ServiceError::InvalidPhoto)?;
        w.finish().map_err(|_| ServiceError::InvalidPhoto)?;
    }
    if data.len() > MAX_PHOTO_BYTES {
        return Err(ServiceError::InvalidPhoto);
    }
    Ok(data)
}
fn open_new(p: &Path) -> Result<File> {
    let mut opts = OpenOptions::new();
    opts.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(p).map_err(|_| ServiceError::StorageUnavailable)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    len: u64,
    dev: u64,
    ino: u64,
    t: i64,
    ns: i64,
}
fn inspect(ctx: &PrivateContext<'_>, p: &Path) -> Result<Option<Stamp>> {
    if p.parent() != Some(ctx.root) {
        return Err(ServiceError::StorageUnavailable);
    }
    let m = match p.symlink_metadata() {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(ServiceError::StorageUnavailable),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let root_m =
            fs::symlink_metadata(ctx.root).map_err(|_| ServiceError::StorageUnavailable)?;
        if !m.is_file() || m.nlink() != 1 || m.uid() != root_m.uid() || m.mode() & 0o022 != 0 {
            return Err(ServiceError::StorageUnavailable);
        }
        Ok(Some(Stamp {
            len: m.len(),
            dev: m.dev(),
            ino: m.ino(),
            t: m.mtime(),
            ns: m.mtime_nsec(),
        }))
    }
    #[cfg(not(unix))]
    {
        let _ = m;
        Err(ServiceError::StorageUnavailable)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataClass {
    Academic,
    Preferences,
    Portrait,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WipeSummary {
    pub academic_files: usize,
    pub preferences_files: usize,
    pub photo_files: usize,
}
pub struct WipePlan {
    alias: [u8; 16],
    root: PathBuf,
    generation: u64,
    nonce: u64,
    deadline: Instant,
    entries: Vec<(String, DataClass, Option<Stamp>)>,
}
impl WipePlan {
    pub fn challenge(&self) -> u64 {
        self.nonce
    }
    pub fn summary(&self) -> WipeSummary {
        let mut s = WipeSummary {
            academic_files: 0,
            preferences_files: 0,
            photo_files: 0,
        };
        for (_, c, _) in self.entries.iter().filter(|x| x.2.is_some()) {
            match c {
                DataClass::Academic => s.academic_files += 1,
                DataClass::Preferences => s.preferences_files += 1,
                DataClass::Portrait => s.photo_files += 1,
            }
        }
        s
    }
}
pub struct FreshWipeConfirmation {
    alias: [u8; 16],
    nonce: u64,
    generation: u64,
    at: Instant,
}
impl FreshWipeConfirmation {
    /// Native OS success callback for the exact challenge *after* user
    /// confirmation; no typed checkbox, page JS or stale unlock may mint this.
    pub(crate) fn after_os_verified_and_confirmed(
        ctx: &PrivateContext<'_>,
        challenge: u64,
        now: Instant,
    ) -> Result<Self> {
        ctx.check()?;
        if challenge == 0 {
            return Err(ServiceError::ExplicitFreshConfirmationRequired);
        }
        Ok(Self {
            alias: ctx.alias,
            nonce: challenge,
            generation: ctx.generation,
            at: now,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WipeReceipt {
    pub planned: usize,
    pub removed: usize,
    pub complete: bool,
}
impl PrivateContext<'_> {
    /// Exact, closed list in this root; never walks a filesystem tree. Alias
    /// registry, PIN/auth, device/external backups and every unrelated file are excluded.
    pub fn plan_preview_content_wipe(&self, now: Instant) -> Result<WipePlan> {
        self.check()?;
        let hex = self.hex();
        let mut entries = Vec::new();
        for (prefix, ext, kind, suffixes) in [
            (
                "academic-",
                ".db",
                DataClass::Academic,
                &["-wal", "-shm", "-journal", ""][..],
            ),
            (
                "preferences-",
                ".sqlite",
                DataClass::Preferences,
                &["-journal", ""][..],
            ),
        ] {
            for suffix in suffixes {
                let name = format!("{prefix}{hex}{ext}{suffix}");
                let path = self.root.join(&name);
                let state = inspect(self, &path)?;
                // Only delete a recognized app-generated SQLite main file,
                // not arbitrary bytes that happen to use the same filename.
                if suffix.is_empty() && state.is_some() {
                    let mut hdr = [0u8; 100];
                    File::open(&path)
                        .and_then(|mut f| f.read_exact(&mut hdr))
                        .map_err(|_| ServiceError::StorageUnavailable)?;
                    if &hdr[..16] != b"SQLite format 3\0"
                        || ![1, 2].contains(&hdr[18])
                        || ![1, 2].contains(&hdr[19])
                    {
                        return Err(ServiceError::StorageUnavailable);
                    }
                    let v = u32::from_be_bytes(hdr[60..64].try_into().unwrap());
                    let app = u32::from_be_bytes(hdr[68..72].try_into().unwrap());
                    if (kind == DataClass::Academic && v != 2)
                        || (kind == DataClass::Preferences && (v != 1 || app != 1129664561))
                    {
                        return Err(ServiceError::StorageUnavailable);
                    }
                }
                entries.push((name, kind, state));
            }
        }
        for n in self.photo_names() {
            for name in [format!("{n}.stage"), n] {
                let state = inspect(self, &self.root.join(&name))?;
                entries.push((name, DataClass::Portrait, state));
            }
        }
        for k in [DataClass::Academic, DataClass::Preferences] {
            let related = entries.iter().filter(|x| x.1 == k).collect::<Vec<_>>();
            if related.last().is_some_and(|e| e.2.is_none())
                && related.iter().any(|e| e.2.is_some())
            {
                return Err(ServiceError::StateChanged);
            }
        }
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let nonce = loop {
            let n = COUNTER.load(Ordering::SeqCst);
            let next = n.checked_add(1).ok_or(ServiceError::StateChanged)?;
            if COUNTER
                .compare_exchange(n, next, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                break n;
            }
        };
        Ok(WipePlan {
            alias: self.alias,
            root: self.root.to_owned(),
            generation: self.generation,
            nonce,
            deadline: now + Duration::from_secs(60),
            entries,
        })
    }
    /// Exclusive platform worker has closed DBs. All exact names+fingerprints
    /// are checked before the first removal. If I/O fails midway, return the
    /// real partial count, not a fiction of transactionality or secure erasure.
    pub fn apply_preview_content_wipe(
        &self,
        plan: WipePlan,
        permit: FreshWipeConfirmation,
        now: Instant,
    ) -> Result<WipeReceipt> {
        self.check()?;
        if self.alias != plan.alias
            || self.root != plan.root
            || self.generation != plan.generation
            || permit.alias != self.alias
            || permit.generation != self.generation
            || permit.nonce != plan.nonce
            || now >= plan.deadline
            || permit.at > now
            || now.duration_since(permit.at) > Duration::from_secs(20)
        {
            return Err(ServiceError::ExplicitFreshConfirmationRequired);
        }
        for (name, _, stamp) in &plan.entries {
            if inspect(self, &self.root.join(name))? != *stamp {
                return Err(ServiceError::StateChanged);
            }
        }
        let planned = plan.entries.iter().filter(|e| e.2.is_some()).count();
        let mut removed = 0;
        for (name, _, stamp) in plan.entries {
            if stamp.is_some() {
                if !(self.lease_live)() {
                    return Ok(WipeReceipt {
                        planned,
                        removed,
                        complete: false,
                    });
                }
                let path = self.root.join(name);
                if inspect(self, &path).ok() != Some(stamp) || fs::remove_file(path).is_err() {
                    return Ok(WipeReceipt {
                        planned,
                        removed,
                        complete: false,
                    });
                }
                removed += 1;
            }
        }
        let durable = File::open(self.root).and_then(|f| f.sync_all()).is_ok();
        Ok(WipeReceipt {
            planned,
            removed,
            complete: durable && removed == planned,
        })
    }
}
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, DirBuilderExt};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "cu-private-doc-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::DirBuilder::new().mode(0o700).create(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn png_fixture() -> Vec<u8> {
        let mut b = Vec::new();
        {
            let mut e = png::Encoder::new(&mut b, 1, 1);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.add_text_chunk("private-metadata".into(), "never retain this string".into())
                .unwrap();
            e.write_header()
                .unwrap()
                .write_image_data(&[5, 8, 9])
                .unwrap();
        }
        b
    }
    #[test]
    fn full_reset_requires_two_steps_os_callback_new_epoch_exact_scope_and_portal_clear() {
        let t = Temp::new();
        let a = crate::account_alias::bind_confirmed(&t.0, "TEST001").unwrap();
        let ctx = PrivateContext::from_exclusive_lease(&t.0, a, 4, &|| true).unwrap();
        let pin = crate::app_pin::AppPinStore::open_after_system_verification(&t.0).unwrap();
        pin.enroll(&mut b"1234".to_owned(), &mut b"1234".to_owned())
            .unwrap();
        drop(pin);
        ctx.save_reviewed_png(&png_fixture(), 1).unwrap();
        let ext = t.0.join("kept-export-document");
        fs::write(&ext, b"keep external selection").unwrap();
        let now = Instant::now();
        let review = ctx.plan_full_preview_reset(now).unwrap();
        assert!(review.summary().includes_pin_policy);
        let c = review.accept_first().accept_final();
        let n = c.challenge();
        assert_eq!(
            finish_full_reset_after_platform_confirmation(c, &t.0, n, 5, false, &|| true, now),
            Err(ServiceError::ExplicitFreshConfirmationRequired)
        );
        let c = ctx
            .plan_full_preview_reset(now)
            .unwrap()
            .accept_first()
            .accept_final();
        let n = c.challenge();
        assert_eq!(
            finish_full_reset_after_platform_confirmation(c, &t.0, n, 4, true, &|| true, now),
            Err(ServiceError::ExplicitFreshConfirmationRequired)
        );
        assert!(ctx.read_photo().unwrap().is_some());
        assert!(t.0.join(PIN_NS).join("policy.sqlite").exists());
        let saved = ctx
            .plan_full_preview_reset(now)
            .unwrap()
            .accept_first()
            .accept_final();
        let n = saved.challenge();
        let receipt =
            finish_full_reset_after_platform_confirmation(saved, &t.0, n, 5, true, &|| true, now)
                .unwrap();
        assert!(
            receipt.complete
                && receipt.content.complete
                && receipt.pin_cleared
                && receipt.registration_cleared
        );
        assert!(!t.0.join(PIN_NS).exists());
        assert_eq!(bound_after_system_unlock(&t.0).unwrap(), None);
        assert_eq!(fs::read(ext).unwrap(), b"keep external selection");
    }
    #[test]
    fn full_reset_refuses_stale_registration_foreign_files_busy_control_namespaces() {
        let t = Temp::new();
        let a = crate::account_alias::bind_confirmed(&t.0, "TEST001").unwrap();
        let ctx = PrivateContext::from_exclusive_lease(&t.0, a, 3, &|| true).unwrap();
        ctx.save_reviewed_png(&png_fixture(), 1).unwrap();
        let now = Instant::now();
        let c = ctx
            .plan_full_preview_reset(now)
            .unwrap()
            .accept_first()
            .accept_final();
        let n = c.challenge();
        fs::write(t.0.join("academic-other.db"), b"preserved").unwrap();
        assert_eq!(
            finish_full_reset_after_platform_confirmation(c, &t.0, n, 4, true, &|| true, now),
            Err(ServiceError::StateChanged)
        );
        assert!(ctx.read_photo().unwrap().is_some());
        fs::remove_file(t.0.join("academic-other.db")).unwrap();
        let c = ctx
            .plan_full_preview_reset(now)
            .unwrap()
            .accept_first()
            .accept_final();
        let n = c.challenge();
        fs::write(t.0.join(REG_NS).join("extra"), b"unrelated").unwrap();
        assert!(
            finish_full_reset_after_platform_confirmation(c, &t.0, n, 4, true, &|| true, now)
                .is_err()
        );
        assert!(t.0.join(REG_NS).join("extra").exists());
        assert!(t.0.join(REG_NS).join("aliases.sqlite").exists());
    }
    #[test]
    fn explicit_restore_authenticates_before_first_db_creation() {
        let t = Temp::new();
        let a = crate::account_alias::bind_confirmed(&t.0, "TEST001").unwrap();
        let ctx = PrivateContext::from_exclusive_lease(&t.0, a, 5, &|| true).unwrap();
        let before = fs::read_dir(&t.0).unwrap().count();
        let pkt = include_bytes!("../crates/cu-store/tests/fixtures/jca_backup_v1.json");
        assert!(ctx
            .restore_backup(pkt, "incorrect", RestoreFormat::EncryptedOnly, 1)
            .is_err());
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), before);
        let plain=br#"{"app":"cu-student-portal","version":1,"subjects":[{"name":"test","code":"X","baseAttended":1,"baseTotal":2}]}"#;
        assert!(ctx
            .restore_backup(plain, "", RestoreFormat::EncryptedOnly, 1)
            .is_err());
        assert_eq!(
            ctx.restore_backup(plain, "", RestoreFormat::ExplicitLegacyJson, 1)
                .unwrap()
                .added,
            1
        );
        let out = ctx.export_backup("synthetic test only", 2).unwrap();
        assert!(std::str::from_utf8(&out)
            .unwrap()
            .starts_with("{\"cuEncryptedV1\":"));
        let live = AtomicBool::new(true);
        let l = || live.load(Ordering::Relaxed);
        let expired = PrivateContext::from_exclusive_lease(&t.0, a, 5, &l).unwrap();
        live.store(false, Ordering::Relaxed);
        assert!(matches!(
            expired.read_photo(),
            Err(ServiceError::LeaseExpired)
        ));
    }
    #[test]
    fn private_photo_decodes_strips_metadata_and_preserves_previous_on_failure() {
        let t = Temp::new();
        let a = crate::account_alias::bind_confirmed(&t.0, "TEST001").unwrap();
        let ctx = PrivateContext::from_exclusive_lease(&t.0, a, 5, &|| true).unwrap();
        assert_eq!(ctx.read_photo().unwrap(), None);
        let src = png_fixture();
        ctx.save_reviewed_png(&src, 1).unwrap();
        let first = ctx.read_photo().unwrap().unwrap();
        assert!(!first.windows(16).any(|x| x == b"private-metadata"));
        assert!(ctx.save_reviewed_png(b"not an image", 2).is_err());
        assert_eq!(ctx.read_photo().unwrap().unwrap(), first);
        assert!(ctx.save_reviewed_png(&src, 1).is_err());
        assert_eq!(ctx.read_photo().unwrap().unwrap(), first);
    }
    #[test]
    fn stale_wipe_wrong_challenge_and_symlink_never_remove_unrelated_or_academic_data() {
        let t = Temp::new();
        let a = crate::account_alias::bind_confirmed(&t.0, "TEST001").unwrap();
        let ctx = PrivateContext::from_exclusive_lease(&t.0, a, 3, &|| true).unwrap();
        ctx.save_reviewed_png(&png_fixture(), 1).unwrap();
        let unrelated = t.0.join("external-export-fixture");
        fs::write(&unrelated, b"keep").unwrap();
        let now = Instant::now();
        let p = ctx.plan_preview_content_wipe(now).unwrap();
        let wrong =
            FreshWipeConfirmation::after_os_verified_and_confirmed(&ctx, p.challenge() + 1, now)
                .unwrap();
        assert_eq!(
            ctx.apply_preview_content_wipe(p, wrong, now),
            Err(ServiceError::ExplicitFreshConfirmationRequired)
        );
        let p = ctx.plan_preview_content_wipe(now).unwrap();
        let ok = FreshWipeConfirmation::after_os_verified_and_confirmed(&ctx, p.challenge(), now)
            .unwrap();
        ctx.save_reviewed_png(&png_fixture(), 2).unwrap();
        assert_eq!(
            ctx.apply_preview_content_wipe(p, ok, now),
            Err(ServiceError::StateChanged)
        );
        let forbidden = t.0.join(format!("academic-{}.db", ctx.hex()));
        symlink(&unrelated, &forbidden).unwrap();
        assert!(ctx.plan_preview_content_wipe(now).is_err());
        fs::remove_file(&forbidden).unwrap();
        let p = ctx.plan_preview_content_wipe(now).unwrap();
        assert_eq!(p.summary().photo_files, 2);
        let ok = FreshWipeConfirmation::after_os_verified_and_confirmed(&ctx, p.challenge(), now)
            .unwrap();
        let r = ctx.apply_preview_content_wipe(p, ok, now).unwrap();
        assert!(r.complete && r.removed == r.planned);
        assert_eq!(ctx.read_photo().unwrap(), None);
        assert_eq!(fs::read(unrelated).unwrap(), b"keep");
        assert_eq!(bound_after_system_unlock(&t.0).unwrap(), Some(a));
    }
}

const PIN_NS: &str = "cu-app-pin-v1";
const REG_NS: &str = "cu-account-alias-v1";
struct Controls {
    pin: Option<Stamp>,
    registry_db: Stamp,
    registry_lock: Stamp,
}
/// Exact control namespaces only. Unrecognized contents stop the reset before
/// any payload changes. Other app namespaces, exported SAF documents and the
/// user's files are never deleted or recursed into.
fn control_stamps(ctx: &PrivateContext<'_>) -> Result<Controls> {
    #[cfg(not(unix))]
    {
        let _ = ctx;
        return Err(ServiceError::StorageUnavailable);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let owner = ctx
            .root
            .symlink_metadata()
            .map_err(|_| ServiceError::StorageUnavailable)?
            .uid();
        fn ns_stamp(
            root: &Path,
            owner: u32,
            dir: &str,
            name: &str,
            allowed: &[&str],
        ) -> Result<Option<Stamp>> {
            let ns = root.join(dir);
            let md = match ns.symlink_metadata() {
                Ok(m) => m,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(_) => return Err(ServiceError::StorageUnavailable),
            };
            if !md.is_dir() || md.uid() != owner || md.mode() & 0o777 != 0o700 {
                return Err(ServiceError::StorageUnavailable);
            }
            let listing = fs::read_dir(&ns)
                .map_err(|_| ServiceError::StorageUnavailable)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|_| ServiceError::StorageUnavailable)?;
            if listing.len() != allowed.len()
                || listing
                    .iter()
                    .any(|e| !e.file_name().to_str().is_some_and(|s| allowed.contains(&s)))
            {
                return Err(ServiceError::StateChanged);
            }
            let m = ns
                .join(name)
                .symlink_metadata()
                .map_err(|_| ServiceError::StorageUnavailable)?;
            if !m.is_file() || m.uid() != owner || m.nlink() != 1 || m.mode() & 0o777 != 0o600 {
                return Err(ServiceError::StorageUnavailable);
            }
            Ok(Some(Stamp {
                len: m.len(),
                dev: m.dev(),
                ino: m.ino(),
                t: m.mtime(),
                ns: m.mtime_nsec(),
            }))
        }
        let pin = ns_stamp(ctx.root, owner, PIN_NS, "policy.sqlite", &["policy.sqlite"])?;
        // This validates the complete real PIN schema, row and opaque membership,
        // without returning PIN/verifier bytes to this service.
        crate::app_pin::AppPinStore::open_after_system_verification(ctx.root)
            .and_then(|p| p.policy())
            .map_err(|_| ServiceError::StorageUnavailable)?;
        let registry_db = ns_stamp(
            ctx.root,
            owner,
            REG_NS,
            "aliases.sqlite",
            &["aliases.sqlite", "registry.lock"],
        )?
        .ok_or(ServiceError::StateChanged)?;
        let registry_lock = ns_stamp(
            ctx.root,
            owner,
            REG_NS,
            "registry.lock",
            &["aliases.sqlite", "registry.lock"],
        )?
        .ok_or(ServiceError::StateChanged)?;
        Ok(Controls {
            pin,
            registry_db,
            registry_lock,
        })
    }
}
struct ResetPlan {
    content: WipePlan,
    controls: Controls,
}
pub struct ResetFirst(ResetPlan);
pub struct ResetSecond(ResetPlan);
pub struct ResetChallenge(ResetPlan);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResetSummary {
    pub content: WipeSummary,
    pub includes_pin_policy: bool,
    pub removes_confirmed_registration: bool,
}
impl ResetFirst {
    pub fn summary(&self) -> ResetSummary {
        ResetSummary {
            content: self.0.content.summary(),
            includes_pin_policy: self.0.controls.pin.is_some(),
            removes_confirmed_registration: true,
        }
    }
    /// Called only on the first destructive-confirmation dialog's positive action.
    pub(crate) fn accept_first(self) -> ResetSecond {
        ResetSecond(self.0)
    }
}
impl ResetSecond {
    /// Called only on the separate final labeled confirmation ("Reset this preview account").
    pub(crate) fn accept_final(self) -> ResetChallenge {
        ResetChallenge(self.0)
    }
}
impl ResetChallenge {
    pub fn challenge(&self) -> u64 {
        self.0.content.challenge()
    }
}
impl PrivateContext<'_> {
    pub fn plan_full_preview_reset(&self, now: Instant) -> Result<ResetFirst> {
        let content = self.plan_preview_content_wipe(now)?;
        let controls = control_stamps(self)?;
        // An orphaned account-shaped file might contain another account. Do not
        // erase the registry or claim complete account reset in this case.
        refuse_other_namespaces(self, &content)?;
        // Recognized academic/preferences files must be readable as our known
        // schema. For WAL readers opened during validation, require the exact
        // official preview file list again after closing all handles.
        if content
            .entries
            .iter()
            .any(|(n, c, st)| *c == DataClass::Academic && n.ends_with(".db") && st.is_some())
        {
            let reader = ScopedStore::open_existing_read_only(self.root, self.alias)
                .map_err(|_| ServiceError::StorageUnavailable)?;
            drop(reader);
        }
        let _ = ScopedPreferences::open_existing_read_only(self.root, self.alias)
            .map_err(|_| ServiceError::StorageUnavailable)?;
        let content = self.plan_preview_content_wipe(now)?;
        Ok(ResetFirst(ResetPlan { content, controls }))
    }
}
fn refuse_other_namespaces(ctx: &PrivateContext<'_>, plan: &WipePlan) -> Result<()> {
    for entry in fs::read_dir(ctx.root).map_err(|_| ServiceError::StorageUnavailable)? {
        let name = entry
            .map_err(|_| ServiceError::StorageUnavailable)?
            .file_name();
        let Some(n) = name.to_str() else {
            return Err(ServiceError::StorageUnavailable);
        };
        let reserved = [
            "academic-",
            "preferences-",
            "portrait-",
            "cu-account-alias-",
            "cu-app-pin-",
        ];
        if reserved.iter().any(|p| n.starts_with(p))
            && n != PIN_NS
            && n != REG_NS
            && !plan.entries.iter().any(|e| e.0 == n)
        {
            return Err(ServiceError::StateChanged);
        }
    }
    Ok(())
}
pub(crate) struct ErasedProof {
    root: PathBuf,
    alias: [u8; 16],
    checked: Instant,
}
impl ErasedProof {
    pub(crate) fn authorizes(&self, root: &Path, alias: [u8; 16]) -> bool {
        root == self.root && alias == self.alias && self.checked.elapsed() < Duration::from_secs(10)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Flags mean confirmed and durable. False may mean untouched or only partly
/// removed after an I/O failure; do not represent it as a successful reset.
pub struct ResetReceipt {
    pub content: WipeReceipt,
    pub pin_cleared: bool,
    pub registration_cleared: bool,
    pub complete: bool,
}
/// Internal callback contract: only invoke on the exact successful fresh OS
/// challenge, after **all** old Activity sessions/workers have been revoked and
/// drained. Android separately clears this preview WebView's cookies/site state
/// and checks its callback. Any failed/uncertain prerequisite stops all deletion.
/// The new epoch must be strictly newer than the lease that created the plan;
/// is_current_exclusive_reset checks the new epoch/foreground, not the old lease.
pub(crate) fn finish_full_reset_after_platform_confirmation(
    confirmed: ResetChallenge,
    root: &Path,
    callback_nonce: u64,
    new_epoch: u64,
    platform_portal_clear_confirmed: bool,
    is_current_exclusive_reset: &dyn Fn() -> bool,
    now: Instant,
) -> Result<ResetReceipt> {
    let plan = confirmed.0;
    let nonce = plan.content.nonce;
    if !platform_portal_clear_confirmed
        || !is_current_exclusive_reset()
        || callback_nonce != nonce
        || new_epoch <= plan.content.generation
        || now >= plan.content.deadline
        || root != plan.content.root
    {
        return Err(ServiceError::ExplicitFreshConfirmationRequired);
    }
    let alias = plan.content.alias;
    let ctx = PrivateContext::from_exclusive_lease(
        root,
        alias,
        plan.content.generation,
        is_current_exclusive_reset,
    )?;
    refuse_other_namespaces(&ctx, &plan.content)?;
    let current = control_stamps(&ctx)?;
    if current.pin != plan.controls.pin
        || current.registry_db != plan.controls.registry_db
        || current.registry_lock != plan.controls.registry_lock
    {
        return Err(ServiceError::StateChanged);
    }
    let permit = FreshWipeConfirmation::after_os_verified_and_confirmed(&ctx, nonce, now)?;
    let content = ctx.apply_preview_content_wipe(plan.content, permit, now)?;
    let mut receipt = ResetReceipt {
        content,
        pin_cleared: false,
        registration_cleared: false,
        complete: false,
    };
    if !content.complete || !is_current_exclusive_reset() {
        return Ok(receipt);
    }
    let empty = ctx.plan_preview_content_wipe(now);
    let Ok(empty) = empty else { return Ok(receipt) };
    if empty.entries.iter().any(|e| e.2.is_some()) || refuse_other_namespaces(&ctx, &empty).is_err()
    {
        return Ok(receipt);
    }
    let Ok(controls) = control_stamps(&ctx) else {
        return Ok(receipt);
    };
    if controls.pin != current.pin
        || controls.registry_db != current.registry_db
        || controls.registry_lock != current.registry_lock
    {
        return Ok(receipt);
    }
    if controls.pin.is_some() {
        if !is_current_exclusive_reset() {
            return Ok(receipt);
        }
        let pin_ns = root.join(PIN_NS);
        if fs::remove_file(pin_ns.join("policy.sqlite"))
            .and_then(|_| fs::remove_dir(pin_ns))
            .and_then(|_| File::open(root)?.sync_all())
            .is_err()
        {
            return Ok(receipt);
        }
    }
    receipt.pin_cleared = true;
    if !is_current_exclusive_reset() || refuse_other_namespaces(&ctx, &empty).is_err() {
        return Ok(receipt);
    }
    let proof = ErasedProof {
        root: root.to_owned(),
        alias,
        checked: Instant::now(),
    };
    receipt.registration_cleared =
        crate::account_alias::finish_confirmed_erasure(root, alias, &proof).is_ok();
    receipt.complete = receipt.registration_cleared;
    Ok(receipt)
}
