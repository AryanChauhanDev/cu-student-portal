//! A private, no-backup directory for one explicitly confirmed CUIMS account.
//!
//! These blocking functions belong on a worker thread. The trusted Android
//! caller supplies Context.getNoBackupFilesDir() itself, never a user path,
//! and a canonical UID observed on the manually opened, verified official page.
//! Only call bind_confirmed following explicit review and confirmation. String
//! format validation alone is not evidence of official origin or user consent.
//!
//! The identifier is stored only inside a mode-0600 SQLite database under a
//! mode-0700 directory. It does not enter filenames, logs, error messages, or
//! backups. A 16-byte random opaque alias is a storage namespace, not an
//! authentication token. No password or remote login information is used.
//!
//! Binding and academic sync are separate operations. A failed first academic
//! write leaves the confirmed account bound to its original empty namespace.
//! Retrying never adopts another account or claims any records were saved.
#[cfg(unix)]
pub use implementation::{bind_confirmed, existing_binding, AliasError};
#[cfg(unix)]
pub(crate) use implementation::{
    bound_after_system_unlock, finish_confirmed_erasure, revealed_uid_for_verified_alias,
};

#[cfg(unix)]
mod implementation {
    use rusqlite::{params, Connection, OpenFlags, TransactionBehavior};
    use std::fs::{self, DirBuilder, File, OpenOptions};
    use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
    use std::path::Path;
    use std::time::{Duration, Instant};

    const DIR: &str = "cu-account-alias-v1";
    const DB: &str = "aliases.sqlite";
    const LOCK: &str = "registry.lock";
    const APP_ID: i64 = 0x43554131;
    const DDL: &str = "CREATE TABLE active_account(slot INTEGER PRIMARY KEY CHECK(slot=1),uid TEXT NOT NULL,alias BLOB NOT NULL UNIQUE CHECK(typeof(alias)='blob' AND length(alias)=16))";
    type Result<T> = std::result::Result<T, AliasError>;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AliasError {
        InvalidUid,
        DifferentAccount,
        Unavailable,
        UnexpectedRegistry,
        NotPrivate,
    }
    impl std::fmt::Display for AliasError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(match self {
                Self::InvalidUid => "verified account identifier is not canonical",
                Self::DifferentAccount => "another account is already bound",
                Self::Unavailable => "private account directory unavailable",
                Self::UnexpectedRegistry => "unrecognized or incomplete account directory",
                Self::NotPrivate => "account storage is not private",
            })
        }
    }
    impl std::error::Error for AliasError {}
    impl From<rusqlite::Error> for AliasError {
        fn from(_: rusqlite::Error) -> Self {
            Self::Unavailable
        }
    }
    impl From<std::io::Error> for AliasError {
        fn from(_: std::io::Error) -> Self {
            Self::Unavailable
        }
    }
    fn is_uid(uid: &str) -> bool {
        (5..=24).contains(&uid.len())
            && uid.as_bytes()[0].is_ascii_alphanumeric()
            && uid
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'-')
            && uid.bytes().any(|c| c.is_ascii_digit())
    }
    fn inspect(path: &Path) -> Result<Option<fs::Metadata>> {
        match path.symlink_metadata() {
            Ok(m) => Ok(Some(m)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
    fn effective_uid() -> u32 {
        unsafe extern "C" {
            fn geteuid() -> u32;
        }
        // SAFETY: POSIX geteuid takes no arguments, has no failure convention and
        // returns the process effective uid_t (32 bits on these targets).
        unsafe { geteuid() }
    }
    fn root_owner(root: &Path) -> Result<u32> {
        let m = root.symlink_metadata()?;
        if !root.is_absolute() || !m.is_dir() || m.mode() & 0o700 != 0o700 || m.mode() & 0o002 != 0
        {
            return Err(AliasError::NotPrivate);
        }
        // Android may grant a private app GID write access on its own no-backup
        // root. Do not trust a shared group or any global write permission.
        if m.mode() & 0o020 != 0 && !(cfg!(target_os = "android") && m.gid() == m.uid()) {
            return Err(AliasError::NotPrivate);
        }
        // Effective UID, unlike /proc/self metadata ownership, is valid even for
        // non-debuggable Android processes. No credentials or account data queried.
        #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
        if m.uid() != effective_uid() {
            return Err(AliasError::NotPrivate);
        }
        Ok(m.uid())
    }
    fn check_dir(m: &fs::Metadata, uid: u32) -> Result<()> {
        if !m.is_dir() || m.uid() != uid || m.mode() & 0o777 != 0o700 {
            return Err(AliasError::NotPrivate);
        }
        Ok(())
    }
    fn check_file(m: &fs::Metadata, uid: u32) -> Result<()> {
        if !m.is_file() || m.nlink() != 1 || m.uid() != uid || m.mode() & 0o777 != 0o600 {
            return Err(AliasError::NotPrivate);
        }
        Ok(())
    }
    fn locked(dir: &Path, owner: u32, create: bool) -> Result<File> {
        let path = dir.join(LOCK);
        let file = if create {
            if inspect(&path)?.is_none() {
                // Do not add a new lock to an unknown or previously populated directory.
                if fs::read_dir(dir)?.next().is_some() && inspect(&path)?.is_none() {
                    return Err(AliasError::UnexpectedRegistry);
                }
            }
            match OpenOptions::new()
                .create_new(true)
                .read(true)
                .write(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(f) => f,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let m = path.symlink_metadata()?;
                    check_file(&m, owner)?;
                    OpenOptions::new().read(true).write(true).open(&path)?
                }
                Err(e) => return Err(e.into()),
            }
        } else {
            let Some(m) = inspect(&path)? else {
                // Directory initialization is serialized by the lock file. A
                // partially initialized directory is never a clean first use.
                return Err(AliasError::UnexpectedRegistry);
            };
            check_file(&m, owner)?;
            File::open(&path)?
        };
        let opened = file.metadata()?;
        check_file(&opened, owner)?;
        let linked = path.symlink_metadata()?;
        if linked.dev() != opened.dev() || linked.ino() != opened.ino() || !linked.is_file() {
            return Err(AliasError::UnexpectedRegistry);
        }
        // Locks can survive UI lifecycles, and an unrelated process can keep a
        // file descriptor open indefinitely. Bound total retries by elapsed
        // monotonic time, not a count of sleeps; never return a provisional alias.
        let deadline = Instant::now() + LOCK_BUDGET;
        loop {
            let result = if create {
                file.try_lock()
            } else {
                file.try_lock_shared()
            };
            match result {
                Ok(()) => return Ok(file),
                Err(std::fs::TryLockError::WouldBlock) => {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        return Err(AliasError::Unavailable);
                    }
                    std::thread::sleep(remaining.min(Duration::from_millis(7)));
                }
                Err(std::fs::TryLockError::Error(_)) => return Err(AliasError::Unavailable),
            }
            if Instant::now() >= deadline {
                return Err(AliasError::Unavailable);
            }
        }
    }
    const LOCK_BUDGET: Duration = Duration::from_millis(250);
    const SEALED: &[u8] = b"CU-ALIAS-REGISTERED-1";
    fn is_sealed(lock: &mut File) -> Result<bool> {
        let len = lock.metadata()?.len();
        if len == 0 {
            return Ok(false);
        }
        if len != SEALED.len() as u64 {
            return Err(AliasError::UnexpectedRegistry);
        }
        let mut marker = vec![0; SEALED.len()];
        lock.seek(SeekFrom::Start(0))?;
        lock.read_exact(&mut marker)?;
        if marker != SEALED {
            return Err(AliasError::UnexpectedRegistry);
        }
        Ok(true)
    }
    fn seal_lock(lock: &mut File) -> Result<()> {
        lock.seek(SeekFrom::Start(0))?;
        lock.write_all(SEALED)?;
        lock.sync_all()?;
        Ok(())
    }
    fn validate_contents(dir: &Path, owner: u32) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let e = entry?;
            let fname = e.file_name();
            if !matches!(fname.to_str(), Some(LOCK | DB | "aliases.sqlite-journal")) {
                return Err(AliasError::UnexpectedRegistry);
            }
            let m = e.path().symlink_metadata()?;
            check_file(&m, owner)?;
            // There is one row, no user-controlled attachments and no reason to
            // open a multi-megabyte registry or journal under this filename.
            if m.len() > 1024 * 1024 {
                return Err(AliasError::UnexpectedRegistry);
            }
        }
        Ok(())
    }
    fn open_existing(p: &Path, write: bool) -> Result<Connection> {
        let flags = if write {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        };
        let c = Connection::open_with_flags(
            p,
            flags | OpenFlags::SQLITE_OPEN_NOFOLLOW | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        c.busy_timeout(LOCK_BUDGET)?;
        c.execute_batch("PRAGMA trusted_schema=OFF;")?;
        Ok(c)
    }
    fn verify(c: &Connection, uid: &str) -> Result<[u8; 16]> {
        verify_one(c, Some(uid))
    }
    fn verify_one(c: &Connection, expected_uid: Option<&str>) -> Result<[u8; 16]> {
        if c.query_row("PRAGMA application_id", [], |r| r.get::<_, i64>(0))? != APP_ID
            || c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? != 1
        {
            return Err(AliasError::UnexpectedRegistry);
        }
        let actual = c
            .prepare("SELECT sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY name")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if actual.len() != 1 || actual[0] != DDL {
            return Err(AliasError::UnexpectedRegistry);
        }
        let mut q = c.prepare("SELECT slot,uid,alias FROM active_account LIMIT 2")?;
        let mut rows = q.query([])?;
        let Some(r) = rows.next()? else {
            return Err(AliasError::UnexpectedRegistry);
        };
        let slot: i64 = r.get(0)?;
        let id: String = r.get(1)?;
        let bytes: Vec<u8> = r.get(2)?;
        let binding: [u8; 16] = bytes
            .try_into()
            .map_err(|_| AliasError::UnexpectedRegistry)?;
        if rows.next()?.is_some() || slot != 1 || !is_uid(&id) || binding.iter().all(|b| *b == 0) {
            return Err(AliasError::UnexpectedRegistry);
        }
        if expected_uid.is_some_and(|uid| id != uid) {
            return Err(AliasError::DifferentAccount);
        }
        Ok(binding)
    }
    /// For an explicit, private "show ID" tap only. The returned identifier
    /// never goes to a route, log, clipboard, or ordinary Home screen.
    pub(crate) fn revealed_uid_for_verified_alias(
        root: &Path,
        binding: [u8; 16],
    ) -> Result<String> {
        let owner = root_owner(root)?;
        let dir = root.join(DIR);
        check_dir(
            &inspect(&dir)?.ok_or(AliasError::UnexpectedRegistry)?,
            owner,
        )?;
        let mut lock = locked(&dir, owner, false)?;
        if !is_sealed(&mut lock)? {
            return Err(AliasError::UnexpectedRegistry);
        }
        validate_contents(&dir, owner)?;
        let c = open_existing(&dir.join(DB), false)?;
        if verify_one(&c, None)? != binding {
            return Err(AliasError::DifferentAccount);
        }
        let uid: String = c.query_row(
            "SELECT uid FROM active_account WHERE slot=1 AND alias=?1",
            params![binding.as_slice()],
            |r| r.get(0),
        )?;
        if !is_uid(&uid) {
            return Err(AliasError::UnexpectedRegistry);
        }
        Ok(uid)
    }
    /// Looks up an already bound UID. Never creates or modifies any registry,
    /// never returns another account's alias, and never treats corruption as None.
    pub fn existing_binding(root: &Path, uid: &str) -> Result<Option<[u8; 16]>> {
        if !is_uid(uid) {
            return Err(AliasError::InvalidUid);
        }
        let owner = root_owner(root)?;
        let dir = root.join(DIR);
        let Some(metadata) = inspect(&dir)? else {
            return Ok(None);
        };
        check_dir(&metadata, owner)?;
        let mut lock = locked(&dir, owner, false)?;
        let _ = is_sealed(&mut lock)?;
        validate_contents(&dir, owner)?;
        let path = dir.join(DB);
        if inspect(&path)?.is_none() {
            return Err(AliasError::UnexpectedRegistry);
        }
        let c = open_existing(&path, false)?;
        verify(&c, uid).map(Some)
    }
    /// Use only from the one-shot, OS-verified offline unlock path. Return no
    /// student identifier. The sealed registry/shape/owner checks are at
    /// least as strict as those for a subsequent authenticated portal save.
    pub(crate) fn bound_after_system_unlock(root: &Path) -> Result<Option<[u8; 16]>> {
        let owner = root_owner(root)?;
        let dir = root.join(DIR);
        let Some(metadata) = inspect(&dir)? else {
            return Ok(None);
        };
        check_dir(&metadata, owner)?;
        let mut lock = locked(&dir, owner, false)?;
        if !is_sealed(&mut lock)? {
            return Err(AliasError::UnexpectedRegistry);
        }
        validate_contents(&dir, owner)?;
        let path = dir.join(DB);
        if inspect(&path)?.is_none() {
            return Err(AliasError::UnexpectedRegistry);
        }
        verify_one(&open_existing(&path, false)?, None).map(Some)
    }
    /// Final deregistration is deliberately unavailable until a fresh, exclusive
    /// reset has erased the account payload, PIN policy, and platform portal data.
    pub(crate) fn finish_confirmed_erasure(
        root: &Path,
        expected: [u8; 16],
        proof: &crate::private_services::ErasedProof,
    ) -> Result<()> {
        if !proof.authorizes(root, expected) {
            return Err(AliasError::DifferentAccount);
        }
        let owner = root_owner(root)?;
        let dir = root.join(DIR);
        check_dir(&dir.symlink_metadata()?, owner)?;
        if inspect(&dir.join(LOCK))?.is_none() || inspect(&dir.join(DB))?.is_none() {
            return Err(AliasError::UnexpectedRegistry);
        }
        let mut lock = locked(&dir, owner, true)?;
        if !is_sealed(&mut lock)? {
            return Err(AliasError::UnexpectedRegistry);
        }
        validate_contents(&dir, owner)?;
        if fs::read_dir(&dir)?.count() != 2
            || inspect(&dir.join("aliases.sqlite-journal"))?.is_some()
        {
            return Err(AliasError::UnexpectedRegistry);
        }
        {
            let c = open_existing(&dir.join(DB), false)?;
            if verify_one(&c, None)? != expected {
                return Err(AliasError::DifferentAccount);
            }
        }
        if !proof.authorizes(root, expected) {
            return Err(AliasError::DifferentAccount);
        }
        fs::remove_file(dir.join(DB))?;
        File::open(&dir)?.sync_all()?;
        fs::remove_file(dir.join(LOCK))?;
        fs::remove_dir(&dir)?;
        File::open(root)?.sync_all()?;
        Ok(())
    }
    /// Only after explicit approval of the binding in an official attendance
    /// review; pass an already-canonical UID. Subsequent matching calls are
    /// idempotent, and a different account cannot replace the first.
    pub fn bind_confirmed(root: &Path, uid: &str) -> Result<[u8; 16]> {
        if !is_uid(uid) {
            return Err(AliasError::InvalidUid);
        }
        let owner = root_owner(root)?;
        let dir = root.join(DIR);
        match DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => File::open(root)?.sync_all()?,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        };
        check_dir(&dir.symlink_metadata()?, owner)?;
        let mut lock = locked(&dir, owner, true)?;
        let sealed = is_sealed(&mut lock)?;
        validate_contents(&dir, owner)?;
        let path = dir.join(DB);
        if inspect(&path)?.is_some() {
            // Foreign UID or corrupt registry: read only; never repair/rebind it.
            let b = verify(&open_existing(&path, false)?, uid)?;
            if !sealed {
                seal_lock(&mut lock)?;
            }
            return Ok(b);
        }
        if sealed || inspect(&dir.join("aliases.sqlite-journal"))?.is_some() {
            return Err(AliasError::UnexpectedRegistry);
        }
        // create_new and mode 0600 before letting SQLite open the file.
        let durable = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)?;
        check_file(&durable.metadata()?, owner)?;
        let mut c = open_existing(&path, true)?;
        c.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;")?;
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(DDL)?;
        tx.pragma_update(None, "application_id", APP_ID)?;
        tx.pragma_update(None, "user_version", 1)?;
        tx.execute(
            "INSERT INTO active_account(slot,uid,alias) VALUES(1,?1,randomblob(16))",
            params![uid],
        )?;
        let b = verify(&tx, uid)?;
        tx.commit()?;
        drop(c);
        durable.sync_all()?;
        seal_lock(&mut lock)?;
        File::open(&dir)?.sync_all()?;
        Ok(b)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::fs::{symlink, PermissionsExt};
        use std::path::PathBuf;
        use std::sync::{
            atomic::{AtomicU64, Ordering},
            Arc, Barrier,
        };
        static N: AtomicU64 = AtomicU64::new(0);
        struct Temp(PathBuf);
        impl Temp {
            fn new() -> Self {
                let p = std::env::temp_dir().join(format!(
                    "cu-alias-test-{}-{}",
                    std::process::id(),
                    N.fetch_add(1, Ordering::Relaxed)
                ));
                DirBuilder::new().mode(0o700).create(&p).unwrap();
                Self(p)
            }
            fn registry(&self) -> PathBuf {
                self.0.join(DIR).join(DB)
            }
        }
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        #[test]
        fn first_lookup_is_read_only_and_invalid_strings_create_nothing() {
            let t = Temp::new();
            assert_eq!(existing_binding(&t.0, "TEST001"), Ok(None));
            for uid in [
                "-TEST1",
                "ABC",
                "TESTUSER",
                "test001",
                " TEST001",
                "TEST001\n",
                "名001A",
                "A123456789012345678901234",
            ] {
                assert_eq!(bind_confirmed(&t.0, uid), Err(AliasError::InvalidUid));
            }
            assert_eq!(fs::read_dir(&t.0).unwrap().count(), 0);
        }
        #[test]
        fn idempotent_restart_scoped_binary_alias_and_no_uid_in_names() {
            let t = Temp::new();
            let other = Temp::new();
            let a = bind_confirmed(&t.0, "EXAMPLE1").unwrap();
            assert_eq!(bind_confirmed(&t.0, "EXAMPLE1"), Ok(a));
            assert_eq!(existing_binding(&t.0, "EXAMPLE1"), Ok(Some(a)));
            assert_ne!(bind_confirmed(&other.0, "EXAMPLE1").unwrap(), a);
            assert_ne!(a, [0; 16]);
            let filenames = fs::read_dir(t.0.join(DIR))
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect::<Vec<_>>();
            assert_eq!(filenames.len(), 2);
            assert!(filenames.iter().all(|n| n == DB || n == LOCK));
            assert_eq!(t.registry().metadata().unwrap().mode() & 0o777, 0o600);
        }
        #[test]
        fn another_student_cannot_claim_or_repair_an_existing_workspace() {
            let t = Temp::new();
            let a = bind_confirmed(&t.0, "TEST001").unwrap();
            let before = fs::read(t.registry()).unwrap();
            assert_eq!(
                existing_binding(&t.0, "TEST002"),
                Err(AliasError::DifferentAccount)
            );
            assert_eq!(
                bind_confirmed(&t.0, "TEST002"),
                Err(AliasError::DifferentAccount)
            );
            assert_eq!(fs::read(t.registry()).unwrap(), before);
            assert_eq!(existing_binding(&t.0, "TEST001"), Ok(Some(a)));
        }
        #[test]
        fn wrong_database_and_deleted_registry_cannot_silently_rebind() {
            let t = Temp::new();
            bind_confirmed(&t.0, "TEST001").unwrap();
            let c = Connection::open(t.registry()).unwrap();
            c.execute_batch("CREATE TABLE unrelated_extra(x)").unwrap();
            drop(c);
            let before = fs::read(t.registry()).unwrap();
            assert_eq!(
                bind_confirmed(&t.0, "TEST002"),
                Err(AliasError::UnexpectedRegistry)
            );
            assert_eq!(fs::read(t.registry()).unwrap(), before);
            fs::remove_file(t.registry()).unwrap();
            assert_eq!(
                existing_binding(&t.0, "TEST001"),
                Err(AliasError::UnexpectedRegistry)
            );
            assert_eq!(
                bind_confirmed(&t.0, "TEST002"),
                Err(AliasError::UnexpectedRegistry)
            );
            assert!(!t.registry().exists());
        }
        #[test]
        fn private_modes_symlinks_and_foreign_registry_files_fail_closed() {
            let t = Temp::new();
            let t2 = Temp::new();
            let link = t2.registry();
            bind_confirmed(&t.0, "TEST001").unwrap();
            fs::set_permissions(t.registry(), fs::Permissions::from_mode(0o644)).unwrap();
            assert_eq!(
                existing_binding(&t.0, "TEST001"),
                Err(AliasError::NotPrivate)
            );
            fs::set_permissions(t.registry(), fs::Permissions::from_mode(0o600)).unwrap();
            DirBuilder::new()
                .mode(0o700)
                .create(t2.0.join(DIR))
                .unwrap();
            symlink(t.registry(), &link).unwrap();
            assert!(bind_confirmed(&t2.0, "TEST002").is_err());
            assert!(!t2.0.join(DIR).join(LOCK).exists());
            let alien = t.0.join(DIR).join("foreign");
            fs::write(&alien, b"unchanged").unwrap();
            assert_eq!(
                bind_confirmed(&t.0, "TEST001"),
                Err(AliasError::UnexpectedRegistry)
            );
            assert_eq!(fs::read(alien).unwrap(), b"unchanged");
            let unsafe_root = Temp::new();
            fs::set_permissions(&unsafe_root.0, fs::Permissions::from_mode(0o777)).unwrap();
            assert_eq!(
                bind_confirmed(&unsafe_root.0, "TEST001"),
                Err(AliasError::NotPrivate)
            );
        }
        #[test]
        fn independent_process_lock_bounded_for_lookup_and_bind_without_data_changes() {
            use std::process::{Command, Stdio};
            use std::sync::mpsc;
            const CHILD_ENV: &str = "CU_TEMP_ALIAS_FIXTURE_LOCK_HOLDER_ONLY";
            if let Some(root) = std::env::var_os(CHILD_ENV) {
                // Separate OS process and independent open file description.
                let root = PathBuf::from(root);
                let lock = File::options()
                    .read(true)
                    .write(true)
                    .open(root.join(DIR).join(LOCK))
                    .unwrap();
                lock.try_lock().unwrap();
                fs::write(root.join("holder-ready"), b"fixture").unwrap();
                // Parent closes the pipe even if a preceding assertion unwinds.
                let mut buf = [0u8; 1];
                let _ = std::io::stdin().read(&mut buf);
                return;
            }
            let t = Temp::new();
            let a = bind_confirmed(&t.0, "TEST001").unwrap();
            let row = cu_store::AttendanceInput {
                name: "Synthetic Physics",
                code: "TEST",
                attended: 2,
                total: 3,
            };
            let mut academic = cu_store::ScopedStore::open_private(&t.0, a).unwrap();
            academic.commit_attendance(a, &[("TEST", row)], 9).unwrap();
            let rows = academic.summaries(a).unwrap();
            drop(academic);
            let dbpath = fs::read_dir(&t.0)
                .unwrap()
                .map(|e| e.unwrap().path())
                .find(|p| p.extension().is_some_and(|x| x == "db"))
                .unwrap();
            let bytes = fs::read(&dbpath).unwrap();
            let registry = fs::read(t.registry()).unwrap();
            let name="account_alias::implementation::tests::independent_process_lock_bounded_for_lookup_and_bind_without_data_changes";
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name, "--quiet"])
                .env(CHILD_ENV, &t.0)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            let start = Instant::now();
            while !t.0.join("holder-ready").is_file() {
                assert!(
                    start.elapsed() < Duration::from_secs(5) && child.try_wait().unwrap().is_none()
                );
                std::thread::sleep(Duration::from_millis(5));
            }
            let (tx, rx) = mpsc::channel();
            let mut workers = Vec::new();
            for write in [false, true] {
                let root = t.0.clone();
                let tx = tx.clone();
                workers.push(std::thread::spawn(move || {
                    let started = Instant::now();
                    let result = if write {
                        bind_confirmed(&root, "TEST002").map(Some)
                    } else {
                        existing_binding(&root, "TEST001")
                    };
                    let _ = tx.send((result, started.elapsed()));
                }));
            }
            // A blocking-lock regression cannot hang the test suite: release the
            // child lock first on either successful result or deadline exhaustion.
            let deadline = Instant::now() + Duration::from_millis(850);
            let received = (0..2)
                .map(|_| rx.recv_timeout(deadline.saturating_duration_since(Instant::now())))
                .collect::<Vec<_>>();
            drop(child.stdin.take());
            assert!(child.wait().unwrap().success());
            for w in workers {
                w.join().unwrap();
            }
            for record in received {
                let (result, elapsed) = record.expect("registry failed to bound its lock wait");
                assert_eq!(result, Err(AliasError::Unavailable));
                assert!(
                    elapsed < Duration::from_millis(850),
                    "registry remained blocked: {elapsed:?}"
                );
            }
            assert_eq!(fs::read(t.registry()).unwrap(), registry);
            assert_eq!(fs::read(dbpath).unwrap(), bytes);
            assert_eq!(existing_binding(&t.0, "TEST001"), Ok(Some(a)));
            assert_eq!(
                existing_binding(&t.0, "TEST002"),
                Err(AliasError::DifferentAccount)
            );
            assert_eq!(
                cu_store::ScopedStore::open_private(&t.0, a)
                    .unwrap()
                    .summaries(a)
                    .unwrap(),
                rows
            );
        }
        #[test]
        fn parallel_same_and_foreign_confirmations_choose_one_binding() {
            let t = Temp::new();
            let barrier = Arc::new(Barrier::new(8));
            let mut hs = Vec::new();
            for i in 0..8 {
                let b = barrier.clone();
                let path = t.0.clone();
                hs.push(std::thread::spawn(move || {
                    let id = if i % 2 == 0 { "TEST001" } else { "TEST002" };
                    b.wait();
                    (id, bind_confirmed(&path, id))
                }));
            }
            let results = hs
                .into_iter()
                .map(|h| h.join().unwrap())
                .collect::<Vec<_>>();
            let (_, a) = results.iter().find(|(_, r)| r.is_ok()).unwrap();
            let winner = results.iter().find(|(_, r)| r.is_ok()).unwrap().0;
            for (uid, res) in &results {
                assert_eq!(
                    res,
                    if *uid == winner {
                        a
                    } else {
                        &Err(AliasError::DifferentAccount)
                    }
                );
            }
            assert_eq!(
                existing_binding(&t.0, winner),
                a.as_ref().map(|b| Some(*b)).map_err(|e| *e)
            );
        }
    }
}

#[cfg(not(unix))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AliasError {
    Unavailable,
}
#[cfg(not(unix))]
impl std::fmt::Display for AliasError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("private POSIX file protections unavailable")
    }
}
#[cfg(not(unix))]
impl std::error::Error for AliasError {}
#[cfg(not(unix))]
pub fn bind_confirmed(_: &std::path::Path, _: &str) -> Result<[u8; 16], AliasError> {
    Err(AliasError::Unavailable)
}
#[cfg(not(unix))]
pub fn existing_binding(_: &std::path::Path, _: &str) -> Result<Option<[u8; 16]>, AliasError> {
    Err(AliasError::Unavailable)
}

#[cfg(not(unix))]
pub(crate) fn bound_after_system_unlock(
    _: &std::path::Path,
) -> Result<Option<[u8; 16]>, AliasError> {
    Err(AliasError::Unavailable)
}

#[cfg(not(unix))]
pub(crate) fn finish_confirmed_erasure(
    _: &std::path::Path,
    _: [u8; 16],
    _: &crate::private_services::ErasedProof,
) -> Result<(), AliasError> {
    Err(AliasError::Unavailable)
}
