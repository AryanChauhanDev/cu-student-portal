//! The offline reader never creates, imports, resets or upgrades a database.
//! An alias alone is not authority to open an account; callers first attest a
//! current authenticated, unlocked device session. Existing writes use a
//! different, explicit transaction path.
use crate::{verify_schema, Error, Result, ScopedStore, Store};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use std::time::Duration;
impl ScopedStore {
    pub fn open_existing_read_only(root: &Path, binding: [u8; 16]) -> Result<Self> {
        Self::open_confirmed(root, binding, false)
    }
    /// Existing, schema-checked account only: never create/migrate on edit or delete.
    pub fn open_existing_read_write(root: &Path, binding: [u8; 16]) -> Result<Self> {
        Self::open_confirmed(root, binding, true)
    }
    fn open_confirmed(root: &Path, binding: [u8; 16], writable: bool) -> Result<Self> {
        if binding == [0; 16] || !root.is_absolute() {
            return Err(Error::Invalid("unverified storage context"));
        }
        let key = binding
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let p = root.join(format!("academic-{key}.db"));
        if !p.symlink_metadata().is_ok_and(|m| m.file_type().is_file()) {
            return Err(Error::Invalid("no readable confirmed academic database"));
        }
        let c = Connection::open_with_flags(
            p,
            (if writable {
                OpenFlags::SQLITE_OPEN_READ_WRITE
            } else {
                OpenFlags::SQLITE_OPEN_READ_ONLY
            }) | OpenFlags::SQLITE_OPEN_NOFOLLOW
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        c.busy_timeout(Duration::from_millis(250))?;
        c.execute_batch(if writable {
            "PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;"
        } else {
            "PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;"
        })?;
        let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if v != 2 {
            return Err(Error::Schema(
                "offline reader refuses an unknown or unmigrated database",
            ));
        }
        verify_schema(&c, 2)?;
        Ok(Self {
            store: Store(c),
            binding,
            cuims_only: false,
        })
    }
}
