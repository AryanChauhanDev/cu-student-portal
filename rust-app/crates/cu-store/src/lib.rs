//! Offline academic storage. Open only an application-owned database (or a
//! disposable Room fixture). No database discovery, network, or credential APIs.
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;
use std::time::Duration;

pub const ROOM_V2: &str = include_str!("../schema/room_v2.sql");
pub const ROOM_V1: &str = include_str!("../schema/room_v1.sql");
const ID_V1: &str = "86eefe59e0255c14ddcc869f3af6f11f";
const ID_V2: &str = "85ca904adcb851df88441c6add0b0b5b";

#[derive(Debug)]
pub enum Error {
    Sql(rusqlite::Error),
    Schema(&'static str),
    Invalid(&'static str),
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sql(e)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sql(e) => write!(f, "SQLite: {e}"),
            Self::Schema(s) | Self::Invalid(s) => f.write_str(s),
        }
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

// Compare token sequences rather than erasing all spaces: e.g. a quoted
// identifier containing a space must not match a different reference column.
fn ddl_tokens(sql: &str) -> Vec<String> {
    let mut it = sql.chars().peekable();
    let mut words = Vec::new();
    while let Some(c) = it.next() {
        if c.is_ascii_whitespace() {
            continue;
        }
        if c == '"' || c == '`' || c == '[' || c == char::from(39) {
            let end = if c == '[' { ']' } else { c };
            let mut value = String::new();
            while let Some(ch) = it.next() {
                if ch == end {
                    if end != ']' && it.peek() == Some(&end) {
                        it.next();
                        value.push(end);
                        continue;
                    }
                    break;
                }
                value.push(ch);
            }
            words.push(if c == char::from(39) {
                format!("lit:{value}")
            } else {
                format!("id:{}", value.to_ascii_lowercase())
            });
        } else if c.is_alphanumeric() || c == '_' {
            let mut word = String::from(c);
            while it.peek().is_some_and(|x| x.is_alphanumeric() || *x == '_') {
                word.push(it.next().unwrap());
            }
            words.push(format!("id:{}", word.to_ascii_lowercase()));
        } else {
            words.push(format!("p:{c}"));
        }
    }
    words
}
fn ddl(conn: &Connection) -> Result<BTreeMap<(String, String), Vec<String>>> {
    let mut q = conn.prepare("SELECT type,name,sql FROM sqlite_master WHERE name NOT GLOB 'sqlite_*' AND NOT (type='table' AND name='android_metadata')")?;
    let pairs = q
        .query_map([], |r| {
            let sql: String = r.get(2)?;
            Ok(((r.get(0)?, r.get(1)?), ddl_tokens(&sql)))
        })?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    Ok(pairs)
}
fn verify_schema(c: &Connection, version: i64) -> Result<()> {
    let (expected, hash) = match version {
        1 => (ROOM_V1, ID_V1),
        2 => (ROOM_V2, ID_V2),
        _ => return Err(Error::Schema("unsupported academic database version")),
    };
    let canonical = Connection::open_in_memory()?;
    canonical.execute_batch(expected)?;
    if ddl(&canonical)? != ddl(c)? {
        return Err(Error::Schema(
            "academic database structure differs from the reference",
        ));
    }
    let actual: Option<String> = c
        .query_row(
            "SELECT identity_hash FROM room_master_table WHERE id=42",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if actual.as_deref() != Some(hash) {
        return Err(Error::Schema("incorrect Room identity"));
    }
    if c.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(Error::Schema("database has dangling subject links"));
    }
    Ok(())
}
pub struct Store(Connection);
impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::prepare(Connection::open(path)?, true)
    }
    pub fn memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?, false)
    }
    fn prepare(mut c: Connection, disk: bool) -> Result<Self> {
        c.busy_timeout(Duration::from_secs(5))?;
        c.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
        {
            let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            match version {
                0 if ddl(&tx)?.is_empty() => tx.execute_batch(ROOM_V2)?,
                1 => {
                    verify_schema(&tx, 1)?;
                    tx.execute_batch(
                        "DROP INDEX index_subjects_code;
                         CREATE INDEX index_subjects_code ON subjects(code);
                         PRAGMA user_version=2;",
                    )?;
                    tx.execute(
                        "UPDATE room_master_table SET identity_hash=?1 WHERE id=42",
                        [ID_V2],
                    )?;
                }
                2 => {}
                _ => {
                    return Err(Error::Schema(
                        "refusing an unknown database; no tables were reset",
                    ))
                }
            }
            verify_schema(&tx, 2)?;
            tx.commit()?;
        }
        if disk {
            let mode: String = c.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
            if !mode.eq_ignore_ascii_case("wal") {
                return Err(Error::Schema("WAL unavailable"));
            }
        }
        c.execute_batch("PRAGMA synchronous=NORMAL")?;
        Ok(Self(c))
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttendanceInput<'a> {
    pub name: &'a str,
    pub code: &'a str,
    pub attended: i64,
    pub total: i64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectSummary {
    pub id: i64,
    pub name: String,
    pub code: String,
    pub attended: i64,
    pub total: i64,
    pub source: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    Portal,
    ManualMerge,
    ManualReplace,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttendanceMark {
    Present,
    Absent,
    Cancelled,
}

impl Store {
    pub fn summaries(&self) -> Result<Vec<SubjectSummary>> {
        let mut q=self.0.prepare("SELECT s.id,s.name,s.code,
          s.baseAttended + CASE WHEN s.source LIKE 'cuims-%' THEN 0 ELSE COALESCE(SUM(CASE WHEN r.status='P' THEN 1 ELSE 0 END),0) END,
          s.baseTotal + CASE WHEN s.source LIKE 'cuims-%' THEN 0 ELSE COALESCE(SUM(CASE WHEN r.status IN ('P','A') THEN 1 ELSE 0 END),0) END,s.source
          FROM subjects s LEFT JOIN attendance_records r ON s.id=r.subjectId GROUP BY s.id
          ORDER BY s.name COLLATE NOCASE,s.id")?;
        let rows = q
            .query_map([], |r| {
                Ok(SubjectSummary {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    code: r.get(2)?,
                    attended: r.get(3)?,
                    total: r.get(4)?,
                    source: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }
    /// Call only after the host has verified the user's account and import source.
    /// Last-sync means committed, positive section receipt; empty and failed batches never create one.
    pub fn import_attendance(
        &mut self,
        input: &[AttendanceInput<'_>],
        mode: ImportMode,
        at: i64,
    ) -> Result<usize> {
        let src = if mode == ImportMode::Portal {
            "cuims-webview"
        } else {
            "manual"
        };
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut changed = HashSet::new();
        for a in input {
            let name = a.name.trim();
            let code = a.code.trim();
            if name.is_empty() || a.attended < 0 || a.total < 0 || a.attended > a.total {
                return Err(Error::Invalid("invalid attendance row"));
            }
            let prior = if code.is_empty() {
                None
            } else {
                let mut q = tx.prepare(
                    "SELECT id FROM subjects WHERE trim(code)=? COLLATE NOCASE ORDER BY id LIMIT 2",
                )?;
                let ids = q
                    .query_map([code], |r| r.get::<_, i64>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                if ids.len() > 1 {
                    return Err(Error::Invalid("ambiguous course code"));
                }
                ids.first().copied()
            };
            let id = match prior {
                Some(id) => Some(id),
                None => {
                    let mut q=tx.prepare("SELECT id,code FROM subjects WHERE name=? COLLATE NOCASE AND (?='' OR code='') ORDER BY (code='') DESC,id LIMIT 2")?;
                    let ids = q
                        .query_map(params![name, code], |r| {
                            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                        })?
                        .collect::<rusqlite::Result<Vec<_>>>()?;
                    match ids.as_slice() {
                        [] => None,
                        [(id, _)] => Some(*id),
                        [(id, c), (_, c2)] if c.is_empty() && !c2.is_empty() => Some(*id),
                        _ => return Err(Error::Invalid("ambiguous course title")),
                    }
                }
            };
            let id = if let Some(id) = id {
                let (old_att, old_tot, old_src): (i64, i64, String) = tx.query_row(
                    "SELECT baseAttended,baseTotal,source FROM subjects WHERE id=?",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?;
                if mode != ImportMode::Portal && old_src.starts_with("cuims-") {
                    return Err(Error::Invalid(
                        "official attendance cannot be replaced manually",
                    ));
                }
                let exact = mode != ImportMode::ManualMerge;
                tx.execute("UPDATE subjects SET name=?1,code=CASE WHEN ?2='' THEN code ELSE ?2 END,baseAttended=?3,baseTotal=?4,source=?5,updatedAt=?6 WHERE id=?7",params![name,code,if exact{a.attended}else{old_att.max(a.attended)},if exact{a.total}else{old_tot.max(a.total)},src,at,id])?;
                id
            } else {
                tx.execute("INSERT INTO subjects(name,code,credits,teacher,leaves,targetOverride,baseAttended,baseTotal,source,updatedAt) VALUES(?,?,3,'',0,NULL,?,?,?,?)",params![name,code,a.attended,a.total,src,at])?;
                tx.last_insert_rowid()
            };
            if !changed.insert(id) {
                return Err(Error::Invalid("duplicate subject in attendance batch"));
            }
        }
        if !changed.is_empty() {
            tx.execute(
                "INSERT INTO sync_log(at,source,detail,count) VALUES(?,?,',Attendance,',?)",
                params![at, src, changed.len() as i64],
            )?;
        }
        tx.commit()?;
        Ok(changed.len())
    }
    pub fn last_attendance_sync(&self) -> Result<Option<(i64, i64)>> {
        Ok(self.0.query_row("SELECT at,count FROM sync_log WHERE count>0 AND detail LIKE '%,Attendance,%' ORDER BY at DESC,id DESC LIMIT 1",[],|r|Ok((r.get(0)?,r.get(1)?))).optional()?)
    }
    pub fn set_local_mark(
        &self,
        subject: i64,
        iso_date: &str,
        mark: AttendanceMark,
        at: i64,
    ) -> Result<()> {
        if !valid_date(iso_date) {
            return Err(Error::Invalid("expected a calendar date (YYYY-MM-DD)"));
        }
        let status = match mark {
            AttendanceMark::Present => "P",
            AttendanceMark::Absent => "A",
            AttendanceMark::Cancelled => "C",
        };
        let writes=self.0.execute("INSERT INTO attendance_records(subjectId,date,status,source,updatedAt) SELECT ?1,?2,?3,'manual',?4 FROM subjects WHERE id=?1 AND source NOT LIKE 'cuims-%'
          ON CONFLICT(subjectId,date) DO UPDATE SET status=excluded.status,source='manual',updatedAt=excluded.updatedAt",params![subject,iso_date,status,at])?;
        if writes != 1 {
            return Err(Error::Invalid(
                "record not found or official attendance is read-only",
            ));
        }
        Ok(())
    }
}
fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || b.iter()
            .enumerate()
            .any(|(i, c)| i != 4 && i != 7 && !c.is_ascii_digit())
    {
        return false;
    }
    let year = s[..4].parse::<u32>().unwrap();
    let month = s[5..7].parse::<u32>().unwrap();
    let day = s[8..].parse::<u32>().unwrap();
    let end = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        _ => 0,
    };
    year != 0 && day >= 1 && day <= end
}

/// Account isolation for verified CUIMS sync. The caller supplies the same
/// stable opaque binding after verified reauthentication. The untrusted UID
/// text, WebView input, and display name are never themselves binding values.
/// Use an app-private directory, not a Storage Access Framework export folder.
pub struct ScopedStore {
    store: Store,
    binding: [u8; 16],
    cuims_only: bool,
}
impl ScopedStore {
    pub fn open_private(accounts_dir: impl AsRef<Path>, binding: [u8; 16]) -> Result<Self> {
        if binding == [0; 16] {
            return Err(Error::Invalid("unverified account binding"));
        }
        let key = binding
            .iter()
            .map(|n| format!("{n:02x}"))
            .collect::<String>();
        let path = accounts_dir.as_ref().join(format!("academic-{key}.db"));
        Ok(Self {
            store: Store::open(path)?,
            binding,
            cuims_only: false,
        })
    }
    /// Verify the opaque binding without reading headers or rows.
    pub fn verify_scope(&self, binding: [u8; 16]) -> Result<()> {
        self.check(binding)
    }
    fn check(&self, binding: [u8; 16]) -> Result<()> {
        if self.binding != binding {
            return Err(Error::Invalid(
                "account changed; no data was read or changed",
            ));
        }
        Ok(())
    }
    fn check_local_write(&self, binding: [u8; 16]) -> Result<()> {
        self.check(binding)?;
        if self.cuims_only {
            return Err(Error::Invalid("local records cannot enter the CUIMS store"));
        }
        Ok(())
    }
    pub fn summaries(&self, binding: [u8; 16]) -> Result<Vec<SubjectSummary>> {
        self.check(binding)?;
        self.store.summaries()
    }
    pub fn commit_attendance(
        &mut self,
        binding: [u8; 16],
        rows: &[(&str, AttendanceInput<'_>)],
        at: i64,
    ) -> Result<BTreeSet<String>> {
        self.check(binding)?;
        if self.cuims_only && at <= 0 {
            return Err(Error::Invalid("unknown CUIMS attendance observation timestamp"));
        }
        let mut keys = BTreeSet::new();
        for (key, _) in rows {
            if key.trim().is_empty() || !keys.insert((*key).to_owned()) {
                return Err(Error::Invalid("missing or duplicate semantic receipt key"));
            }
        }
        let values = rows.iter().map(|(_, r)| r.clone()).collect::<Vec<_>>();
        let saved = self
            .store
            .import_attendance(&values, ImportMode::Portal, at)?;
        debug_assert_eq!(saved, keys.len());
        Ok(keys)
    }
}

mod fee_snapshot;
mod views;
pub use views::*;
mod sections;
pub use sections::*;

mod read_only;
mod cuims;
mod backup;
pub use backup::{prepare_academic_backup,PreparedAcademicBackup,RestoreReceipt};
mod manual;
pub use manual::*;
mod preferences;
pub use preferences::*;
mod paste;
pub use paste::{PasteReceipt, PasteRow, PasteSubject};

#[cfg(unix)] mod clear_records;
#[cfg(unix)] pub use clear_records::AcademicClearPlan;
