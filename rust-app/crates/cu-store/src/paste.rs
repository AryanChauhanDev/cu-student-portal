//! Merge explicitly reviewed local paste rows; never read or stamp a portal.
//! The caller has a non-sliding verified device lease for an existing store.
use crate::{valid_date, verify_schema, Error, Result, ScopedStore, Store};
use rusqlite::{params, Connection, OpenFlags, Transaction, TransactionBehavior};
use std::{path::Path, time::Duration};

#[derive(Clone, PartialEq)]
pub struct PasteSubject {
    pub title: String,
    pub code: String,
}

#[derive(Clone, PartialEq)]
pub enum PasteRow {
    Attendance {
        subject: PasteSubject,
        attended: u32,
        total: u32,
    },
    Slot {
        subject: PasteSubject,
        day: u8,
        start: u16,
        end: u16,
        teacher: String,
        teacher_code: String,
        group: String,
        room: String,
        class_type: String,
    },
    Assessment {
        subject: PasteSubject,
        title: String,
        earned: f64,
        maximum: f64,
    },
    Result {
        subject: PasteSubject,
        semester: u8,
        grade: String,
        points: Option<f64>,
        credits: Option<u16>,
    },
    Module {
        kind: String,
        title: String,
        date: String,
        details: String,
        amount: Option<f64>,
        paid: Option<f64>,
        due: Option<f64>,
        status: String,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PasteReceipt {
    pub added: usize,
    pub preserved: usize,
    pub missing_subject: usize,
}

fn field(value: &str, max: usize) -> bool {
    value.len() <= max && !value.chars().any(char::is_control)
}
fn label(value: &str, max: usize) -> bool {
    field(value, max) && !value.trim().is_empty()
}
fn optional_money(value: Option<f64>) -> bool {
    value.is_none_or(|value| value.is_finite() && value >= 0.0)
}
fn valid_subject(subject: &PasteSubject) -> bool {
    label(&subject.title, 512) && field(&subject.code, 64)
}
impl PasteRow {
    fn valid(&self) -> bool {
        match self {
            Self::Attendance {
                subject,
                attended,
                total,
            } => valid_subject(subject) && attended <= total,
            Self::Slot {
                subject,
                day,
                start,
                end,
                teacher,
                teacher_code,
                group,
                room,
                class_type,
            } => {
                valid_subject(subject)
                    && (1..=7).contains(day)
                    && start < end
                    && *end <= 1440
                    && [teacher, teacher_code, group, room, class_type]
                        .iter()
                        .all(|text| field(text, 512))
            }
            Self::Assessment {
                subject,
                title,
                earned,
                maximum,
            } => {
                valid_subject(subject)
                    && label(title, 512)
                    && earned.is_finite()
                    && maximum.is_finite()
                    && *maximum > 0.0
                    && *earned >= 0.0
                    && earned <= maximum
            }
            Self::Result {
                subject,
                semester,
                grade,
                points,
                credits,
            } => {
                valid_subject(subject)
                    && (1..=12).contains(semester)
                    && label(grade, 64)
                    && points.is_none_or(|value| (0.0..=10.0).contains(&value))
                    && credits.is_none_or(|value| value <= 100)
            }
            Self::Module {
                kind,
                title,
                date,
                details,
                amount,
                paid,
                due,
                status,
            } => {
                [
                    "datesheet",
                    "syllabus",
                    "notices",
                    "messages",
                    "fees",
                    "leaves",
                    "hostel",
                ]
                .contains(&kind.as_str())
                    && label(title, 512)
                    && field(details, 4096)
                    && field(status, 512)
                    && (date.is_empty() || valid_date(date))
                    && optional_money(*amount)
                    && optional_money(*paid)
                    && optional_money(*due)
                    && (kind == "fees" || (amount.is_none() && paid.is_none() && due.is_none()))
            }
        }
    }
}

fn fee_provenance(amount: bool, paid: bool) -> &'static str {
    match (amount, paid) {
        (false, false) => "paste:v1",
        (true, false) => "paste:fee:v1:a",
        (false, true) => "paste:fee:v1:p",
        (true, true) => "paste:fee:v1:ap",
    }
}

impl ScopedStore {
    /// Refuse a missing, symlinked or unmigrated database. This entry point
    /// does not create a namespace, a new database or a new account binding.
    pub fn open_existing_for_paste(root: &Path, binding: [u8; 16]) -> Result<Self> {
        if binding == [0; 16] || !root.is_absolute() {
            return Err(Error::Invalid("unverified local paste storage"));
        }
        let key: String = binding.iter().map(|byte| format!("{byte:02x}")).collect();
        let path = root.join(format!("academic-{key}.db"));
        if !path
            .symlink_metadata()
            .is_ok_and(|info| info.file_type().is_file())
        {
            return Err(Error::Invalid("no existing local account database"));
        }
        let db = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_NOFOLLOW
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        db.busy_timeout(Duration::from_millis(250))?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != 2 {
            return Err(Error::Schema(
                "local paste requires the existing Room v2 schema",
            ));
        }
        verify_schema(&db, 2)?;
        Ok(Self {
            store: Store(db),
            binding,
            cuims_only: false,
        })
    }

    /// Insert only missing local rows in a single transaction. A duplicate,
    /// official match, ambiguous course or SQL failure never mutates the
    /// previously saved record. No sync_log or profile fields are written.
    pub fn merge_reviewed_paste(
        &mut self,
        binding: [u8; 16],
        rows: &[PasteRow],
        at: i64,
    ) -> Result<PasteReceipt> {
        self.check_local_write(binding)?;
        if at <= 0 || rows.is_empty() || rows.len() > 200 || rows.iter().any(|row| !row.valid()) {
            return Err(Error::Invalid("invalid reviewed paste batch"));
        }
        let tx = self
            .store
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut receipt = PasteReceipt::default();
        for row in rows {
            match save(&tx, row, at)? {
                LocalWrite::Added => receipt.added += 1,
                LocalWrite::Preserved => receipt.preserved += 1,
                LocalWrite::MissingSubject => receipt.missing_subject += 1,
            }
        }
        tx.commit()?;
        Ok(receipt)
    }
}

enum LocalWrite {
    Added,
    Preserved,
    MissingSubject,
}
fn subject_matches(tx: &Transaction<'_>, subject: &PasteSubject) -> Result<Vec<i64>> {
    let tidy_code = subject.code.trim();
    let tidy_name = subject.title.trim();
    let mut query = tx.prepare(
        "SELECT id FROM subjects WHERE
         (trim(?1)<>'' AND trim(code)=?1 COLLATE NOCASE)
         OR (trim(name)=?2 COLLATE NOCASE AND (trim(code)='' OR trim(?1)=''))
         ORDER BY id LIMIT 2",
    )?;
    let rows = query
        .query_map(params![tidy_code, tidy_name], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
fn exactly_one(changes: usize) -> Result<LocalWrite> {
    if changes == 1 {
        Ok(LocalWrite::Added)
    } else {
        Err(Error::Invalid("local import write was not confirmed"))
    }
}
fn save(tx: &Transaction<'_>, row: &PasteRow, at: i64) -> Result<LocalWrite> {
    use crate::manual::exists;
    use PasteRow::*;
    match row {
        Attendance {
            subject,
            attended,
            total,
        } => {
            if !subject_matches(tx, subject)?.is_empty() {
                return Ok(LocalWrite::Preserved);
            }
            exactly_one(tx.execute("INSERT INTO subjects(name,code,credits,teacher,leaves,targetOverride,baseAttended,baseTotal,source,updatedAt)
                VALUES(?,?,-1,'',0,NULL,?,?,'paste:v1',?)",
                params![subject.title.trim(),subject.code.trim(),attended,total,at])?)
        }
        Slot {
            subject,
            day,
            start,
            end,
            teacher,
            teacher_code,
            group,
            room,
            class_type,
        } => {
            let keys = subject_matches(tx, subject)?;
            let [id] = keys.as_slice() else {
                return Ok(LocalWrite::MissingSubject);
            };
            if exists(tx,"SELECT EXISTS(SELECT 1 FROM slots WHERE subjectId=? AND dayOfWeek=? AND startMin=?)",
                params![id,day,start])? { return Ok(LocalWrite::Preserved); }
            exactly_one(tx.execute("INSERT INTO slots(subjectId,dayOfWeek,startMin,endMin,room,teacher,teacherCode,groupName,type,updatedAt,source)
                VALUES(?,?,?,?,?,?,?,?,?,?,'paste:v1')",
                params![id,day,start,end,room,teacher,teacher_code,group,class_type,at])?)
        }
        Assessment {
            subject,
            title,
            earned,
            maximum,
        } => {
            let keys = subject_matches(tx, subject)?;
            let [id] = keys.as_slice() else {
                return Ok(LocalWrite::MissingSubject);
            };
            if exists(tx,"SELECT EXISTS(SELECT 1 FROM assessments WHERE subjectId=? AND name=? COLLATE NOCASE)",
                params![id,title.trim()])? { return Ok(LocalWrite::Preserved); }
            exactly_one(tx.execute(
                "INSERT INTO assessments(subjectId,name,marks,maxMarks,date,type,updatedAt,source)
                VALUES(?,?,?,?,'','',?,'paste:v1')",
                params![id, title.trim(), earned, maximum, at],
            )?)
        }
        Result {
            subject,
            semester,
            grade,
            points,
            credits,
        } => {
            let (name, code) = (subject.title.trim(), subject.code.trim());
            if exists(tx,"SELECT EXISTS(SELECT 1 FROM semester_results WHERE semester=? AND
                ((?2<>'' AND trim(code)=?2 COLLATE NOCASE) OR (trim(subjectName)=?3 COLLATE NOCASE AND (?2='' OR trim(code)=''))))",
                params![semester,code,name])? { return Ok(LocalWrite::Preserved); }
            exactly_one(tx.execute("INSERT INTO semester_results(semester,subjectName,code,grade,gradePoint,credits,updatedAt,source)
                VALUES(?,?,?,?,?,?,?,'paste:v1')",
                params![semester,name,code,grade,points.unwrap_or(-1.0),credits.map(i64::from).unwrap_or(-1),at])?)
        }
        Module {
            kind,
            title,
            date,
            details,
            amount,
            paid,
            due,
            status,
        } => {
            if exists(tx,"SELECT EXISTS(SELECT 1 FROM module_items WHERE kind=? AND title=? COLLATE NOCASE AND date=?)",
                params![kind,title.trim(),date])? { return Ok(LocalWrite::Preserved); }
            // A known due balance is not a payment or a fee total.
            let extra = due.map_or_else(String::new, |value| format!("Local pasted due: {value}"));
            exactly_one(tx.execute("INSERT INTO module_items(kind,title,body,date,amount,paid,status,extra,source,updatedAt)
                VALUES(?,?,?,?,?,?,?,?,?,?)",
                params![kind,title.trim(),details,date,amount.unwrap_or(-1.0),paid.unwrap_or(-1.0),
                    status,extra,fee_provenance(amount.is_some(),paid.is_some()),at])?)
        }
    }
}
