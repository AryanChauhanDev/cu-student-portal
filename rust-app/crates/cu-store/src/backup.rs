//! Portable, explicitly requested exports only. Mirrors the pinned backup
//! envelope using established RustCrypto primitives, never device or login keys.
use crate::{Error, Result, ScopedStore};
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use pbkdf2::pbkdf2_hmac;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::collections::BTreeMap;
use zeroize::Zeroizing;
const MAX_JSON: usize = 16 * 1024 * 1024;
const MAX_FILE: usize = 24 * 1024 * 1024;
const ITER: u32 = 600_000;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestoreReceipt {
    pub added: usize,
    pub existing: usize,
    pub skipped: usize,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SubjectRow {
    name: String,
    #[serde(default)]
    code: String,
    #[serde(default = "three")]
    credits: i64,
    #[serde(default)]
    teacher: String,
    #[serde(default)]
    leaves: i64,
    #[serde(default)]
    base_attended: i64,
    #[serde(default)]
    base_total: i64,
    #[serde(default)]
    source: String,
}
fn three() -> i64 {
    3
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SlotRow {
    subject: String,
    #[serde(default)]
    subject_code: String,
    day: i64,
    start_min: i64,
    end_min: i64,
    #[serde(default)]
    room: String,
    #[serde(default)]
    teacher: String,
    #[serde(default)]
    teacher_code: String,
    #[serde(default)]
    group: String,
    #[serde(rename = "type", default)]
    kind: String,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MarkRow {
    subject: String,
    #[serde(default)]
    subject_code: String,
    name: String,
    marks: f64,
    max_marks: f64,
    #[serde(default)]
    date: String,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GradeRow {
    semester: i64,
    subject_name: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    grade: String,
    #[serde(default)]
    grade_point: Option<f64>,
    #[serde(default)]
    credits: Option<i64>,
}
#[derive(Serialize, Deserialize)]
struct ModuleRow {
    #[serde(
        rename = "cuObservedZeroV1",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    observed_zero: Option<String>,
    #[serde(
        rename = "cuReportedDuePaiseV1",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    due_paise: Option<u64>,
    kind: String,
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    amount: Option<f64>,
    #[serde(default)]
    paid: Option<f64>,
    #[serde(default)]
    status: String,
}
#[derive(Serialize, Deserialize)]
struct AcademicBackup {
    app: String,
    version: i64,
    #[serde(default)]
    exported_at: i64,
    #[serde(default, deserialize_with = "bounded_rows")]
    subjects: Vec<SubjectRow>,
    #[serde(default, deserialize_with = "bounded_rows")]
    slots: Vec<SlotRow>,
    #[serde(default, deserialize_with = "bounded_rows")]
    assessments: Vec<MarkRow>,
    #[serde(default, deserialize_with = "bounded_rows")]
    results: Vec<GradeRow>,
    #[serde(default, deserialize_with = "bounded_rows")]
    modules: Vec<ModuleRow>,
}
fn bounded_rows<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<T>, D::Error> {
    struct Rows<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Rows<T> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a bounded list of academic records")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> std::result::Result<Vec<T>, A::Error> {
            let mut r = Vec::new();
            while r.len() < 50_000 {
                match seq.next_element()? {
                    Some(x) => r.push(x),
                    None => return Ok(r),
                }
            }
            if seq.next_element::<serde::de::IgnoredAny>()?.is_some() {
                Err(serde::de::Error::custom("too many academic records"))
            } else {
                Ok(r)
            }
        }
    }
    d.deserialize_seq(Rows(std::marker::PhantomData))
}
struct CappedJson(Zeroizing<Vec<u8>>);
impl std::io::Write for CappedJson {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if buf.len() > MAX_JSON.saturating_sub(self.0.len()) {
            return Err(std::io::Error::other("academic document exceeds limit"));
        }
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl AcademicBackup {
    fn check(&self) -> Result<()> {
        if self.app != "cu-student-portal" || self.version != 1 {
            return Err(Error::Invalid("unknown academic backup format"));
        }
        if [
            self.subjects.len(),
            self.slots.len(),
            self.assessments.len(),
            self.results.len(),
            self.modules.len(),
        ]
        .into_iter()
        .sum::<usize>()
            > 50_000
        {
            return Err(Error::Invalid(
                "academic backup exceeds supported record count",
            ));
        }
        Ok(())
    }
}
fn decode_json(text: &[u8]) -> Result<AcademicBackup> {
    if text.len() > MAX_JSON {
        return Err(Error::Invalid("academic backup exceeds supported size"));
    }
    let item: AcademicBackup = serde_json::from_slice(text)
        .map_err(|_| Error::Invalid("invalid academic backup document"))?;
    item.check()?;
    Ok(item)
}
fn cipher(phrase: &str, salt: &[u8]) -> Aes256Gcm {
    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2_hmac::<Sha256>(phrase.as_bytes(), salt, ITER, &mut *key);
    Aes256Gcm::new_from_slice(key.as_slice()).expect("fixed AES-256 key size")
}
fn seal(data: &[u8], passphrase: &str) -> Result<String> {
    if passphrase.len() > 4096 || passphrase.trim().encode_utf16().count() < 12 {
        return Err(Error::Invalid(
            "export requires a passphrase of at least 12 characters",
        ));
    }
    if data.len() > MAX_JSON {
        return Err(Error::Invalid("academic backup exceeds supported size"));
    }
    let mut prefix = [0u8; 28];
    getrandom::getrandom(&mut prefix)
        .map_err(|_| Error::Invalid("secure randomness unavailable"))?;
    let encrypted = cipher(passphrase, &prefix[..16])
        .encrypt(Nonce::from_slice(&prefix[16..]), data)
        .map_err(|_| Error::Invalid("backup encryption failed"))?;
    let mut packet = Vec::with_capacity(prefix.len() + encrypted.len());
    packet.extend_from_slice(&prefix);
    packet.extend_from_slice(&encrypted);
    Ok(serde_json::json!({"cuEncryptedV1":STANDARD.encode(packet)}).to_string())
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Envelope {
    cu_encrypted_v1: String,
}
fn open_document(file: &str, phrase: &str) -> Result<AcademicBackup> {
    if phrase.len() > 4096 {
        return Err(Error::Invalid("passphrase exceeds supported size"));
    }
    if file.len() > MAX_FILE {
        return Err(Error::Invalid("academic backup exceeds supported size"));
    }
    // An encrypted envelope must never be downgraded to a different document on error.
    #[derive(Default, Deserialize)]
    struct Shape {
        #[serde(rename = "cuEncryptedV1", default, deserialize_with = "present")]
        encrypted: bool,
    }
    fn present<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<bool, D::Error> {
        let _ = serde::de::IgnoredAny::deserialize(d)?;
        Ok(true)
    }
    // Inspect only the presence of the envelope key; do not materialize the
    // academic JSON as an additional recursive Value tree in memory. Null,
    // malformed and duplicate envelope keys cannot fall back to plaintext.
    let shape: Shape =
        serde_json::from_str(file).map_err(|_| Error::Invalid("invalid backup envelope"))?;
    if shape.encrypted {
        let envelope: Envelope =
            serde_json::from_str(file).map_err(|_| Error::Invalid("invalid backup envelope"))?;
        let bytes = STANDARD
            .decode(envelope.cu_encrypted_v1)
            .map_err(|_| Error::Invalid("invalid backup envelope encoding"))?;
        if bytes.len() < 44 || bytes.len() > MAX_JSON + 44 {
            return Err(Error::Invalid("invalid backup envelope size"));
        }
        let plaintext = Zeroizing::new(
            cipher(phrase, &bytes[..16])
                .decrypt(Nonce::from_slice(&bytes[16..28]), &bytes[28..])
                .map_err(|_| Error::Invalid("backup could not be authenticated"))?,
        );
        decode_json(&plaintext)
    } else {
        decode_json(file.as_bytes())
    }
}
/// A validated and (when encrypted) authenticated academic document. No writes
/// have occurred. Callers may verify this before creating a first academic DB.
pub struct PreparedAcademicBackup(AcademicBackup);
pub fn prepare_academic_backup(
    file: &str,
    phrase: &str,
    allow_legacy_plaintext: bool,
) -> Result<PreparedAcademicBackup> {
    if !allow_legacy_plaintext {
        if file.len() > MAX_FILE {
            return Err(Error::Invalid("academic backup exceeds supported size"));
        }
        // Requiring the exact encrypted envelope is separate from the explicitly
        // authorized legacy plain-JSON import path.
        serde_json::from_str::<Envelope>(file)
            .map_err(|_| Error::Invalid("encrypted backup envelope required"))?;
    }
    open_document(file, phrase).map(PreparedAcademicBackup)
}
fn lookup_parent(c: &Connection, name: &str, code: &str) -> Result<Option<i64>> {
    let code = code.trim();
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    let sql = if !code.is_empty() {
        "SELECT id FROM subjects WHERE trim(code)=? COLLATE NOCASE LIMIT 2"
    } else {
        "SELECT id FROM subjects WHERE trim(code)='' AND name=? COLLATE NOCASE LIMIT 2"
    };
    let mut q = c.prepare(sql)?;
    let ids = q
        .query_map([if !code.is_empty() { code } else { name }], |r| {
            r.get::<_, i64>(0)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(if ids.len() == 1 { Some(ids[0]) } else { None })
}
impl ScopedStore {
    pub fn export_encrypted_backup(
        &mut self,
        binding: [u8; 16],
        phrase: &str,
        at: i64,
    ) -> Result<String> {
        self.check(binding)?;
        if at <= 0 {
            return Err(Error::Invalid("missing export timestamp"));
        }
        if phrase.len() > 4096 || phrase.trim().encode_utf16().count() < 12 {
            return Err(Error::Invalid(
                "export requires a passphrase of at least 12 characters",
            ));
        }
        let tx = self.store.0.transaction()?;
        let count:i64=tx.query_row("SELECT (SELECT COUNT(*) FROM subjects)+(SELECT COUNT(*) FROM slots)+(SELECT COUNT(*) FROM assessments)+(SELECT COUNT(*) FROM semester_results)+(SELECT COUNT(*) FROM module_items)",[],|r|r.get(0))?;
        if count > 50_000 {
            return Err(Error::Invalid(
                "academic backup exceeds supported record count",
            ));
        }
        let text_bytes:i64=tx.query_row("SELECT (SELECT COALESCE(SUM(length(CAST(name||code||teacher||source AS BLOB))),0) FROM subjects)+(SELECT COALESCE(SUM(length(CAST(s.name AS BLOB))+length(CAST(s.code AS BLOB))+length(CAST(t.room||t.teacher||t.teacherCode||t.groupName||t.type AS BLOB))),0) FROM slots t JOIN subjects s ON t.subjectId=s.id)+(SELECT COALESCE(SUM(length(CAST(s.name AS BLOB))+length(CAST(s.code AS BLOB))+length(CAST(a.name||a.date AS BLOB))),0) FROM assessments a JOIN subjects s ON a.subjectId=s.id)+(SELECT COALESCE(SUM(length(CAST(subjectName||code||grade AS BLOB))),0) FROM semester_results)+(SELECT COALESCE(SUM(length(CAST(kind||title||body||date||status AS BLOB))),0) FROM module_items)",[],|r|r.get(0))?;
        if text_bytes > MAX_JSON as i64 {
            return Err(Error::Invalid("academic backup exceeds supported size"));
        }
        macro_rules! read {
            ($sql:literal,$f:expr) => {{
                let mut stmt = tx.prepare($sql)?;
                let rows = stmt
                    .query_map([], $f)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            }};
        }
        // Exactly the pinned format's five arrays. No profile, account binding,
        // attendance history, sync log, passwords, PINs, session cookies or keys.
        let data=AcademicBackup{
   app:"cu-student-portal".into(),version:1,exported_at:at,
   subjects:read!("SELECT name,code,credits,teacher,leaves,baseAttended,baseTotal,source FROM subjects ORDER BY id",|r|Ok(SubjectRow{name:r.get(0)?,code:r.get(1)?,credits:r.get(2)?,teacher:r.get(3)?,leaves:r.get(4)?,base_attended:r.get(5)?,base_total:r.get(6)?,source:r.get(7)?})),
   slots:read!("SELECT s.name,s.code,t.dayOfWeek,t.startMin,t.endMin,t.room,t.teacher,t.teacherCode,t.groupName,t.type FROM slots t JOIN subjects s ON s.id=t.subjectId ORDER BY t.id",|r|Ok(SlotRow{subject:r.get(0)?,subject_code:r.get(1)?,day:r.get(2)?,start_min:r.get(3)?,end_min:r.get(4)?,room:r.get(5)?,teacher:r.get(6)?,teacher_code:r.get(7)?,group:r.get(8)?,kind:r.get(9)?})),
   assessments:read!("SELECT s.name,s.code,a.name,a.marks,a.maxMarks,a.date FROM assessments a JOIN subjects s ON s.id=a.subjectId ORDER BY a.id",|r|Ok(MarkRow{subject:r.get(0)?,subject_code:r.get(1)?,name:r.get(2)?,marks:r.get(3)?,max_marks:r.get(4)?,date:r.get(5)?})),
   results:read!("SELECT semester,subjectName,code,grade,gradePoint,credits FROM semester_results ORDER BY id",|r|{let pt:f64=r.get(4)?;let cr:i64=r.get(5)?;Ok(GradeRow{semester:r.get(0)?,subject_name:r.get(1)?,code:r.get(2)?,grade:r.get(3)?,grade_point:Some(pt).filter(|p|(0.0..=10.0).contains(p)),credits:Some(cr).filter(|x|*x>=0)})}),
   modules:read!("SELECT kind,title,body,date,amount,paid,status,source FROM module_items ORDER BY id",|r|{let a:f64=r.get(4)?;let p:f64=r.get(5)?;let source:String=r.get(7)?;let(amount,paid,due_paise,_)=crate::fee_snapshot::fields(&source,a,p);let observed_zero=match(amount==Some(0.),paid==Some(0.)){(true,true)=>Some("ap".into()),(true,false)=>Some("a".into()),(false,true)=>Some("p".into()),_=>None};Ok(ModuleRow{kind:r.get(0)?,title:r.get(1)?,body:r.get(2)?,date:r.get(3)?,amount,paid,status:r.get(6)?,observed_zero,due_paise})}),
  };
        data.check()?;
        tx.commit()?;
        let mut plain = CappedJson(Zeroizing::new(Vec::new()));
        serde_json::to_writer(&mut plain, &data)
            .map_err(|_| Error::Invalid("academic export cannot fit or encode"))?;
        seal(&plain.0, phrase)
    }
    /// Only merge missing data into this verified workspace. A backup does not
    /// authenticate a student or carry authoritative CUIMS provenance.
    /// The caller must explicitly confirm the destination student before restore.
    pub fn merge_backup(
        &mut self,
        binding: [u8; 16],
        file: &str,
        phrase: &str,
        at: i64,
    ) -> Result<RestoreReceipt> {
        self.check_local_write(binding)?;
        if at <= 0 {
            return Err(Error::Invalid("missing import timestamp"));
        }
        let ready = prepare_academic_backup(file, phrase, true)?;
        self.merge_prepared_backup(binding, ready, at)
    }
    pub fn merge_prepared_backup(
        &mut self,
        binding: [u8; 16],
        ready: PreparedAcademicBackup,
        at: i64,
    ) -> Result<RestoreReceipt> {
        self.check_local_write(binding)?;
        if at <= 0 {
            return Err(Error::Invalid("missing import timestamp"));
        }
        let data = ready.0;
        let t = self
            .store
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut r = RestoreReceipt::default();
        let mut mapped: BTreeMap<(String, String), i64> = BTreeMap::new();
        fn key(name: &str, code: &str) -> (String, String) {
            (
                name.trim().to_ascii_lowercase(),
                code.trim().to_ascii_lowercase(),
            )
        }
        for s in data.subjects {
            let (name, code) = (s.name.trim(), s.code.trim());
            if name.is_empty()
                || name.len() > 512
                || code.len() > 512
                || s.teacher.len() > 512
                || !(0..=100).contains(&s.credits)
                || s.leaves < 0
                || s.base_attended < 0
                || s.base_total < s.base_attended
            {
                r.skipped += 1;
                continue;
            }
            let id = if let Some(id) = lookup_parent(&t, name, code)? {
                r.existing += 1;
                id
            } else {
                // Missing/ambiguous name is never evidence for renaming, upgrading a code or choosing someone else's subject.
                let collides:bool=t.query_row("SELECT EXISTS(SELECT 1 FROM subjects WHERE (?1<>'' AND trim(code)=?1 COLLATE NOCASE) OR (name=?2 COLLATE NOCASE AND (?1='' OR code='')))",params![code,name],|r|r.get(0))?;
                if collides {
                    r.skipped += 1;
                    continue;
                }
                t.execute("INSERT INTO subjects(name,code,credits,teacher,leaves,targetOverride,baseAttended,baseTotal,source,updatedAt) VALUES(?,?,?,?,?,NULL,?,?,'import',?)",params![name,code,s.credits,s.teacher,s.leaves,s.base_attended,s.base_total,at])?;
                r.added += 1;
                t.last_insert_rowid()
            };
            mapped.insert(key(name, code), id);
        }
        for x in data.slots {
            if !(1..=7).contains(&x.day)
                || x.start_min < 0
                || x.start_min >= x.end_min
                || x.end_min > 1440
            {
                r.skipped += 1;
                continue;
            }
            let Some(sid) = mapped.get(&key(&x.subject, &x.subject_code)) else {
                r.skipped += 1;
                continue;
            };
            let n=t.execute("INSERT INTO slots(subjectId,dayOfWeek,startMin,endMin,room,teacher,teacherCode,groupName,type,source,updatedAt) VALUES(?,?,?,?,?,?,?,?,?,'import',?) ON CONFLICT(dayOfWeek,startMin,subjectId) DO NOTHING",params![sid,x.day,x.start_min,x.end_min,x.room,x.teacher,x.teacher_code,x.group,x.kind,at])?;
            if n == 1 {
                r.added += 1
            } else {
                r.existing += 1
            }
        }
        for x in data.assessments {
            if x.name.trim().is_empty()
                || x.name.len() > 512
                || (!x.date.is_empty() && !crate::valid_date(&x.date))
                || !x.marks.is_finite()
                || !x.max_marks.is_finite()
                || x.marks < 0.0
                || x.max_marks <= 0.0
                || x.marks > x.max_marks
            {
                r.skipped += 1;
                continue;
            }
            let Some(sid) = mapped.get(&key(&x.subject, &x.subject_code)) else {
                r.skipped += 1;
                continue;
            };
            if t.query_row("SELECT EXISTS(SELECT 1 FROM assessments WHERE subjectId=?1 AND name=?2 COLLATE NOCASE AND (date=?3 OR date='' OR ?3=''))",params![sid,x.name,x.date],|r|r.get::<_,bool>(0))? {r.existing+=1;continue;}
            let n=t.execute("INSERT INTO assessments(subjectId,name,marks,maxMarks,date,type,source,updatedAt) VALUES(?,?,?,?,?,'Exam','import',?) ON CONFLICT(subjectId,name,date) DO NOTHING",params![sid,x.name,x.marks,x.max_marks,x.date,at])?;
            if n == 1 {
                r.added += 1
            } else {
                r.existing += 1
            }
        }
        for x in data.results {
            if !(1..=20).contains(&x.semester)
                || x.code.len() > 512
                || x.subject_name.len() > 512
                || x.grade.len() > 64
                || (x.grade.trim().is_empty() && x.grade_point.is_none())
                || x.subject_name.trim().is_empty()
                || x.grade_point.is_some_and(|v| !(0.0..=10.).contains(&v))
                || x.credits.is_some_and(|v| !(0..=100).contains(&v))
            {
                r.skipped += 1;
                continue;
            }
            let existing:Option<i64>=t.query_row("SELECT id FROM semester_results WHERE semester=?1 AND ((?2<>'' AND trim(code)=?2 COLLATE NOCASE) OR (subjectName=?3 COLLATE NOCASE AND (?2='' OR trim(code)=''))) LIMIT 1",params![x.semester,x.code.trim(),x.subject_name.trim()],|r|r.get(0)).optional()?;
            if existing.is_some() {
                r.existing += 1;
                continue;
            }
            t.execute("INSERT INTO semester_results(semester,subjectName,code,grade,gradePoint,credits,source,updatedAt) VALUES(?,?,?,?,?,?,'import',?)",params![x.semester,x.subject_name,x.code,x.grade,x.grade_point.unwrap_or(-1.),x.credits.unwrap_or(-1),at])?;
            r.added += 1
        }
        for x in data.modules {
            if ![
                "messages",
                "datesheet",
                "leaves",
                "notices",
                "fees",
                "hostel",
                "syllabus",
            ]
            .contains(&x.kind.as_str())
                || x.title.trim().is_empty()
                || x.title.len() > 512
                || x.body.len() > 32_768
                || x.date.len() > 512
                || x.status.len() > 512
                || x.amount.is_some_and(|v| !v.is_finite() || v < 0.)
                || x.paid.is_some_and(|v| !v.is_finite() || v < 0.)
                || x.due_paise
                    .is_some_and(|v| x.kind != "fees" || v > crate::fee_snapshot::MAX_PAISE)
            {
                r.skipped += 1;
                continue;
            }
            if t.query_row("SELECT EXISTS(SELECT 1 FROM module_items WHERE kind=? AND title=? COLLATE NOCASE AND date=?)",params![x.kind,x.title,x.date],|r|r.get::<_,bool>(0))? {r.existing+=1;continue}
            let mask = x.observed_zero.as_deref();
            let am = x
                .amount
                .filter(|n| *n > 0. || matches!(mask, Some("a" | "ap")));
            let paid = x
                .paid
                .filter(|n| *n > 0. || matches!(mask, Some("p" | "ap")));
            let source = if x.due_paise.is_some() {
                crate::fee_snapshot::Evidence {
                    receipt: None,
                    amount: am.is_some(),
                    paid: paid.is_some(),
                    due: x.due_paise,
                }
                .tag()
            } else {
                crate::manual::local_fee_source(true, am.is_some(), paid.is_some()).to_owned()
            };
            t.execute("INSERT INTO module_items(kind,title,body,date,amount,paid,status,extra,source,updatedAt) VALUES(?,?,?,?,?,?,?,'',?,?)",params![x.kind,x.title,x.body,x.date,am.unwrap_or(-1.),paid.unwrap_or(-1.),x.status,source,at])?;
            r.added += 1
        }
        if r.added > 0 {
            t.execute("INSERT INTO sync_log(at,source,detail,count) VALUES(?,'import','Academic backup merge',?)",params![at,r.added as i64])?;
        }
        t.commit()?;
        Ok(r)
    }
}
