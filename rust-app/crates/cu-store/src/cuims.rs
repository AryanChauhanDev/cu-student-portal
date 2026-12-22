//! An explicit, forward-only trust boundary for reviewed CUIMS data.
//!
//! Existing Room-format files may contain locally edited values even on rows
//! whose source labels say CUIMS (for example after optional-field merges).
//! Never promote such files or an imported receipt. A new, account-owned
//! namespace accepts only the typed verified-origin write paths.
use super::preferences::{cgpa_in, merge_cgpa_in, merge_profile_in, profile_in, CGPA_DDL, OFFICIAL_DDL};
use super::{
    ddl, ConfirmedProfileScope, Error, ObservedProfile, OfficialProfile, ProfileReceipt, Result,
    ScopedStore, Store, ID_V2, ROOM_V2,
};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::fs::{self, Metadata, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

const APPLICATION_ID: i64 = 0x43554f31; // CUO1
const OWNER_DDL: &str = "CREATE TABLE cuims_authority(slot INTEGER PRIMARY KEY CHECK(slot=1),binding BLOB NOT NULL CHECK(length(binding)=16))";

fn scope_path(root: &Path, binding: [u8; 16]) -> Result<(PathBuf, Metadata)> {
    let directory = root
        .symlink_metadata()
        .map_err(|_| Error::Invalid("private CUIMS directory unavailable"))?;
    if binding == [0; 16] || !root.is_absolute() || !directory.is_dir() {
        return Err(Error::Invalid("private verified CUIMS scope required"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if directory.mode() & 0o002 != 0
            || (directory.mode() & 0o020 != 0
                && !(cfg!(target_os = "android") && directory.uid() == directory.gid()))
        {
            return Err(Error::Invalid("CUIMS directory is not private"));
        }
    }
    let key: String = binding.iter().map(|n| format!("{n:02x}")).collect();
    Ok((root.join(format!("cuims-{key}.sqlite")), directory))
}

fn private_regular(path: &Path, directory: &Metadata) -> Result<bool> {
    let meta = match path.symlink_metadata() {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(Error::Invalid("private CUIMS file unavailable")),
    };
    if !meta.is_file() {
        return Err(Error::Invalid("CUIMS path is not a regular file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 || meta.uid() != directory.uid() || meta.mode() & 0o077 != 0 {
            return Err(Error::Invalid("CUIMS file is not private"));
        }
    }
    Ok(true)
}

fn check_sidecars(path: &Path, directory: &Metadata, exists: bool) -> Result<()> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut side = path.as_os_str().to_os_string();
        side.push(suffix);
        if private_regular(Path::new(&side), directory)? && (suffix != "-journal" || !exists) {
            return Err(Error::Invalid("unexpected CUIMS SQLite sidecar"));
        }
    }
    Ok(())
}

fn initialise(connection: &Connection, binding: [u8; 16]) -> Result<()> {
    connection.execute_batch(ROOM_V2)?;
    connection.execute_batch(OWNER_DDL)?;
    connection.execute_batch(OFFICIAL_DDL)?;
    connection.execute_batch(CGPA_DDL)?;
    connection.execute_batch(&format!("PRAGMA application_id={APPLICATION_ID};"))?;
    connection.execute("INSERT INTO cuims_authority(slot,binding) VALUES(1,?)", [binding.as_slice()])?;
    Ok(())
}

fn verify(connection: &Connection, binding: [u8; 16]) -> Result<()> {
    let app: i64 = connection.query_row("PRAGMA application_id", [], |r| r.get(0))?;
    let version: i64 = connection.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if app != APPLICATION_ID || version != 2 {
        return Err(Error::Schema("unrecognized CUIMS namespace; old data not promoted"));
    }
    let expected = Connection::open_in_memory()?;
    initialise(&expected, binding)?;
    if ddl(connection)? != ddl(&expected)? {
        return Err(Error::Schema("CUIMS layout differs from its supported schema"));
    }
    let identity: String = connection.query_row(
        "SELECT identity_hash FROM room_master_table WHERE id=42",
        [],
        |r| r.get(0),
    )?;
    let owner: Vec<u8> = connection.query_row(
        "SELECT binding FROM cuims_authority WHERE slot=1",
        [],
        |r| r.get(0),
    )?;
    if identity != ID_V2 || owner != binding {
        return Err(Error::Schema("different or unverified CUIMS account store"));
    }
    if connection.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(Error::Schema("CUIMS store has dangling subject links"));
    }
    // Defence in depth, not the origin proof: these labels only have meaning
    // inside the independent, owner-bound store. An unsupported row fails
    // closed rather than participating in a join with observed records.
    let unexpectedly_mixed: bool = connection.query_row(
        "SELECT EXISTS(
             SELECT id FROM subjects WHERE source NOT IN ('cuims-webview','portal-course-no-attendance')
             UNION ALL SELECT id FROM attendance_records
             UNION ALL SELECT id FROM slots WHERE source!='cuims-webview'
             UNION ALL SELECT id FROM assessments WHERE source!='cuims-webview'
             UNION ALL SELECT id FROM semester_results WHERE source!='cuims-webview'
             UNION ALL SELECT id FROM module_items WHERE
                (kind='fees' AND source NOT GLOB 'cuims-webview:fee:v2:*')
                OR (kind!='fees' AND (source!='cuims-webview' OR kind NOT IN ('syllabus','datesheet','notices','messages','leaves','hostel')))
             UNION ALL SELECT id FROM sync_log WHERE source!='cuims-webview'
         )",
        [],
        |r| r.get(0),
    )?;
    if unexpectedly_mixed {
        return Err(Error::Schema("unexpected local or imported row in the CUIMS store"));
    }
    Ok(())
}

fn check_header(path: &Path) -> Result<()> {
    let mut header = [0u8; 20];
    fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut header))
        .map_err(|_| Error::Invalid("CUIMS store incomplete or unreadable"))?;
    if &header[..16] != b"SQLite format 3\0" || header[18] != 1 || header[19] != 1 {
        return Err(Error::Schema("unexpected CUIMS SQLite format"));
    }
    Ok(())
}

impl ScopedStore {
    /// Only call after the existing live-origin, matching-identity review.
    /// There is no migration from mixed local/imported academic files.
    pub fn open_cuims_private(root: impl AsRef<Path>, binding: [u8; 16]) -> Result<Self> {
        Self::open_cuims_disk(root.as_ref(), binding, true)
    }

    /// The verified account lease is still a requirement at the caller.
    /// Before the first new live capture, an empty, nonpersistent projection
    /// conveys "not yet synced"; never materialise or open mixed legacy data.
    pub fn open_cuims_read_only(root: &Path, binding: [u8; 16]) -> Result<Self> {
        let c = match Self::existing_cuims_reader(root, binding)? {
            Some(c) => c,
            None => {
                let c = Connection::open_in_memory()?;
                initialise(&c, binding)?;
                c.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
                c
            }
        };
        Ok(Self { store: Store(c), binding, cuims_only: true })
    }

    /// An app-owned full-reset planner must still hold its own authorization
    /// and inode/timestamp guards. This check never opens an unrelated file,
    /// corrects the layout, creates storage or removes a sidecar.
    pub fn validate_cuims_file_for_reset(root: &Path, binding: [u8; 16]) -> Result<bool> {
        Ok(Self::existing_cuims_reader(root, binding)?.is_some())
    }

    fn existing_cuims_reader(root: &Path, binding: [u8; 16]) -> Result<Option<Connection>> {
        let (path, directory) = scope_path(root, binding)?;
        let exists = private_regular(&path, &directory)?;
        check_sidecars(&path, &directory, exists)?;
        if !exists {
            return Ok(None);
        }
        check_header(&path)?;
        let c = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        c.busy_timeout(Duration::from_millis(250))?;
        c.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
        verify(&c, binding)?;
        Ok(Some(c))
    }

    pub(crate) fn open_cuims_existing_write(root: &Path, binding: [u8; 16]) -> Result<Self> {
        Self::open_cuims_disk(root, binding, false)
    }

    fn open_cuims_disk(root: &Path, binding: [u8; 16], create: bool) -> Result<Self> {
        let (path, directory) = scope_path(root, binding)?;
        let exists = private_regular(&path, &directory)?;
        check_sidecars(&path, &directory, exists)?;
        let new = if !exists && create {
            let mut options = OpenOptions::new();
            options.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            match options.open(&path) {
                Ok(_) => true,
                // Another live writer may be initialising it. Header checks
                // below gate access until this file is complete.
                Err(e) if e.kind() == ErrorKind::AlreadyExists => false,
                Err(_) => return Err(Error::Invalid("cannot create private CUIMS store")),
            }
        } else if !exists {
            return Err(Error::Invalid("no existing verified CUIMS store"));
        } else {
            false
        };
        if !private_regular(&path, &directory)? {
            return Err(Error::Invalid("private CUIMS store disappeared"));
        }
        check_sidecars(&path, &directory, true)?;
        if !new {
            check_header(&path)?;
        }
        let mut c = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        c.busy_timeout(Duration::from_millis(250))?;
        c.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;")?;
        let journal: String = c.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
        if !journal.eq_ignore_ascii_case("delete") {
            return Err(Error::Schema("CUIMS store requires a private DELETE journal"));
        }
        c.execute_batch("PRAGMA synchronous=FULL;")?;
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if new {
            initialise(&tx, binding)?;
        }
        verify(&tx, binding)?;
        tx.commit()?;
        Ok(Self { store: Store(c), binding, cuims_only: true })
    }

    pub fn verify_cuims_scope(&self, binding: [u8; 16]) -> Result<()> {
        self.check(binding)?;
        if !self.cuims_only {
            return Err(Error::Invalid("mixed academic store is not the CUIMS projection"));
        }
        Ok(())
    }
    pub fn merge_cuims_profile(
        &mut self, scope: &ConfirmedProfileScope, profile: &ObservedProfile, at: i64,
    ) -> Result<ProfileReceipt> {
        self.verify_cuims_scope(scope.0)?;
        merge_profile_in(&mut self.store.0, profile, at)
    }
    pub fn cuims_profile(&self, binding: [u8; 16]) -> Result<OfficialProfile> {
        self.verify_cuims_scope(binding)?;
        profile_in(&self.store.0)
    }
    pub fn merge_cuims_cgpa(
        &mut self, scope: &ConfirmedProfileScope, cgpa: f64, at: i64,
    ) -> Result<()> {
        self.verify_cuims_scope(scope.0)?;
        merge_cgpa_in(&mut self.store.0, cgpa, at)
    }
    pub fn cuims_cgpa(&self, binding: [u8; 16]) -> Result<Option<(f64, i64)>> {
        self.verify_cuims_scope(binding)?;
        cgpa_in(&self.store.0)
    }
}
