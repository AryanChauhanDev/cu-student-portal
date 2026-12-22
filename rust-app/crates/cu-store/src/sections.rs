//! Atomic writes from already-reviewed, verified observations. This module
//! does not extract credentials, authorize a WebView, or fetch student data.
use crate::{valid_date, Error, Result, ScopedStore};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreSection {
    Attendance,
    Timetable,
    Marks,
    Result,
    Syllabus,
    DateSheet,
    Notices,
    Messages,
    Fees,
    Leaves,
    HostelMess,
}
impl StoreSection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Attendance => "Attendance",
            Self::Timetable => "Timetable",
            Self::Marks => "Marks",
            Self::Result => "Result",
            Self::Syllabus => "Syllabus",
            Self::DateSheet => "Date Sheet",
            Self::Notices => "Notices",
            Self::Messages => "Messages",
            Self::Fees => "Fees",
            Self::Leaves => "Leaves",
            Self::HostelMess => "Hostel & Mess",
        }
    }
    fn module(self) -> Option<&'static str> {
        Some(match self {
            Self::Syllabus => "syllabus",
            Self::DateSheet => "datesheet",
            Self::Notices => "notices",
            Self::Messages => "messages",
            Self::Fees => "fees",
            Self::Leaves => "leaves",
            Self::HostelMess => "hostel",
            _ => return None,
        })
    }
}

#[derive(Debug, Clone)]
pub enum AcademicInput<'a> {
    Slot {
        subject: &'a str,
        code: &'a str,
        day: u8,
        start: u16,
        end: u16,
        teacher: &'a str,
        teacher_code: &'a str,
        room: &'a str,
        group: &'a str,
        kind: &'a str,
    },
    Mark {
        subject: &'a str,
        code: &'a str,
        exam: &'a str,
        earned: f64,
        maximum: f64,
        date: &'a str,
    },
    /// Distinct assessment identity from labeled, visible portal fields.
    ScopedMark {
        subject: &'a str,
        code: &'a str,
        exam: &'a str,
        semester: Option<u8>,
        assessment_id: Option<&'a str>,
        earned: f64,
        maximum: f64,
    },
    Result {
        subject: &'a str,
        code: &'a str,
        semester: i64,
        grade: Option<&'a str>,
        points: Option<f64>,
        credits: Option<i64>,
    },
    Fee {
        title: &'a str,
        body: &'a str,
        date: &'a str,
        amount: Option<f64>,
        paid: Option<f64>,
        due: Option<f64>,
        status: &'a str,
    },
    Module {
        title: &'a str,
        body: &'a str,
        date: &'a str,
        amount: Option<f64>,
        paid: Option<f64>,
        status: &'a str,
    },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionObservation {
    Never,
    /// Old multi-section receipts do not identify how many rows each section wrote.
    Saved {
        at: i64,
        rows: Option<usize>,
    },
    /// Explicit, verified portal statement only. Cached records were retained.
    ConfirmedEmpty {
        at: i64,
    },
}
fn one(mut q: rusqlite::Statement<'_>, p: impl rusqlite::Params) -> Result<Option<i64>> {
    let ids = q
        .query_map(p, |r| r.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    match ids.as_slice() {
        [] => Ok(None),
        [x] => Ok(Some(*x)),
        _ => Err(Error::Invalid("ambiguous stored identity")),
    }
}
fn subject_id(c: &Connection, name: &str, code: &str, at: i64) -> Result<i64> {
    let (name, code) = (name.trim(), code.trim());
    if name.is_empty() {
        return Err(Error::Invalid("missing subject title"));
    }
    if !code.is_empty() {
        if let Some(id) = one(
            c.prepare("SELECT id FROM subjects WHERE trim(code)=? COLLATE NOCASE LIMIT 2")?,
            [code],
        )? {
            return Ok(id);
        }
    }
    if let Some(id) = one(
        c.prepare(
            "SELECT id FROM subjects WHERE name=?1 COLLATE NOCASE AND (?2='' OR code='') LIMIT 2",
        )?,
        params![name, code],
    )? {
        if !code.is_empty() {
            c.execute(
                "UPDATE subjects SET code=? WHERE id=? AND code=''",
                params![code, id],
            )?;
        }
        return Ok(id);
    }
    // A timetable-only subject does not have an observed attendance baseline.
    c.execute("INSERT INTO subjects(name,code,credits,teacher,leaves,baseAttended,baseTotal,source,updatedAt) VALUES(?,?,3,'',0,0,0,'portal-course-no-attendance',?)",params![name,code,at])?;
    Ok(c.last_insert_rowid())
}
enum Natural {
    Slot(i64, u8, u16),
    Mark(i64, String, String),
    Result(i64),
    Module(i64),
}
impl Natural {
    fn key(&self) -> (u8, i64, i64, String, String) {
        match self {
            Self::Slot(id, day, start) => (
                1,
                *id,
                i64::from(*day) * 1440 + i64::from(*start),
                String::new(),
                String::new(),
            ),
            Self::Mark(id, name, date) => (2, *id, 0, name.clone(), date.clone()),
            Self::Result(id) => (3, *id, 0, String::new(), String::new()),
            Self::Module(id) => (4, *id, 0, String::new(), String::new()),
        }
    }
}
impl ScopedStore {
    /// Returns only keys durably committed by this exact call. Different input
    /// keys collapsing onto a single DB row cause the whole batch to roll back.
    pub fn commit_rows(
        &mut self,
        binding: [u8; 16],
        section: StoreSection,
        rows: &[(&str, AcademicInput<'_>)],
        at: i64,
    ) -> Result<BTreeSet<String>> {
        self.check(binding)?;
        if at <= 0 {
            return Err(Error::Invalid("unknown observation timestamp"));
        }
        if section == StoreSection::Attendance {
            return Err(Error::Invalid("use typed attendance commit"));
        }
        if self.cuims_only && rows.iter().any(|(_, row)| {
            matches!(row, AcademicInput::Module { amount, paid, .. }
                if section == StoreSection::Fees || amount.is_some() || paid.is_some())
        }) {
            return Err(Error::Invalid("CUIMS fee figures require a typed fee observation"));
        }
        let tx = self
            .store
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut keys = BTreeSet::new();
        let mut natural = BTreeSet::new();
        // Reserve this exact batch receipt inside the transaction. Equal wall
        // clock times, later partial batches and legacy logs cannot join snapshots.
        let fee_receipt = if rows
            .iter()
            .any(|(_, r)| matches!(r, AcademicInput::Fee { .. }))
        {
            if section != StoreSection::Fees
                || rows
                    .iter()
                    .any(|(_, r)| !matches!(r, AcademicInput::Fee { .. }))
            {
                return Err(Error::Invalid("mixed fee observation batch"));
            }
            let newest: Option<i64> = tx.query_row("SELECT max(at) FROM sync_log WHERE source IN ('cuims-webview','cuims-autosync') AND (instr(detail,',Fees,')>0 OR detail='observed-empty:Fees')",[],|r|r.get(0))?;
            if newest.is_some_and(|old| old > at) {
                return Err(Error::Invalid("older fee observation"));
            }
            let n = i64::try_from(rows.len())
                .map_err(|_| Error::Invalid("invalid fee batch length"))?;
            tx.execute(
                "INSERT INTO sync_log(at,source,detail,count) VALUES(?,'cuims-webview',',Fees,',?)",
                params![at, n],
            )?;
            Some(tx.last_insert_rowid())
        } else {
            None
        };
        for &(key, ref record) in rows {
            if key.trim().is_empty() || !keys.insert(key.to_owned()) {
                return Err(Error::Invalid("missing or repeated source key"));
            }
            let saved = match (section, record) {
                (
                    StoreSection::Timetable,
                    AcademicInput::Slot {
                        subject,
                        code,
                        day,
                        start,
                        end,
                        teacher,
                        teacher_code,
                        room,
                        group,
                        kind,
                    },
                ) => {
                    if !(1..=7).contains(day) || start >= end || *end > 1440 {
                        return Err(Error::Invalid("invalid class interval"));
                    }
                    let id = subject_id(&tx, subject, code, at)?;
                    let n=tx.execute("INSERT INTO slots(subjectId,dayOfWeek,startMin,endMin,teacher,teacherCode,room,groupName,type,source,updatedAt) VALUES(?,?,?,?,?,?,?,?,?,'cuims-webview',?) ON CONFLICT(dayOfWeek,startMin,subjectId) DO UPDATE SET endMin=excluded.endMin, teacher=COALESCE(NULLIF(trim(excluded.teacher),''),slots.teacher),teacherCode=COALESCE(NULLIF(trim(excluded.teacherCode),''),slots.teacherCode),room=COALESCE(NULLIF(trim(excluded.room),''),slots.room),groupName=COALESCE(NULLIF(trim(excluded.groupName),''),slots.groupName),type=COALESCE(NULLIF(trim(excluded.type),''),slots.type),source=excluded.source,updatedAt=excluded.updatedAt",params![id,day,start,end,teacher.trim(),teacher_code.trim(),room.trim(),group.trim(),kind.trim(),at])?;
                    if n != 1 {
                        return Err(Error::Invalid("class was not saved"));
                    }
                    Natural::Slot(id, *day, *start)
                }
                (
                    StoreSection::Marks,
                    AcademicInput::Mark {
                        subject,
                        code,
                        exam,
                        earned,
                        maximum,
                        date,
                    },
                ) => {
                    let exam = exam.trim();
                    let date = date.trim();
                    if exam.is_empty()
                        || !earned.is_finite()
                        || !maximum.is_finite()
                        || *maximum <= 0.0
                        || *earned < 0.0
                        || earned > maximum
                        || (!date.is_empty() && !valid_date(date))
                    {
                        return Err(Error::Invalid("invalid assessment evidence"));
                    }
                    let id = subject_id(&tx, subject, code, at)?;
                    // An observation with no date cannot identify an existing dated
                    // assessment. Never invent a second row, replace the known date,
                    // or guess which of several similarly named assessments it was.
                    if date.is_empty() && tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM assessments WHERE subjectId=?1 AND name=?2 COLLATE NOCASE AND trim(date)!='')",
                        params![id,exam], |r| r.get::<_,bool>(0))? {
                        return Err(Error::Invalid("undated assessment conflicts with dated evidence"));
                    }
                    if tx.query_row("SELECT EXISTS(SELECT 1 FROM assessments WHERE subjectId=?1 AND type GLOB 'cuims-assessment-v1:*' AND substr(lower(name),1,length(?2)+3)=lower(?2)||' · ')",params![id,exam],|r|r.get::<_,bool>(0))? {
                        return Err(Error::Invalid("unscoped observation overlaps scoped assessment"));
                    }
                    if tx.query_row("SELECT EXISTS(SELECT 1 FROM assessments WHERE subjectId=?1 AND name=?2 AND date=?3 AND (type GLOB 'cuims-assessment-v1:*' OR source!='cuims-webview'))",params![id,exam,date],|r|r.get::<_,bool>(0))? {
                        return Err(Error::Invalid("assessment identity has a different origin or explicit scope"));
                    }
                    let n=tx.execute("INSERT INTO assessments(subjectId,name,marks,maxMarks,date,type,source,updatedAt) VALUES(?,?,?,?,?,'Exam','cuims-webview',?) ON CONFLICT(subjectId,name,date) DO UPDATE SET marks=excluded.marks,maxMarks=excluded.maxMarks,source=excluded.source,updatedAt=excluded.updatedAt",params![id,exam,earned,maximum,date,at])?;
                    if n != 1 {
                        return Err(Error::Invalid("assessment was not saved"));
                    }
                    Natural::Mark(id, exam.to_owned(), date.to_owned())
                }
                (
                    StoreSection::Marks,
                    AcademicInput::ScopedMark {
                        subject,
                        code,
                        exam,
                        semester,
                        assessment_id,
                        earned,
                        maximum,
                    },
                ) => {
                    let exam = exam.trim();
                    let observed_id = assessment_id.map(str::trim);
                    if exam.is_empty()
                        || exam.len() > 320
                        || exam.chars().any(char::is_control)
                        || semester.is_some_and(|s| !(1..=12).contains(&s))
                        || observed_id.is_some_and(|s| {
                            s.is_empty() || s.len() > 80 || s.chars().any(char::is_control)
                        })
                        || (semester.is_none() && observed_id.is_none())
                        || !earned.is_finite()
                        || !maximum.is_finite()
                        || *maximum <= 0.0
                        || *earned < 0.0
                        || earned > maximum
                    {
                        return Err(Error::Invalid("invalid scoped assessment evidence"));
                    }
                    let sid = subject_id(&tx, subject, code, at)?;
                    if tx.query_row("SELECT EXISTS(SELECT 1 FROM assessments WHERE subjectId=?1 AND name=?2 COLLATE NOCASE AND type NOT GLOB 'cuims-assessment-v1:*')",params![sid,exam],|r|r.get::<_,bool>(0))? {
                        return Err(Error::Invalid("cannot match scoped and unscoped assessments"));
                    }
                    let normalized_id = observed_id.map(str::to_owned);
                    let keyed_exam = if observed_id.is_none() {
                        exam.to_lowercase()
                    } else {
                        String::new()
                    };
                    let identity = format!(
                        "cuims-assessment-v1:{}",
                        serde_json::to_string(&(semester, normalized_id, keyed_exam))
                            .map_err(|_| Error::Invalid("invalid assessment identity"))?
                    );
                    // Keep the baseline seven-table schema. The display name remains
                    // human-readable to legacy backup readers; the type column records
                    // the unambiguous typed identity (not a fake exam date or row ID).
                    let mut label = exam.to_string();
                    if let Some(s) = semester {
                        label.push_str(&format!(" · Semester {s}"));
                    }
                    if let Some(s) = observed_id {
                        label.push_str(&format!(" · Assessment {s}"));
                    }
                    let old=one(tx.prepare("SELECT id FROM assessments WHERE subjectId=?1 AND source='cuims-webview' AND type=?2 LIMIT 2")?,params![sid,identity])?;
                    let conflict:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM assessments WHERE subjectId=?1 AND name=?2 AND date='' AND id!=?3)",params![sid,label,old.unwrap_or(-1)],|r|r.get(0))?;
                    if conflict {
                        return Err(Error::Invalid("ambiguous displayed assessment identity"));
                    }
                    let n = if let Some(old) = old {
                        tx.execute("UPDATE assessments SET name=?,marks=?,maxMarks=?,updatedAt=? WHERE id=? AND source='cuims-webview' AND type=?",params![label,earned,maximum,at,old,identity])?
                    } else {
                        tx.execute("INSERT INTO assessments(subjectId,name,marks,maxMarks,date,type,source,updatedAt) VALUES(?,?,?,?,'',?,'cuims-webview',?)",params![sid,label,earned,maximum,identity,at])?
                    };
                    if n != 1 {
                        return Err(Error::Invalid("scoped assessment was not saved"));
                    }
                    Natural::Mark(sid, identity, String::new())
                }
                (
                    StoreSection::Result,
                    AcademicInput::Result {
                        subject,
                        code,
                        semester,
                        grade,
                        points,
                        credits,
                    },
                ) => {
                    let subject = subject.trim();
                    let code = code.trim();
                    let grade = grade.unwrap_or("").trim();
                    if subject.is_empty()
                        || !(1..=20).contains(semester)
                        || (grade.is_empty() && points.is_none())
                        || points.is_some_and(|n| !n.is_finite() || !(0.0..=10.0).contains(&n))
                        || credits.is_some_and(|n| n < 0)
                    {
                        return Err(Error::Invalid("invalid or missing result evidence"));
                    }
                    let by_code = if code.is_empty() {
                        None
                    } else {
                        one(tx.prepare("SELECT id FROM semester_results WHERE semester=? AND trim(code)=? COLLATE NOCASE LIMIT 2")?,params![semester,code])?
                    };
                    let id=match by_code{Some(id)=>Some(id),None=>one(tx.prepare("SELECT id FROM semester_results WHERE semester=?1 AND subjectName=?2 COLLATE NOCASE AND (?3='' OR code='') LIMIT 2")?,params![semester,subject,code])?};
                    let id = if let Some(id) = id {
                        let (stored_points, stored_credits): (f64, i64) = tx.query_row(
                            "SELECT gradePoint,credits FROM semester_results WHERE id=?",
                            [id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )?;
                        if (points.is_none() && (0.0..=10.0).contains(&stored_points))
                            || (credits.is_none() && stored_credits >= 0)
                        {
                            return Err(Error::Invalid(
                                "partial observation would erase more complete stored result",
                            ));
                        }
                        tx.execute("UPDATE semester_results SET subjectName=?2,code=CASE WHEN ?3='' THEN code ELSE ?3 END,grade=COALESCE(NULLIF(?4,''),grade),gradePoint=?5,credits=?6,source='cuims-webview',updatedAt=?7 WHERE id=?1",params![id,subject,code,grade,points.unwrap_or(-1.0),credits.unwrap_or(-1),at])?;
                        id
                    } else {
                        tx.execute("INSERT INTO semester_results(semester,subjectName,code,grade,gradePoint,credits,source,updatedAt) VALUES(?,?,?,?,?,?,'cuims-webview',?)",params![semester,subject,code,grade,points.unwrap_or(-1.0),credits.unwrap_or(-1),at])?;
                        tx.last_insert_rowid()
                    };
                    Natural::Result(id)
                }
                (
                    StoreSection::Fees,
                    AcademicInput::Fee {
                        title,
                        body,
                        date,
                        amount,
                        paid,
                        due,
                        status,
                    },
                ) => {
                    let title = title.trim();
                    let date = date.trim();
                    if title.is_empty() {
                        return Err(Error::Invalid("missing fee title"));
                    }
                    let total = amount.map(crate::fee_snapshot::known).transpose()?;
                    let paid_p = paid.map(crate::fee_snapshot::known).transpose()?;
                    let due = due.map(crate::fee_snapshot::known).transpose()?;
                    if total.is_none() && paid_p.is_none() && due.is_none()
                        || total.is_some_and(|a| {
                            paid_p.is_some_and(|p| p > a) || due.is_some_and(|d| d > a)
                        })
                        || matches!((total,paid_p,due),(Some(a),Some(p),Some(d)) if a.checked_sub(p)!=Some(d))
                    {
                        return Err(Error::Invalid(
                            "missing or inconsistent reported fee figures",
                        ));
                    }
                    let source = crate::fee_snapshot::Evidence {
                        receipt: fee_receipt,
                        amount: amount.is_some(),
                        paid: paid.is_some(),
                        due,
                    }
                    .tag();
                    let prior=one(tx.prepare("SELECT id FROM module_items WHERE kind='fees' AND title=? COLLATE NOCASE AND date=? LIMIT 2")?,params![title,date])?;
                    let id = if let Some(id) = prior {
                        // Preserve opaque extra (possibly application-specific) and
                        // earlier backing values, but do not expose older amounts as current.
                        let n=tx.execute("UPDATE module_items SET title=?1, body=COALESCE(NULLIF(?2,''),body), amount=COALESCE(?3,amount),paid=COALESCE(?4,paid),status=?5,source=?6,updatedAt=?7 WHERE id=?8 AND updatedAt<=?7",params![title,body.trim(),amount,paid,status.trim(),source,at,id])?;
                        if n != 1 {
                            return Err(Error::Invalid("older than existing fee record"));
                        }
                        id
                    } else {
                        tx.execute("INSERT INTO module_items(kind,title,body,date,amount,paid,status,extra,source,updatedAt) VALUES('fees',?,?,?,?,?,?,'',?,?)",params![title,body.trim(),date,amount.unwrap_or(-1.),paid.unwrap_or(-1.),status.trim(),source,at])?;
                        tx.last_insert_rowid()
                    };
                    Natural::Module(id)
                }
                (
                    s,
                    AcademicInput::Module {
                        title,
                        body,
                        date,
                        amount,
                        paid,
                        status,
                    },
                ) if s.module().is_some() => {
                    let kind = s.module().unwrap();
                    let title = title.trim();
                    let date = date.trim();
                    if title.is_empty()
                        || amount.is_some_and(|x| !x.is_finite() || x < 0.)
                        || paid.is_some_and(|x| !x.is_finite() || x < 0.)
                    {
                        return Err(Error::Invalid("invalid module row"));
                    }
                    let prior=one(tx.prepare("SELECT id FROM module_items WHERE kind=? AND title=? COLLATE NOCASE AND date=? LIMIT 2")?,params![kind,title,date])?;
                    // The Room physical columns are NOT NULL. Use -1 for missing fields in newly
                    // written records; the Rust read model maps it to None, never a fictitious 0.
                    let id = if let Some(id) = prior {
                        let prior_source: String = tx.query_row(
                            "SELECT source FROM module_items WHERE id=?",
                            [id],
                            |r| r.get(0),
                        )?;
                        if kind == "fees"
                            && (prior_source.starts_with("cuims-webview:fee:v2:")
                                || prior_source.starts_with("import:fee:v2:"))
                        {
                            return Err(Error::Invalid(
                                "versioned fee row requires a typed monetary observation",
                            ));
                        }
                        let (a, p) = crate::views::fee_flags(&prior_source);
                        let source =
                            crate::views::fee_source(a || amount.is_some(), p || paid.is_some());
                        tx.execute("UPDATE module_items SET title=?1,body=COALESCE(NULLIF(?2,''),body),amount=COALESCE(?3,amount),paid=COALESCE(?4,paid),status=COALESCE(NULLIF(?5,''),status),source=?6,updatedAt=?7 WHERE id=?8",params![title,body.trim(),amount,paid,status.trim(),source,at,id])?;
                        id
                    } else {
                        let source = crate::views::fee_source(amount.is_some(), paid.is_some());
                        tx.execute("INSERT INTO module_items(kind,title,body,date,amount,paid,status,extra,source,updatedAt) VALUES(?,?,?,?,?,?,?,'',?,?)",params![kind,title,body,date,amount.unwrap_or(-1.0),paid.unwrap_or(-1.),status,source,at])?;
                        tx.last_insert_rowid()
                    };
                    Natural::Module(id)
                }
                _ => return Err(Error::Invalid("record belongs to another section")),
            };
            if !natural.insert(saved.key()) {
                return Err(Error::Invalid("multiple source keys map to one saved row"));
            }
        }
        if !keys.is_empty() && fee_receipt.is_none() {
            tx.execute(
                "INSERT INTO sync_log(at,source,detail,count) VALUES(?,'cuims-webview',?,?)",
                params![at, format!(",{},", section.label()), keys.len() as i64],
            )?;
        }
        tx.commit()?;
        Ok(keys)
    }
    /// Call only when the verified portal itself explicitly confirms zero records
    /// for this section; never call for missing responses, parse failures, or a
    /// temporarily blank page. A zero receipt does not itself authorize a wipe.
    pub fn confirm_observed_empty(
        &mut self,
        binding: [u8; 16],
        section: StoreSection,
        at: i64,
    ) -> Result<()> {
        self.check(binding)?;
        if at <= 0 {
            return Err(Error::Invalid("unknown observation timestamp"));
        }
        self.store.0.execute(
            "INSERT INTO sync_log(at,source,detail,count) VALUES(?,'cuims-webview',?,0)",
            params![at, format!("observed-empty:{}", section.label())],
        )?;
        Ok(())
    }
    pub fn section_observation(
        &self,
        binding: [u8; 16],
        section: StoreSection,
    ) -> Result<SectionObservation> {
        self.check(binding)?;
        let exact = format!(",{},", section.label());
        let empty = format!("observed-empty:{}", section.label());
        let r:Option<(i64,i64,String)>=self.store.0.query_row("SELECT at,count,detail FROM sync_log WHERE source IN ('cuims-webview','cuims-autosync') AND ((count>0 AND instr(detail,?1)>0) OR (count=0 AND detail=?2)) ORDER BY id DESC LIMIT 1",params![exact,empty],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
        Ok(match r {
            None => SectionObservation::Never,
            Some((at, 0, _)) => SectionObservation::ConfirmedEmpty { at },
            Some((at, n, detail)) => SectionObservation::Saved {
                at,
                rows: (detail == exact)
                    .then(|| usize::try_from(n))
                    .transpose()
                    .map_err(|_| Error::Invalid("invalid receipt count"))?,
            },
        })
    }
}
