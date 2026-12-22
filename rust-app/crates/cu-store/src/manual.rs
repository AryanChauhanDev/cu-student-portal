//! Versioned local editors. IDs never authorize updates by themselves.
//! All comparisons, source checks and writes run in one immediate transaction.
use crate::{valid_date, Error, Result, ScopedStore};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManualKind {
    Subject,
    Slot,
    Assessment,
    Result,
    Module,
}
impl ManualKind {
    fn table(self) -> &'static str {
        match self {
            Self::Subject => "subjects",
            Self::Slot => "slots",
            Self::Assessment => "assessments",
            Self::Result => "semester_results",
            Self::Module => "module_items",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowVersion {
    pub id: i64,
    pub updated_at: i64,
}
#[derive(Debug, Clone, PartialEq)]
pub enum ManualRecord {
    Subject {
        name: String,
        code: String,
        credits: i64,
        teacher: String,
        leaves: i64,
        target: Option<i64>,
        attended: i64,
        total: i64,
    },
    Slot {
        subject_id: i64,
        day: i64,
        start: i64,
        end: i64,
        room: String,
        teacher: String,
        teacher_code: String,
        group: String,
        kind: String,
    },
    Assessment {
        subject_id: i64,
        name: String,
        earned: f64,
        maximum: f64,
        date: String,
        kind: String,
    },
    Result {
        semester: i64,
        name: String,
        code: String,
        grade: Option<String>,
        points: Option<f64>,
        credits: Option<i64>,
    },
    Module {
        kind: String,
        title: String,
        body: String,
        date: String,
        amount: Option<f64>,
        paid: Option<f64>,
        status: String,
        extra: String,
    },
}
#[derive(Debug, Clone, PartialEq)]
pub struct ManualRow {
    pub version: RowVersion,
    pub record: ManualRecord,
}
impl ManualRecord {
    pub fn kind(&self) -> ManualKind {
        match self {
            Self::Subject { .. } => ManualKind::Subject,
            Self::Slot { .. } => ManualKind::Slot,
            Self::Assessment { .. } => ManualKind::Assessment,
            Self::Result { .. } => ManualKind::Result,
            Self::Module { .. } => ManualKind::Module,
        }
    }
    fn valid(&self) -> bool {
        fn text(s: &str, n: usize) -> bool {
            s.len() <= n
                && !s
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        }
        fn label(s: &str, n: usize) -> bool {
            text(s, n) && !s.trim().is_empty() && !s.chars().any(char::is_control)
        }
        fn short(s: &str) -> bool {
            s.len() <= 512 && !s.chars().any(char::is_control)
        }
        fn money(x: Option<f64>) -> bool {
            x.is_none_or(|n| n.is_finite() && n >= 0.0)
        }
        match self {
            Self::Subject {
                name,
                code,
                credits,
                teacher,
                leaves,
                target,
                attended,
                total,
            } => {
                label(name, 512)
                    && short(code)
                    && short(teacher)
                    && (0..=100).contains(credits)
                    && *leaves >= 0
                    && target.is_none_or(|n| (1..=100).contains(&n))
                    && *attended >= 0
                    && *total >= *attended
            }
            Self::Slot {
                subject_id,
                day,
                start,
                end,
                room,
                teacher,
                teacher_code,
                group,
                kind,
            } => {
                *subject_id > 0
                    && (1..=7).contains(day)
                    && *start >= 0
                    && *end > *start
                    && *end <= 1440
                    && [room, teacher, teacher_code, group, kind]
                        .iter()
                        .all(|s| short(s))
            }
            Self::Assessment {
                subject_id,
                name,
                earned,
                maximum,
                date,
                kind,
            } => {
                *subject_id > 0
                    && label(name, 512)
                    && earned.is_finite()
                    && maximum.is_finite()
                    && *maximum > 0.0
                    && *earned >= 0.0
                    && earned <= maximum
                    && (date.is_empty() || valid_date(date))
                    && short(kind)
            }
            Self::Result {
                semester,
                name,
                code,
                grade,
                points,
                credits,
            } => {
                (1..=20).contains(semester)
                    && label(name, 512)
                    && short(code)
                    && grade.as_deref().is_none_or(|s| label(s, 64))
                    && (grade.is_some() || points.is_some())
                    && points.is_none_or(|n| n.is_finite() && (0.0..=10.0).contains(&n))
                    && credits.is_none_or(|n| (0..=100).contains(&n))
            }
            Self::Module {
                kind,
                title,
                body,
                date,
                amount,
                paid,
                status,
                extra,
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
                    && text(body, 32_768)
                    && short(date)
                    && money(*amount)
                    && money(*paid)
                    && short(status)
                    && text(extra, 32768)
            }
        }
    }
}
pub(crate) fn local_source(s: &str) -> bool {
    crate::fee_snapshot::Evidence::parse(s).is_some_and(|e| e.receipt.is_none())
        || matches!(
            s,
            "manual"
                | "manual:subject:v1"
                | "import"
                | "manual:fee:v1:a"
                | "manual:fee:v1:p"
                | "manual:fee:v1:ap"
                | "import:fee:v1:a"
                | "import:fee:v1:p"
                | "import:fee:v1:ap"
                | "paste:v1"
                | "paste:fee:v1:a"
                | "paste:fee:v1:p"
                | "paste:fee:v1:ap"
        )
}
pub(crate) fn local_fee_source(import: bool, a: bool, p: bool) -> &'static str {
    match (import, a, p) {
        (false, false, false) => "manual",
        (false, true, false) => "manual:fee:v1:a",
        (false, false, true) => "manual:fee:v1:p",
        (false, true, true) => "manual:fee:v1:ap",
        (true, false, false) => "import",
        (true, true, false) => "import:fee:v1:a",
        (true, false, true) => "import:fee:v1:p",
        (true, true, true) => "import:fee:v1:ap",
    }
}
fn verify(c: &Connection, k: ManualKind, v: RowVersion) -> Result<()> {
    let row: Option<(String, i64)> = c
        .query_row(
            &format!("SELECT source,updatedAt FROM {} WHERE id=?", k.table()),
            [v.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if !matches!(row,Some((ref s,t)) if local_source(s)&&t==v.updated_at) {
        return Err(Error::Invalid(
            "record is missing, changed, or not locally editable",
        ));
    }
    Ok(())
}
fn child_guard(c: &Connection, id: i64) -> Result<()> {
    for t in ["slots", "assessments", "attendance_records"] {
        let mut q = c.prepare(&format!(
            "SELECT DISTINCT source FROM {t} WHERE subjectId=?"
        ))?;
        let mut rows = q.query([id])?;
        while let Some(r) = rows.next()? {
            if !local_source(&r.get::<_, String>(0)?) {
                return Err(Error::Invalid("subject has protected academic records"));
            }
        }
    }
    Ok(())
}
pub(crate) fn exists(c: &Connection, sql: &str, p: impl rusqlite::Params) -> Result<bool> {
    Ok(c.query_row(sql, p, |r| r.get(0))?)
}
impl ScopedStore {
    pub fn save_manual(
        &mut self,
        b: [u8; 16],
        expected: Option<RowVersion>,
        record: &ManualRecord,
        at: i64,
    ) -> Result<RowVersion> {
        self.check_local_write(b)?;
        if at <= 0 || !record.valid() {
            return Err(Error::Invalid("invalid editor input"));
        }
        let c = self
            .store
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = expected.map(|e| e.id);
        if let Some(v) = expected {
            verify(&c, record.kind(), v)?;
            if at <= v.updated_at {
                return Err(Error::Invalid("edit requires a newer revision"));
            }
            if record.kind() == ManualKind::Subject {
                child_guard(&c, v.id)?;
            }
        }
        let clash = |x| {
            if x {
                Err(Error::Invalid("matching academic record already exists"))
            } else {
                Ok(())
            }
        };
        let exclude = id.unwrap_or(-1);
        let n = match record {
            ManualRecord::Subject {
                name,
                code,
                credits,
                teacher,
                leaves,
                target,
                attended,
                total,
            } => {
                let (name, code) = (name.trim(), code.trim());
                clash(exists(&c,"SELECT EXISTS(SELECT 1 FROM subjects WHERE id<>? AND ((?2<>'' AND trim(code)=?2 COLLATE NOCASE) OR (trim(name)=?3 COLLATE NOCASE AND (?2='' OR trim(code)=''))))",params![exclude,code,name])?)?;
                if let Some(i) = id {
                    c.execute("UPDATE subjects SET name=?1,code=?2,credits=?3,teacher=?4,leaves=?5,targetOverride=?6,baseAttended=?7,baseTotal=?8,updatedAt=?9,source='manual:subject:v1' WHERE id=?10",params![name,code,credits,teacher,leaves,target,attended,total,at,i])?
                } else {
                    c.execute("INSERT INTO subjects(name,code,credits,teacher,leaves,targetOverride,baseAttended,baseTotal,updatedAt,source) VALUES(?,?,?,?,?,?,?,?,?,'manual:subject:v1')",params![name,code,credits,teacher,leaves,target,attended,total,at])?
                }
            }
            ManualRecord::Slot {
                subject_id,
                day,
                start,
                end,
                room,
                teacher,
                teacher_code,
                group,
                kind,
            } => {
                if let Some(i) = id {
                    c.execute("UPDATE slots SET subjectId=?,dayOfWeek=?,startMin=?,endMin=?,room=?,teacher=?,teacherCode=?,groupName=?,type=?,updatedAt=?,source='manual' WHERE id=?",params![subject_id,day,start,end,room,teacher,teacher_code,group,kind,at,i])?
                } else {
                    c.execute("INSERT INTO slots(subjectId,dayOfWeek,startMin,endMin,room,teacher,teacherCode,groupName,type,updatedAt,source) VALUES(?,?,?,?,?,?,?,?,?,?,'manual')",params![subject_id,day,start,end,room,teacher,teacher_code,group,kind,at])?
                }
            }
            ManualRecord::Assessment {
                subject_id,
                name,
                earned,
                maximum,
                date,
                kind,
            } => {
                clash(exists(&c,"SELECT EXISTS(SELECT 1 FROM assessments WHERE id<>? AND subjectId=? AND name=? COLLATE NOCASE AND (date=?4 OR date='' OR ?4=''))",params![exclude,subject_id,name.trim(),date])?)?;
                if let Some(i) = id {
                    c.execute("UPDATE assessments SET subjectId=?,name=?,marks=?,maxMarks=?,date=?,type=?,updatedAt=?,source='manual' WHERE id=?",params![subject_id,name.trim(),earned,maximum,date,kind,at,i])?
                } else {
                    c.execute("INSERT INTO assessments(subjectId,name,marks,maxMarks,date,type,updatedAt,source) VALUES(?,?,?,?,?,?,?,'manual')",params![subject_id,name.trim(),earned,maximum,date,kind,at])?
                }
            }
            ManualRecord::Result {
                semester,
                name,
                code,
                grade,
                points,
                credits,
            } => {
                clash(exists(&c,"SELECT EXISTS(SELECT 1 FROM semester_results WHERE id<>?1 AND semester=?2 AND ((?3<>'' AND trim(code)=?3 COLLATE NOCASE) OR (trim(subjectName)=?4 COLLATE NOCASE AND (?3='' OR trim(code)=''))))",params![exclude,semester,code.trim(),name.trim()])?)?;
                let vals = (
                    grade.as_deref().unwrap_or(""),
                    points.unwrap_or(-1.0),
                    credits.unwrap_or(-1),
                );
                if let Some(i) = id {
                    c.execute("UPDATE semester_results SET semester=?,subjectName=?,code=?,grade=?,gradePoint=?,credits=?,updatedAt=?,source='manual' WHERE id=?",params![semester,name.trim(),code.trim(),vals.0,vals.1,vals.2,at,i])?
                } else {
                    c.execute("INSERT INTO semester_results(semester,subjectName,code,grade,gradePoint,credits,updatedAt,source) VALUES(?,?,?,?,?,?,?,'manual')",params![semester,name.trim(),code.trim(),vals.0,vals.1,vals.2,at])?
                }
            }
            ManualRecord::Module {
                kind,
                title,
                body,
                date,
                amount,
                paid,
                status,
                extra,
            } => {
                clash(exists(&c,"SELECT EXISTS(SELECT 1 FROM module_items WHERE id<>? AND kind=? AND title=? COLLATE NOCASE AND date=?)",params![exclude,kind,title.trim(),date])?)?;
                let mut source =
                    local_fee_source(false, amount.is_some(), paid.is_some()).to_owned();
                if let Some(id) = id.filter(|_| kind == "fees") {
                    let (s, old_a, old_p): (String, f64, f64) = c.query_row(
                        "SELECT source,amount,paid FROM module_items WHERE id=?",
                        [id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )?;
                    let (old_a, old_p, old_due, _) = crate::fee_snapshot::fields(&s, old_a, old_p);
                    if old_due.is_some() && *amount == old_a && *paid == old_p {
                        source = crate::fee_snapshot::Evidence {
                            receipt: None,
                            amount: amount.is_some(),
                            paid: paid.is_some(),
                            due: old_due,
                        }
                        .tag();
                    }
                }
                let (a, p) = (amount.unwrap_or(-1.0), paid.unwrap_or(-1.0));
                if let Some(i) = id {
                    c.execute("UPDATE module_items SET kind=?,title=?,body=?,date=?,amount=?,paid=?,status=?,extra=?,source=?,updatedAt=? WHERE id=?",params![kind,title.trim(),body,date,a,p,status,extra,source,at,i])?
                } else {
                    c.execute("INSERT INTO module_items(kind,title,body,date,amount,paid,status,extra,source,updatedAt) VALUES(?,?,?,?,?,?,?,?,?,?)",params![kind,title.trim(),body,date,a,p,status,extra,source,at])?
                }
            }
        };
        if n != 1 {
            return Err(Error::Invalid("editor did not change exactly one row"));
        }
        let v = RowVersion {
            id: id.unwrap_or_else(|| c.last_insert_rowid()),
            updated_at: at,
        };
        c.commit()?;
        Ok(v)
    }
    pub fn delete_manual(&mut self, b: [u8; 16], kind: ManualKind, v: RowVersion) -> Result<()> {
        self.check_local_write(b)?;
        let c = self
            .store
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        verify(&c, kind, v)?;
        if kind == ManualKind::Subject {
            child_guard(&c, v.id)?;
        }
        if c.execute(&format!("DELETE FROM {} WHERE id=?", kind.table()), [v.id])? != 1 {
            return Err(Error::Invalid("missing record"));
        }
        c.commit()?;
        Ok(())
    }
    pub fn manual_rows(&self, b: [u8; 16], kind: ManualKind) -> Result<Vec<ManualRow>> {
        self.check(b)?;
        if self.cuims_only {
            return Ok(Vec::new());
        }
        let fields = match kind {
            ManualKind::Subject => {
                "name,code,credits,teacher,leaves,targetOverride,baseAttended,baseTotal"
            }
            ManualKind::Slot => {
                "subjectId,dayOfWeek,startMin,endMin,room,teacher,teacherCode,groupName,type"
            }
            ManualKind::Assessment => "subjectId,name,marks,maxMarks,date,type",
            ManualKind::Result => "semester,subjectName,code,grade,gradePoint,credits",
            ManualKind::Module => "kind,title,body,date,amount,paid,status,extra",
        };
        let mut q = self.store.0.prepare(&format!(
            "SELECT id,updatedAt,source,{fields} FROM {} ORDER BY id",
            kind.table()
        ))?;
        let mut rows = q.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let source: String = r.get(2)?;
            if !local_source(&source) {
                continue;
            }
            let record = match kind {
                ManualKind::Subject => ManualRecord::Subject {
                    name: r.get(3)?,
                    code: r.get(4)?,
                    credits: r.get(5)?,
                    teacher: r.get(6)?,
                    leaves: r.get(7)?,
                    target: r.get(8)?,
                    attended: r.get(9)?,
                    total: r.get(10)?,
                },
                ManualKind::Slot => ManualRecord::Slot {
                    subject_id: r.get(3)?,
                    day: r.get(4)?,
                    start: r.get(5)?,
                    end: r.get(6)?,
                    room: r.get(7)?,
                    teacher: r.get(8)?,
                    teacher_code: r.get(9)?,
                    group: r.get(10)?,
                    kind: r.get(11)?,
                },
                ManualKind::Assessment => ManualRecord::Assessment {
                    subject_id: r.get(3)?,
                    name: r.get(4)?,
                    earned: r.get(5)?,
                    maximum: r.get(6)?,
                    date: r.get(7)?,
                    kind: r.get(8)?,
                },
                ManualKind::Result => {
                    let g: String = r.get(6)?;
                    let p: f64 = r.get(7)?;
                    let c: i64 = r.get(8)?;
                    ManualRecord::Result {
                        semester: r.get(3)?,
                        name: r.get(4)?,
                        code: r.get(5)?,
                        grade: (!g.is_empty()).then_some(g),
                        points: (0.0..=10.0).contains(&p).then_some(p),
                        credits: (c >= 0).then_some(c),
                    }
                }
                ManualKind::Module => {
                    let (amount, paid, _, _) =
                        crate::fee_snapshot::fields(&source, r.get(7)?, r.get(8)?);
                    ManualRecord::Module {
                        kind: r.get(3)?,
                        title: r.get(4)?,
                        body: r.get(5)?,
                        date: r.get(6)?,
                        amount,
                        paid,
                        status: r.get(9)?,
                        extra: r.get(10)?,
                    }
                }
            };
            out.push(ManualRow {
                version: RowVersion {
                    id: r.get(0)?,
                    updated_at: r.get(1)?,
                },
                record,
            });
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalAttendanceRow {
    pub subject_id: i64,
    pub date: String,
    pub mark: crate::AttendanceMark,
    pub updated_at: i64,
}
impl ScopedStore {
    /// Local annotations are not authoritative portal class history. A single
    /// per-subject/date row is all the pinned schema can identify.
    pub fn local_attendance(&self, b: [u8; 16]) -> Result<Vec<LocalAttendanceRow>> {
        self.read_local_attendance(b, None)
    }
    pub fn local_attendance_for(
        &self,
        b: [u8; 16],
        subject: i64,
    ) -> Result<Vec<LocalAttendanceRow>> {
        self.read_local_attendance(b, Some(subject))
    }
    pub fn manual_subject_revision(&self, b: [u8; 16], id: i64) -> Result<Option<RowVersion>> {
        self.check(b)?;
        if self.cuims_only {
            return Ok(None);
        }
        let row: Option<(String, i64)> = self
            .store
            .0
            .query_row(
                "SELECT source,updatedAt FROM subjects WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(row
            .and_then(|(s, updated_at)| local_source(&s).then_some(RowVersion { id, updated_at })))
    }
    fn read_local_attendance(
        &self,
        b: [u8; 16],
        subject: Option<i64>,
    ) -> Result<Vec<LocalAttendanceRow>> {
        self.check(b)?;
        if self.cuims_only {
            return Ok(Vec::new());
        }
        let mut q=self.store.0.prepare("SELECT subjectId,date,status,updatedAt FROM attendance_records WHERE source='manual' AND (?1 IS NULL OR subjectId=?1) ORDER BY date DESC,id")?;
        let mut rows = q.query([subject])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let status: String = r.get(2)?;
            let mark = match status.as_str() {
                "P" => crate::AttendanceMark::Present,
                "A" => crate::AttendanceMark::Absent,
                "C" => crate::AttendanceMark::Cancelled,
                _ => return Err(Error::Invalid("unknown local attendance classification")),
            };
            out.push(LocalAttendanceRow {
                subject_id: r.get(0)?,
                date: r.get(1)?,
                mark,
                updated_at: r.get(3)?,
            });
        }
        Ok(out)
    }
    pub fn save_local_attendance(
        &mut self,
        b: [u8; 16],
        subject: i64,
        date: &str,
        mark: crate::AttendanceMark,
        expected: Option<i64>,
        at: i64,
    ) -> Result<()> {
        self.write_local_attendance(b, subject, None, date, mark, expected, at)
    }
    pub fn save_attendance_note(
        &mut self,
        b: [u8; 16],
        subject: RowVersion,
        date: &str,
        mark: crate::AttendanceMark,
        expected: Option<i64>,
        at: i64,
    ) -> Result<()> {
        self.write_local_attendance(
            b,
            subject.id,
            Some(subject.updated_at),
            date,
            mark,
            expected,
            at,
        )
    }
    fn write_local_attendance(
        &mut self,
        b: [u8; 16],
        subject: i64,
        parent_revision: Option<i64>,
        date: &str,
        mark: crate::AttendanceMark,
        expected: Option<i64>,
        at: i64,
    ) -> Result<()> {
        self.check_local_write(b)?;
        if at <= 0 || at <= expected.unwrap_or(0) || !valid_date(date) {
            return Err(Error::Invalid("invalid attendance revision or date"));
        }
        let t = self
            .store
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let parent: Option<(String, i64)> = t
            .query_row(
                "SELECT source,updatedAt FROM subjects WHERE id=?",
                [subject],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if !parent.is_some_and(|(source, rev)| {
            local_source(&source) && parent_revision.is_none_or(|expected| expected == rev)
        }) {
            return Err(Error::Invalid(
                "only locally editable subjects accept local attendance",
            ));
        }
        let status = match mark {
            crate::AttendanceMark::Present => "P",
            crate::AttendanceMark::Absent => "A",
            crate::AttendanceMark::Cancelled => "C",
        };
        let n = if let Some(rev) = expected {
            t.execute("UPDATE attendance_records SET status=?,updatedAt=? WHERE subjectId=? AND date=? AND source='manual' AND updatedAt=?",params![status,at,subject,date,rev])?
        } else {
            t.execute("INSERT INTO attendance_records(subjectId,date,status,source,updatedAt) VALUES(?,?,?,'manual',?) ON CONFLICT(subjectId,date) DO NOTHING",params![subject,date,status,at])?
        };
        if n != 1 {
            return Err(Error::Invalid(
                "attendance already exists, changed, or is protected",
            ));
        }
        t.commit()?;
        Ok(())
    }
}

/// Optional metadata from the legacy row, not proof the portal supplied it.
/// Previously imported subjects defaulted to three credits and zero leaves;
/// those indistinguishable defaults are not reported as observations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectInfo {
    pub id: i64,
    pub credits: Option<i64>,
    pub target: Option<i64>,
    pub leaves: Option<i64>,
    pub teacher: Option<String>,
    pub source: String,
}
impl ScopedStore {
    pub fn subject_info(&self, b: [u8; 16], subject_id: i64) -> Result<Option<SubjectInfo>> {
        self.check(b)?;
        Ok(self
            .store
            .0
            .query_row(
                "SELECT id,credits,targetOverride,leaves,teacher,source FROM subjects WHERE id=?",
                [subject_id],
                |r| {
                    let credits: i64 = r.get(1)?;
                    let target: Option<i64> = r.get(2)?;
                    let leaves: i64 = r.get(3)?;
                    let teacher: String = r.get(4)?;
                    let source: String = r.get(5)?;
                    if self.cuims_only {
                        return Ok(SubjectInfo {
                            id: r.get(0)?,
                            // This capture pipeline hasn't observed parent-subject
                            // credits/teacher/leaves/targets; Room defaults aren't facts.
                            credits: None, target: None, leaves: None, teacher: None, source,
                        });
                    }
                    let explicit = source == "manual:subject:v1";
                    Ok(SubjectInfo {
                        id: r.get(0)?,
                        credits: ((0..=100).contains(&credits) && (explicit || credits != 3))
                            .then_some(credits),
                        target: target.filter(|n| (1..=100).contains(n)),
                        leaves: (leaves >= 0 && (leaves != 0 || explicit)).then_some(leaves),
                        teacher: (!teacher.trim().is_empty()).then_some(teacher),
                        source,
                    })
                },
            )
            .optional()?)
    }
}
