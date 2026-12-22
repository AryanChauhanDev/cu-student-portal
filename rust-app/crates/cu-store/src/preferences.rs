//! Private preferences are per verified account. They are deliberately not in
//! the historical Room schema, portable academic export, or source of session
//! authority. A photo reference is an app-issued filename only, not a URL,
//! filesystem path, credential or automatically imported avatar.
use crate::{Error, Result};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::{path::Path, time::Duration};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSettings {
    pub name: String,
    pub course: String,
    pub section: String,
    pub mentor: String,
    pub photo_ref: Option<String>,
    pub dark: bool,
    pub target: u8,
    pub cgpa_hidden: bool,
    pub local_profile_ready: bool,
}
impl Default for ProfileSettings {
    fn default() -> Self {
        Self {
            name: String::new(),
            course: String::new(),
            section: String::new(),
            mentor: String::new(),
            photo_ref: None,
            dark: true,
            target: 75,
            cgpa_hidden: false,
            local_profile_ready: false,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionedSettings {
    pub revision: i64,
    pub settings: ProfileSettings,
}
pub struct ScopedPreferences {
    c: Connection,
    b: [u8; 16],
}
const DDL:&str="CREATE TABLE profile(slot INTEGER PRIMARY KEY CHECK(slot=1),revision INTEGER NOT NULL,name TEXT NOT NULL,course TEXT NOT NULL,section TEXT NOT NULL,mentor TEXT NOT NULL,photo TEXT,dark INTEGER NOT NULL,target INTEGER NOT NULL,hidden INTEGER NOT NULL,ready INTEGER NOT NULL)";
pub(crate) const OFFICIAL_DDL:&str="CREATE TABLE observed_profile(field TEXT PRIMARY KEY CHECK(field IN ('student_name','mentor_name','course','section')),value TEXT NOT NULL,observed_at INTEGER NOT NULL)";
pub(crate) const CGPA_DDL:&str="CREATE TABLE official_cgpa(slot INTEGER PRIMARY KEY CHECK(slot=1),value REAL NOT NULL CHECK(value>=0 AND value<=10),observed_at INTEGER NOT NULL CHECK(observed_at>0))";
fn valid(s: &ProfileSettings) -> bool {
    [&s.name, &s.course, &s.section, &s.mentor]
        .iter()
        .all(|x| x.len() <= 512 && !x.chars().any(char::is_control))
        && (1..=100).contains(&s.target)
        && s.photo_ref.as_deref().is_none_or(|s| {
            s.len() <= 80
                && s.len() >= 5
                && [".png", ".jpg", ".jpeg", ".webp"]
                    .iter()
                    .any(|x| s.ends_with(x))
                && s.as_bytes()[0].is_ascii_alphanumeric()
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                && !s.contains("..")
        })
}
impl ScopedPreferences {
    fn path(root: &Path, b: [u8; 16]) -> Result<std::path::PathBuf> {
        let md = std::fs::symlink_metadata(root)
            .map_err(|_| Error::Invalid("private settings directory unavailable"))?;
        if b == [0; 16] || !root.is_absolute() || !md.is_dir() {
            return Err(Error::Invalid("private verified scope required"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if md.mode() & 0o002 != 0
                || (md.mode() & 0o020 != 0
                    && !(cfg!(target_os = "android") && md.uid() == md.gid()))
            {
                return Err(Error::Invalid("settings directory is not private"));
            }
        }
        let key = b.iter().map(|n| format!("{n:02x}")).collect::<String>();
        Ok(root.join(format!("preferences-{key}.sqlite")))
    }
    fn validate_file(path: &Path, root: &Path) -> Result<bool> {
        let md = match std::fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(_) => return Err(Error::Invalid("private settings file unavailable")),
        };
        if !md.is_file() {
            return Err(Error::Invalid("settings path is not a regular file"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let root_md = root
                .symlink_metadata()
                .map_err(|_| Error::Invalid("private settings directory unavailable"))?;
            if md.nlink() != 1 || md.uid() != root_md.uid() || md.mode() & 0o077 != 0 {
                return Err(Error::Invalid("settings file is not private"));
            }
        }
        Ok(true)
    }
    fn validate_sidecars(path: &Path, db_exists: bool) -> Result<()> {
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut n = path.as_os_str().to_os_string();
            n.push(suffix);
            let m = match std::fs::symlink_metadata(&n) {
                Ok(m) => m,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => return Err(Error::Invalid("private preferences sidecar unavailable")),
            };
            if !db_exists || suffix != "-journal" || !m.is_file() {
                return Err(Error::Invalid("unrecognized preferences sidecar"));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                let main = path
                    .symlink_metadata()
                    .map_err(|_| Error::Invalid("preferences unavailable"))?;
                if m.nlink() != 1 || m.uid() != main.uid() || m.mode() & 0o077 != 0 {
                    return Err(Error::Invalid("preferences sidecar not private"));
                }
            }
        }
        Ok(())
    }
    fn check_layout(c: &Connection) -> Result<()> {
        let id: i64 = c.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let ddl = c
            .prepare("SELECT sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY name")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if id != 1129664561 || v != 1 || ddl != [OFFICIAL_DDL, CGPA_DDL, DDL] {
            return Err(Error::Schema(
                "unrecognized preferences layout; no reset performed",
            ));
        }
        Ok(())
    }
    /// No creating, migrating or resetting ordinary view-open operations.
    pub fn open_existing_read_only(root: &Path, b: [u8; 16]) -> Result<Option<Self>> {
        let path = Self::path(root, b)?;
        let exists = Self::validate_file(&path, root)?;
        Self::validate_sidecars(&path, exists)?;
        if !exists {
            return Ok(None);
        }
        // This implementation uses the default DELETE journal. Reject WAL/invalid
        // headers before opening, so viewing a foreign WAL database cannot create
        // a shared-memory sidecar. An in-flight first write fails closed.
        use std::io::Read;
        let mut hdr = [0u8; 20];
        std::fs::File::open(&path)
            .and_then(|mut f| f.read_exact(&mut hdr))
            .map_err(|_| Error::Invalid("private settings file incomplete or unreadable"))?;
        if &hdr[..16] != b"SQLite format 3\0" || hdr[18] != 1 || hdr[19] != 1 {
            return Err(Error::Schema("unexpected preferences storage format"));
        }
        let c = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_NOFOLLOW
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        c.busy_timeout(Duration::from_millis(250))?;
        c.execute_batch("PRAGMA trusted_schema=OFF")?;
        Self::check_layout(&c)?;
        Ok(Some(Self { c, b }))
    }
    /// Call only on an action needing a write, never on passive navigation.
    pub fn open_private(root: &Path, b: [u8; 16]) -> Result<Self> {
        let path = Self::path(root, b)?;
        let exists = Self::validate_file(&path, root)?;
        Self::validate_sidecars(&path, exists)?;
        let mut create = std::fs::OpenOptions::new();
        create.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            create.mode(0o600);
        }
        let new = match create.open(&path) {
            Ok(_) => true,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(_) => return Err(Error::Invalid("private settings unavailable")),
        };
        if !Self::validate_file(&path, root)? {
            return Err(Error::Invalid("private settings unavailable"));
        }
        let mut c = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_NOFOLLOW
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        c.busy_timeout(Duration::from_millis(250))?;
        c.execute_batch("PRAGMA trusted_schema=OFF;PRAGMA synchronous=FULL")?;
        let t = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if new {
            t.execute_batch(DDL)?;
            t.execute_batch(OFFICIAL_DDL)?;
            t.execute_batch(CGPA_DDL)?;
            t.execute_batch("PRAGMA application_id=1129664561;PRAGMA user_version=1")?;
        }
        Self::check_layout(&t)?;
        t.commit()?;
        Ok(Self { c, b })
    }
    fn verify(&self, b: [u8; 16]) -> Result<()> {
        if b != self.b {
            Err(Error::Invalid("account scope changed"))
        } else {
            Ok(())
        }
    }
    pub fn read(&self, b: [u8; 16]) -> Result<VersionedSettings> {
        self.verify(b)?;
        let s=self.c.query_row("SELECT revision,name,course,section,mentor,photo,dark,target,hidden,ready FROM profile WHERE slot=1",[],|r|Ok(VersionedSettings{revision:r.get(0)?,settings:ProfileSettings{name:r.get(1)?,course:r.get(2)?,section:r.get(3)?,mentor:r.get(4)?,photo_ref:r.get(5)?,dark:r.get(6)?,target:r.get(7)?,cgpa_hidden:r.get(8)?,local_profile_ready:r.get(9)?}})).optional()?;
        match s {
            Some(s) if s.revision > 0 && valid(&s.settings) => Ok(s),
            Some(_) => Err(Error::Invalid("invalid existing preferences")),
            None => Ok(VersionedSettings {
                revision: 0,
                settings: ProfileSettings::default(),
            }),
        }
    }
    pub fn save(
        &mut self,
        b: [u8; 16],
        expected: i64,
        s: &ProfileSettings,
        revision: i64,
    ) -> Result<()> {
        self.verify(b)?;
        if expected < 0 || revision <= expected || !valid(s) {
            return Err(Error::Invalid("invalid preference update"));
        }
        let tx = self
            .c
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let n = if expected == 0 {
            tx.execute("INSERT INTO profile(slot,revision,name,course,section,mentor,photo,dark,target,hidden,ready) VALUES(1,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(slot) DO NOTHING",params![revision,s.name,s.course,s.section,s.mentor,s.photo_ref,s.dark,s.target,s.cgpa_hidden,s.local_profile_ready])?
        } else {
            tx.execute("UPDATE profile SET revision=?,name=?,course=?,section=?,mentor=?,photo=?,dark=?,target=?,hidden=?,ready=? WHERE slot=1 AND revision=?",params![revision,s.name,s.course,s.section,s.mentor,s.photo_ref,s.dark,s.target,s.cgpa_hidden,s.local_profile_ready,expected])?
        };
        if n != 1 {
            return Err(Error::Invalid("preferences changed; refresh before saving"));
        }
        tx.commit()?;
        Ok(())
    }
}

/// Explicitly observed profile fields. A missing value never clears previously
/// saved profile or photo. This API is not evidence of a current CUIMS session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObservedProfile {
    pub student_name: String,
    pub mentor_name: String,
    pub course: String,
    pub section: String,
}
/// Matching visible and explicitly confirmed identities still require an existing
/// account registry lookup. This type stores only its alias, never the UID.
pub struct ConfirmedProfileScope(pub(crate) [u8; 16]);
impl ConfirmedProfileScope {
    pub fn from_verified_page(
        confirmed_uid: &str,
        visible_uid: &str,
        existing_binding: impl FnOnce(&str) -> Option<[u8; 16]>,
    ) -> Result<Self> {
        let u = confirmed_uid.as_bytes();
        if !(5..=24).contains(&u.len())
            || !u[0].is_ascii_alphanumeric()
            || !u
                .iter()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'-')
            || !u.iter().any(u8::is_ascii_digit)
            || confirmed_uid != visible_uid
        {
            return Err(Error::Invalid(
                "confirmed and visible student identities do not match",
            ));
        }
        existing_binding(confirmed_uid)
            .filter(|b| *b != [0; 16])
            .map(Self)
            .ok_or(Error::Invalid("no matching verified account binding"))
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileField {
    pub value: String,
    pub observed_at: i64,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OfficialProfile {
    pub student_name: Option<ProfileField>,
    pub mentor_name: Option<ProfileField>,
    pub course: Option<ProfileField>,
    pub section: Option<ProfileField>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileReceipt {
    pub at: i64,
    pub fields: Vec<&'static str>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSnapshot {
    pub manual: VersionedSettings,
    pub official: OfficialProfile,
    pub displayed: ProfileSettings,
}
fn bad_course(s: &str) -> bool {
    ["course code", "subject code", "credits", "grade"]
        .iter()
        .any(|x| s.eq_ignore_ascii_case(x))
}
pub(crate) fn profile_in(c: &Connection) -> Result<OfficialProfile> {
    let mut out = OfficialProfile::default();
    let mut q = c.prepare("SELECT field,value,observed_at FROM observed_profile")?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let name: String = r.get(0)?;
        let f = ProfileField {
            value: r.get(1)?,
            observed_at: r.get(2)?,
        };
        if f.value.trim().is_empty()
            || f.value.len() > 512
            || f.value.chars().any(char::is_control)
            || f.observed_at <= 0
        {
            return Err(Error::Invalid("invalid stored profile observation"));
        }
        let dest = match name.as_str() {
            "student_name" => &mut out.student_name,
            "mentor_name" => &mut out.mentor_name,
            "course" => &mut out.course,
            "section" => &mut out.section,
            _ => return Err(Error::Invalid("unrecognized stored profile field")),
        };
        *dest = Some(f);
    }
    Ok(out)
}
impl ScopedPreferences {
    /// Caller must have verified the origin, current document/identity and review.
    /// A raw UID supplied in a form is not evidence. No missing fields are forged.
    pub fn merge_verified_profile(
        &mut self,
        scope: &ConfirmedProfileScope,
        input: &ObservedProfile,
        at: i64,
    ) -> Result<ProfileReceipt> {
        self.verify(scope.0)?;
        merge_profile_in(&mut self.c, input, at)
    }
    /// Effective display is derived, never written over the user's local
    /// settings. Original local values and each official value/timestamp remain available.
    pub fn profile_snapshot(&self, b: [u8; 16]) -> Result<ProfileSnapshot> {
        self.verify(b)?;
        let tx = self.c.unchecked_transaction()?;
        let manual = self.read(b)?;
        let official = profile_in(&tx)?;
        tx.commit()?;
        let mut displayed = manual.settings.clone();
        let mv = official
            .mentor_name
            .as_ref()
            .map_or("", |v| v.value.as_str());
        if displayed.name.is_empty()
            || displayed.name.eq_ignore_ascii_case(&displayed.mentor)
            || displayed.name.eq_ignore_ascii_case(mv)
        {
            displayed.name = official
                .student_name
                .as_ref()
                .map_or(String::new(), |v| v.value.clone());
        }
        if displayed.mentor.is_empty() {
            displayed.mentor = mv.into();
        }
        if displayed.course.is_empty() || bad_course(&displayed.course) {
            displayed.course = official
                .course
                .as_ref()
                .map_or(String::new(), |v| v.value.clone());
        }
        if displayed.section.is_empty() {
            displayed.section = official
                .section
                .as_ref()
                .map_or(String::new(), |v| v.value.clone());
        }
        Ok(ProfileSnapshot {
            manual,
            official,
            displayed,
        })
    }
}

impl ScopedPreferences {
    /// For a separately identified, explicitly reported overall cumulative GPA.
    /// Never derive it from locally cached marks, semester GPA or guessed weights.
    pub fn merge_verified_cgpa(
        &mut self,
        scope: &ConfirmedProfileScope,
        cgpa: f64,
        at: i64,
    ) -> Result<()> {
        self.verify(scope.0)?;
        merge_cgpa_in(&mut self.c, cgpa, at)
    }
    pub fn verified_cgpa(&self, b: [u8; 16]) -> Result<Option<(f64, i64)>> {
        self.verify(b)?;
        cgpa_in(&self.c)
    }
}

pub(crate) fn merge_profile_in(
    c: &mut Connection, input: &ObservedProfile, at: i64,
) -> Result<ProfileReceipt> {
    if at <= 0
        || [
            &input.student_name,
            &input.mentor_name,
            &input.course,
            &input.section,
        ]
        .iter()
        .any(|s| s.len() > 512 || s.chars().any(char::is_control))
    {
        return Err(Error::Invalid("invalid profile observation"));
    }
    let t = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let prior = profile_in(&t)?;
    if [
        &prior.student_name,
        &prior.mentor_name,
        &prior.course,
        &prior.section,
    ]
    .into_iter()
    .flatten()
    .any(|f| f.observed_at >= at)
    {
        return Err(Error::Invalid("stale profile observation"));
    }
    let mentor = input.mentor_name.trim();
    let previous_mentor = prior.mentor_name.as_ref().map_or("", |x| x.value.as_str());
    let mut fields = Vec::new();
    for (key, val) in [
        ("student_name", input.student_name.trim()),
        ("mentor_name", mentor),
        ("course", input.course.trim()),
        ("section", input.section.trim()),
    ] {
        if val.is_empty()
            || (key == "student_name"
                && (val.eq_ignore_ascii_case(mentor)
                    || val.eq_ignore_ascii_case(previous_mentor)))
            || (key == "course" && bad_course(val))
        {
            continue;
        }
        t.execute("INSERT INTO observed_profile(field,value,observed_at) VALUES(?,?,?) ON CONFLICT(field) DO UPDATE SET value=excluded.value,observed_at=excluded.observed_at",params![key,val,at])?;
        fields.push(key);
    }
    if fields.is_empty() {
        return Err(Error::Invalid("no unambiguous observed profile fields"));
    }
    if !mentor.is_empty()
        && !fields.contains(&"student_name")
        && prior
            .student_name
            .as_ref()
            .is_some_and(|f| f.value.eq_ignore_ascii_case(mentor))
    {
        t.execute(
            "DELETE FROM observed_profile WHERE field='student_name'",
            [],
        )?;
    }
    t.commit()?;
    Ok(ProfileReceipt { at, fields })
}

pub(crate) fn merge_cgpa_in(c: &mut Connection, cgpa: f64, at: i64) -> Result<()> {
    if !cgpa.is_finite() || !(0.0..=10.0).contains(&cgpa) || at <= 0 {
        return Err(Error::Invalid("invalid observed cumulative GPA"));
    }
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let n=tx.execute("INSERT INTO official_cgpa(slot,value,observed_at) VALUES(1,?1,?2) ON CONFLICT(slot) DO UPDATE SET value=excluded.value,observed_at=excluded.observed_at WHERE official_cgpa.observed_at<excluded.observed_at",params![cgpa,at])?;
    if n != 1 {
        return Err(Error::Invalid("stale cumulative GPA observation"));
    }
    tx.commit()?;
    Ok(())
}

pub(crate) fn cgpa_in(c: &Connection) -> Result<Option<(f64, i64)>> {
    let row = c.query_row(
            "SELECT value,observed_at FROM official_cgpa WHERE slot=1",
            [],
            |r| Ok((r.get::<_, f64>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()?;
    if row.is_some_and(|(n, t)| t <= 0 || !n.is_finite() || !(0.0..=10.0).contains(&n)) {
        return Err(Error::Invalid("invalid stored cumulative GPA"));
    }
    Ok(row)
}
