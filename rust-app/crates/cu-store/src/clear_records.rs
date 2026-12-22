//! Positive, one-shot deletion of the seven existing academic tables only.
//! Profile, registration, app PIN, image and WebView storage are not opened.
use crate::{Error, Result, ScopedStore};
use rusqlite::{Connection, TransactionBehavior};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
const TABLES: [&str; 7] = [
    "subjects",
    "slots",
    "attendance_records",
    "assessments",
    "semester_results",
    "module_items",
    "sync_log",
];
fn counts(c: &Connection, cuims_only: bool) -> Result<[i64; 7]> {
    let mut rows = [0i64; 7];
    for (i, t) in TABLES.iter().enumerate() {
        rows[i] = c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))?;
    }
    if cuims_only {
        let gpa: i64 = c.query_row("SELECT count(*) FROM official_cgpa", [], |r| r.get(0))?;
        rows[4] = rows[4].checked_add(gpa).ok_or(Error::Invalid("row count overflow"))?;
    }
    Ok(rows)
}
#[cfg(unix)]
fn physical(p: &Path) -> Result<(u64, u64)> {
    let m = p
        .symlink_metadata()
        .map_err(|_| Error::Invalid("academic file unavailable"))?;
    if !m.is_file() || m.nlink() != 1 {
        return Err(Error::Invalid("ambiguous academic file"));
    }
    Ok((m.dev(), m.ino()))
}
#[cfg(unix)]
pub struct AcademicClearPlan {
    db: ScopedStore,
    path: PathBuf,
    file_id: (u64, u64),
    version: i64,
    rows: [i64; 7],
}
#[cfg(unix)]
impl AcademicClearPlan {
    pub fn prepare(root: &Path, alias: [u8; 16]) -> Result<Self> {
        Self::prepare_scope(root, alias, false)
    }
    /// Explicit review of only the CUIMS cache for this binding. The mixed
    /// historical store and verified profile identity are not opened or removed.
    pub fn prepare_cuims(root: &Path, alias: [u8; 16]) -> Result<Self> {
        Self::prepare_scope(root, alias, true)
    }
    fn prepare_scope(root: &Path, alias: [u8; 16], cuims_only: bool) -> Result<Self> {
        let key: String = alias.iter().map(|v| format!("{v:02x}")).collect();
        let path = root.join(if cuims_only { format!("cuims-{key}.sqlite") }
            else { format!("academic-{key}.db") });
        let file_id = physical(&path)?;
        let mut db = if cuims_only { ScopedStore::open_cuims_existing_write(root, alias)? }
            else { ScopedStore::open_existing_read_write(root, alias)? };
        let tx = db.store.0.transaction()?;
        let version = tx.query_row("PRAGMA data_version", [], |r| r.get(0))?;
        let rows = counts(&tx, cuims_only)?;
        tx.commit()?;
        if physical(&path)? != file_id {
            return Err(Error::Invalid("academic file changed"));
        }
        Ok(Self {
            db,
            path,
            file_id,
            version,
            rows,
        })
    }
    pub fn summary(&self) -> [i64; 7] {
        self.rows
    }
    /// The same connection observes other writers via SQLite data_version.
    /// Counts alone would miss an edit that left the number of rows unchanged.
    pub fn confirm(
        mut self,
        alias: [u8; 16],
        still_authorized: impl Fn() -> bool,
    ) -> Result<[i64; 7]> {
        self.db.verify_scope(alias)?;
        if !still_authorized() || physical(&self.path)? != self.file_id {
            return Err(Error::Invalid("clear no longer authorized"));
        }
        let cuims_only = self.db.cuims_only;
        let tx = self
            .db
            .store
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed: i64 = tx.query_row("PRAGMA data_version", [], |r| r.get(0))?;
        if changed != self.version || counts(&tx, cuims_only)? != self.rows || !still_authorized() {
            return Err(Error::Invalid("academic review changed"));
        }
        let mut actual = [0; 7];
        // Child rows first. No cascade can silently inflate or hide table-specific receipt counts.
        for i in [1usize, 2, 3, 4, 5, 6, 0] {
            actual[i] = i64::try_from(tx.execute(&format!("DELETE FROM {}", TABLES[i]), [])?)
                .map_err(|_| Error::Invalid("row count overflow"))?;
        }
        if cuims_only {
            let gpa = i64::try_from(tx.execute("DELETE FROM official_cgpa", [])?)
                .map_err(|_| Error::Invalid("row count overflow"))?;
            actual[4] = actual[4].checked_add(gpa).ok_or(Error::Invalid("row count overflow"))?;
        }
        if actual != self.rows
            || counts(&tx, cuims_only)? != [0; 7]
            || physical(&self.path)? != self.file_id
            || !still_authorized()
        {
            return Err(Error::Invalid("academic clear not confirmed"));
        }
        tx.commit()?;
        Ok(actual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };
    fn fixture() -> (PathBuf, PathBuf) {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cu-local-clear-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let db = ScopedStore::open_private(&dir, [7; 16]).unwrap();
        let c = &db.store.0;
        c.execute_batch(
            "INSERT INTO subjects VALUES(1,'Synthetic','FIX001',3,'',0,NULL,1,2,'manual',10);
        INSERT INTO slots VALUES(1,1,1,60,90,'','','','','class','manual',10);
        INSERT INTO attendance_records VALUES(1,1,'2026-12-01','Present','manual',10);
        INSERT INTO assessments VALUES(1,1,'Synthetic Test',0,5,'','Exam','manual',10);
        INSERT INTO semester_results VALUES(1,1,'Synthetic','FIX001','A',9,3,'manual',10);
        INSERT INTO module_items VALUES(1,'fees','Synthetic Fee','','',0,0,'','','manual',10);
        INSERT INTO sync_log VALUES(1,10,'manual','seed',1);",
        )
        .unwrap();
        drop(db);
        let path = dir.join(format!("academic-{}.db", "07".repeat(16)));
        (dir, path)
    }
    #[test]
    fn returns_table_counts_and_keeps_external_files_and_schema() {
        let (d, path) = fixture();
        let note = d.join("not-a-records-table");
        fs::write(&note, b"keep").unwrap();
        let p = AcademicClearPlan::prepare(&d, [7; 16]).unwrap();
        assert_eq!(p.summary(), [1; 7]);
        assert_eq!(p.confirm([7; 16], || true).unwrap(), [1; 7]);
        assert_eq!(counts(&Connection::open(&path).unwrap(), false).unwrap(), [0; 7]);
        assert!(ScopedStore::open_existing_read_only(&d, [7; 16]).is_ok());
        assert_eq!(fs::read(note).unwrap(), b"keep");
        let q = AcademicClearPlan::prepare(&d, [7; 16]).unwrap();
        assert_eq!(q.confirm([7; 16], || true).unwrap(), [0; 7]);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn interleaving_same_counts_wrong_scope_or_lost_authority_rolls_back() {
        let (d, path) = fixture();
        let p = AcademicClearPlan::prepare(&d, [7; 16]).unwrap();
        Connection::open(&path)
            .unwrap()
            .execute("UPDATE subjects SET teacher='changed' WHERE id=1", [])
            .unwrap();
        assert!(p.confirm([7; 16], || true).is_err());
        let p = AcademicClearPlan::prepare(&d, [7; 16]).unwrap();
        assert!(p.confirm([8; 16], || true).is_err());
        let p = AcademicClearPlan::prepare(&d, [7; 16]).unwrap();
        let calls = std::cell::Cell::new(0);
        assert!(p
            .confirm([7; 16], || {
                calls.set(calls.get() + 1);
                calls.get() < 3
            })
            .is_err());
        assert_eq!(counts(&Connection::open(&path).unwrap(), false).unwrap(), [1; 7]);
        fs::remove_dir_all(d).unwrap();
    }
}
