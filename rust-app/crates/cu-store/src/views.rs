//! Offline read models: missing denominators, grade points and credits stay
//! missing. None of these methods infer an official CGPA or contact the portal.
use crate::{Result, ScopedStore, Store};

#[derive(Debug, PartialEq, Clone)]
pub struct TimetableRow {
    pub id: i64,
    pub subject_id: i64,
    pub subject_name: String,
    pub subject_code: String,
    pub weekday: i64,
    pub start_min: i64,
    pub end_min: i64,
    pub teacher: String,
    pub teacher_code: String,
    pub room: String,
    pub group_name: String,
    pub kind: String,
    pub source: String,
}
#[derive(Debug, PartialEq, Clone)]
pub struct MarksRow {
    pub id: i64,
    pub subject_id: i64,
    pub subject_name: String,
    pub subject_code: String,
    pub assessment: String,
    pub earned: Option<f64>,
    pub maximum: Option<f64>,
    pub date: String,
    pub kind: String,
    pub source: String,
}
#[derive(Debug, PartialEq, Clone)]
pub struct ResultRow {
    pub id: i64,
    pub semester: i64,
    pub name: String,
    pub code: String,
    pub grade: Option<String>,
    pub points: Option<f64>,
    pub credits: Option<i64>,
    pub source: String,
}
#[derive(Debug, PartialEq, Clone)]
pub struct ModuleRow {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub date: String,
    pub amount: Option<f64>,
    pub paid: Option<f64>,
    pub reported_due_paise: Option<u64>,
    /// Only present when all rows in the current official receipt can be proven.
    pub current_fee_snapshot: Option<i64>,
    pub status: String,
    pub extra: String,
    pub source: String,
}
/// bd6 stores a missing fee and a measured zero with the same SQLite REAL
/// value. Persist per-field observation evidence in a namespaced source tag;
/// callers' legacy `extra` (which may contain arbitrary metadata) is untouched.
/// An unknown or malformed tag never attests to either zero.
pub(crate) fn fee_flags(tag: &str) -> (bool, bool) {
    match tag {
        "cuims-webview:fee-observed:v1:a"
        | "manual:fee:v1:a"
        | "import:fee:v1:a"
        | "paste:fee:v1:a" => (true, false),
        "cuims-webview:fee-observed:v1:p"
        | "manual:fee:v1:p"
        | "import:fee:v1:p"
        | "paste:fee:v1:p" => (false, true),
        "cuims-webview:fee-observed:v1:ap"
        | "manual:fee:v1:ap"
        | "import:fee:v1:ap"
        | "paste:fee:v1:ap" => (true, true),
        _ => (false, false),
    }
}
pub(crate) fn fee_source(a: bool, p: bool) -> &'static str {
    match (a, p) {
        (true, true) => "cuims-webview:fee-observed:v1:ap",
        (true, false) => "cuims-webview:fee-observed:v1:a",
        (false, true) => "cuims-webview:fee-observed:v1:p",
        (false, false) => "cuims-webview",
    }
}
pub(crate) fn observed_money(raw: f64, explicit: bool) -> Option<f64> {
    (raw.is_finite() && (raw > 0.0 || (raw == 0.0 && explicit))).then_some(raw)
}
impl Store {
    pub fn timetable(&self) -> Result<Vec<TimetableRow>> {
        let mut q=self.0.prepare("SELECT t.id,s.id,s.name,s.code,t.dayOfWeek,t.startMin,t.endMin,t.teacher,t.teacherCode,t.room,t.groupName,t.type,t.source FROM slots t JOIN subjects s ON t.subjectId=s.id ORDER BY t.dayOfWeek,t.startMin,s.name COLLATE NOCASE,t.id")?;
        let r = q
            .query_map([], |r| {
                Ok(TimetableRow {
                    id: r.get(0)?,
                    subject_id: r.get(1)?,
                    subject_name: r.get(2)?,
                    subject_code: r.get(3)?,
                    weekday: r.get(4)?,
                    start_min: r.get(5)?,
                    end_min: r.get(6)?,
                    teacher: r.get(7)?,
                    teacher_code: r.get(8)?,
                    room: r.get(9)?,
                    group_name: r.get(10)?,
                    kind: r.get(11)?,
                    source: r.get(12)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(r)
    }
    pub fn marks(&self) -> Result<Vec<MarksRow>> {
        let mut q=self.0.prepare("SELECT a.id,s.id,s.name,s.code,a.name,a.marks,a.maxMarks,a.date,a.type,a.source FROM assessments a JOIN subjects s ON a.subjectId=s.id ORDER BY a.date DESC,a.name,a.id")?;
        let r = q
            .query_map([], |r| {
                let m: f64 = r.get(5)?;
                let max: f64 = r.get(6)?;
                Ok(MarksRow {
                    id: r.get(0)?,
                    subject_id: r.get(1)?,
                    subject_name: r.get(2)?,
                    subject_code: r.get(3)?,
                    assessment: r.get(4)?,
                    earned: (m.is_finite() && m >= 0.0).then_some(m),
                    maximum: (max.is_finite() && max > 0.0).then_some(max),
                    date: r.get(7)?,
                    kind: {
                        let value: String = r.get(8)?;
                        if value.starts_with("cuims-assessment-v1:") {
                            "Exam".into()
                        } else {
                            value
                        }
                    },
                    source: r.get(9)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(r)
    }
    pub fn results(&self) -> Result<Vec<ResultRow>> {
        let mut q=self.0.prepare("SELECT id,semester,subjectName,code,grade,gradePoint,credits,source FROM semester_results ORDER BY semester,subjectName COLLATE NOCASE,id")?;
        let r = q
            .query_map([], |r| {
                let grade: String = r.get(4)?;
                let pt: f64 = r.get(5)?;
                let cr: i64 = r.get(6)?;
                Ok(ResultRow {
                    id: r.get(0)?,
                    semester: r.get(1)?,
                    name: r.get(2)?,
                    code: r.get(3)?,
                    grade: (!grade.trim().is_empty()).then_some(grade),
                    points: (pt.is_finite() && (0.0..=10.0).contains(&pt)).then_some(pt),
                    credits: (cr >= 0).then_some(cr),
                    source: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(r)
    }
    pub fn module_items(&self, kind: &str) -> Result<Vec<ModuleRow>> {
        let mut q=self.0.prepare("SELECT id,kind,title,body,date,amount,paid,status,extra,source FROM module_items WHERE kind=? ORDER BY date DESC,updatedAt DESC,id")?;
        let latest: Option<(i64, i64, String)> = if kind == "fees" {
            use rusqlite::OptionalExtension;
            self.0.query_row("SELECT id,count,detail FROM sync_log WHERE source IN ('cuims-webview','cuims-autosync') AND (instr(detail,',Fees,')>0 OR detail='observed-empty:Fees') ORDER BY id DESC LIMIT 1",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?
        } else {
            None
        };
        let mut r: Vec<ModuleRow> = q
            .query_map([kind], |r| {
                let source: String = r.get(9)?;
                let (amount, paid, reported_due_paise, current_fee_snapshot) =
                    crate::fee_snapshot::fields(&source, r.get(5)?, r.get(6)?);
                Ok(ModuleRow {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    title: r.get(2)?,
                    body: r.get(3)?,
                    date: r.get(4)?,
                    amount,
                    paid,
                    reported_due_paise,
                    current_fee_snapshot,
                    status: r.get(7)?,
                    extra: r.get(8)?,
                    source,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        // A full total is meaningful only within one batch, not across dates,
        // unrelated manual/imported rows, later confirmed empty or incomplete receipts.
        let whole = latest.is_some_and(|(id, count, detail)| {
            detail == ",Fees,"
                && count > 0
                && usize::try_from(count).ok() == Some(r.len())
                && r.iter().all(|row| row.current_fee_snapshot == Some(id))
        });
        if !whole {
            for row in &mut r {
                row.current_fee_snapshot = None;
            }
        }
        Ok(r)
    }
}
impl ScopedStore {
    /// Marks needs the actual roster including subjects with no exams; select no attendance data.
    pub fn marks_roster(&self, b: [u8; 16]) -> Result<Vec<(i64, String, String)>> {
        self.check(b)?;
        let mut q = self
            .store
            .0
            .prepare("SELECT id,name,code FROM subjects ORDER BY name COLLATE NOCASE,id")?;
        let rows = q
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    pub fn timetable(&self, binding: [u8; 16]) -> Result<Vec<TimetableRow>> {
        self.check(binding)?;
        self.store.timetable()
    }
    pub fn results(&self, binding: [u8; 16]) -> Result<Vec<ResultRow>> {
        self.check(binding)?;
        self.store.results()
    }
    pub fn marks(&self, binding: [u8; 16]) -> Result<Vec<MarksRow>> {
        self.check(binding)?;
        self.store.marks()
    }
    pub fn module_items(&self, binding: [u8; 16], kind: &str) -> Result<Vec<ModuleRow>> {
        self.check(binding)?;
        let mut rows = self.store.module_items(kind)?;
        // A new CUIMS amount-only or receipt-only page may identify a
        // batch, but its omitted figures don't constitute a total snapshot.
        if self.cuims_only && kind == "fees"
            && rows.iter().any(|row| row.amount.is_none() || row.paid.is_none())
        {
            for row in &mut rows {
                row.current_fee_snapshot = None;
            }
        }
        Ok(rows)
    }
}
