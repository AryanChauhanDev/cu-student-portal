//! App-private manual changes. Native callers retain the editor object in memory,
//! keyed to their own live-window epoch. Only display metadata leaves this object.
//! Never reconstruct edit/delete authority from an Activity intent, JSON or URL.
use cu_store::{ManualKind as K, ManualRecord as M, RowVersion, ScopedStore};
use serde::Serialize;
use std::collections::BTreeMap;
#[derive(Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}
#[derive(Serialize)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub widget: &'static str,
    pub required: bool,
    pub value: String,
    pub choices: Vec<Choice>,
}
#[derive(Serialize)]
pub struct EditorSheet {
    pub title: String,
    pub fields: Vec<Field>,
    pub can_delete: bool,
}
pub struct Editor {
    sheet: EditorSheet,
    binding: [u8; 16],
    kind: K,
    version: Option<RowVersion>,
    module_kind: Option<String>,
    extra: String,
    finished: bool,
}
pub struct DeleteConfirmation {
    binding: [u8; 16],
    kind: K,
    version: RowVersion,
}
#[derive(Debug, PartialEq, Eq)]
pub enum EditorError {
    Invalid(&'static str),
    Unavailable,
    ChangedOrProtected,
}
pub type Result<T> = std::result::Result<T, EditorError>;
impl Editor {
    pub fn sheet(&self) -> &EditorSheet {
        &self.sheet
    }
    /// Cancel by dropping the in-memory editor; no database write is scheduled.
    pub fn cancel(self) {}
}
pub(crate) fn field(
    key: &'static str,
    label: &'static str,
    widget: &'static str,
    required: bool,
    initial: impl ToString,
) -> Field {
    Field {
        key,
        label,
        widget,
        required,
        value: initial.to_string(),
        choices: vec![],
    }
}
fn time(m: i64) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}
fn value<T: ToString>(x: &Option<T>) -> String {
    x.as_ref().map(ToString::to_string).unwrap_or_default()
}
fn title(k: K) -> &'static str {
    match k {
        K::Subject => "subject",
        K::Slot => "class",
        K::Assessment => "assessment",
        K::Result => "semester result",
        K::Module => "module entry",
    }
}
fn module(s: &str) -> bool {
    [
        "messages",
        "datesheet",
        "leaves",
        "notices",
        "fees",
        "hostel",
        "syllabus",
    ]
    .contains(&s)
}
/// 'id' is just a lookup key; the scoped store returns only locally editable rows.
pub fn open(
    store: &ScopedStore,
    binding: [u8; 16],
    kind: K,
    id: Option<i64>,
    module_kind: Option<&str>,
) -> Result<Editor> {
    if binding == [0; 16]
        || id.is_some_and(|i| i <= 0)
        || kind != K::Module && module_kind.is_some()
    {
        return Err(EditorError::Invalid("record"));
    }
    store
        .verify_scope(binding)
        .map_err(|_| EditorError::Unavailable)?;
    let (version, record) = if let Some(i) = id {
        let row = store
            .manual_rows(binding, kind)
            .map_err(|_| EditorError::Unavailable)?
            .into_iter()
            .find(|r| r.version.id == i)
            .ok_or(EditorError::ChangedOrProtected)?;
        (Some(row.version), Some(row.record))
    } else {
        (None, None)
    };
    let mut module_kind = module_kind.map(str::to_string);
    let mut extra = String::new();
    let mut fields = match (&kind, &record) {
        (K::Subject, _) => {
            let (name, code, cr, teacher, l, target, a, n) = if let Some(M::Subject {
                name,
                code,
                credits,
                teacher,
                leaves,
                target,
                attended,
                total,
            }) = &record
            {
                (
                    name.as_str(),
                    code.as_str(),
                    credits.to_string(),
                    teacher.as_str(),
                    leaves.to_string(),
                    value(target),
                    attended.to_string(),
                    total.to_string(),
                )
            } else {
                (
                    "",
                    "",
                    "3".into(),
                    "",
                    "0".into(),
                    String::new(),
                    "0".into(),
                    "0".into(),
                )
            };
            vec![
                field("name", "Subject name", "text", true, name),
                field("code", "Course code", "text", false, code),
                field("credits", "Credits", "integer", true, cr),
                field("teacher", "Teacher", "text", false, teacher),
                field("leaves", "Leaves", "integer", true, l),
                field(
                    "target",
                    "Attendance target override (%)",
                    "integer",
                    false,
                    target,
                ),
                field(
                    "attended",
                    "Classes attended (local record)",
                    "integer",
                    true,
                    a,
                ),
                field("total", "Classes held (local record)", "integer", true, n),
            ]
        }
        (K::Slot, _) => {
            let (sub, day, start, end, room, teacher, tc, group, kind) = if let Some(M::Slot {
                subject_id,
                day,
                start,
                end,
                room,
                teacher,
                teacher_code,
                group,
                kind,
            }) = &record
            {
                (
                    subject_id.to_string(),
                    day.to_string(),
                    time(*start),
                    time(*end),
                    room.as_str(),
                    teacher.as_str(),
                    teacher_code.as_str(),
                    group.as_str(),
                    kind.as_str(),
                )
            } else {
                (
                    "".into(),
                    "1".into(),
                    "09:00".into(),
                    "09:50".into(),
                    "",
                    "",
                    "",
                    "",
                    "Lecture",
                )
            };
            let mut day = field("day", "Weekday", "choice", true, day);
            day.choices = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
                .iter()
                .enumerate()
                .map(|(i, l)| Choice {
                    value: (i + 1).to_string(),
                    label: (*l).into(),
                })
                .collect();
            vec![
                field("subject_id", "Subject", "choice", true, sub),
                day,
                field("start", "Start time (HH:MM)", "time", true, start),
                field("end", "End time (HH:MM)", "time", true, end),
                field("room", "Room or block", "text", false, room),
                field("teacher", "Teacher", "text", false, teacher),
                field("teacher_code", "Teacher code", "text", false, tc),
                field("group", "Group", "text", false, group),
                field("kind", "Class type", "text", false, kind),
            ]
        }
        (K::Assessment, _) => {
            let (sub, name, earned, max, date, kind) = if let Some(M::Assessment {
                subject_id,
                name,
                earned,
                maximum,
                date,
                kind,
            }) = &record
            {
                (
                    subject_id.to_string(),
                    name.as_str(),
                    earned.to_string(),
                    maximum.to_string(),
                    date.as_str(),
                    kind.as_str(),
                )
            } else {
                ("".into(), "", "".into(), "".into(), "", "")
            };
            vec![
                field("subject_id", "Subject", "choice", true, sub),
                field("name", "Exam name", "text", true, name),
                field("earned", "Marks obtained", "decimal", true, earned),
                field("maximum", "Maximum marks", "decimal", true, max),
                field("date", "Assessment date (YYYY-MM-DD)", "date", false, date),
                field("kind", "Assessment type", "text", false, kind),
            ]
        }
        (K::Result, _) => {
            let (sem, n, c, g, p, cr) = if let Some(M::Result {
                semester,
                name,
                code,
                grade,
                points,
                credits,
            }) = &record
            {
                (
                    semester.to_string(),
                    name.as_str(),
                    code.as_str(),
                    value(grade),
                    value(points),
                    value(credits),
                )
            } else {
                ("".into(), "", "", "".into(), "".into(), "".into())
            };
            vec![
                field("semester", "Semester", "integer", true, sem),
                field("name", "Subject name", "text", true, n),
                field("code", "Course code", "text", false, c),
                field("grade", "Reported grade letter", "text", false, g),
                field("points", "Reported grade points", "decimal", false, p),
                field("credits", "Reported credits", "integer", false, cr),
            ]
        }
        (K::Module, _) => {
            let (t, b, d, a, p, s) = if let Some(M::Module {
                kind,
                title,
                body,
                date,
                amount,
                paid,
                status,
                extra: e,
            }) = &record
            {
                if module_kind.as_ref().is_some_and(|m| m != kind) {
                    return Err(EditorError::ChangedOrProtected);
                }
                module_kind = Some(kind.clone());
                extra = e.clone();
                (
                    title.as_str(),
                    body.as_str(),
                    date.as_str(),
                    value(amount),
                    value(paid),
                    status.as_str(),
                )
            } else {
                ("", "", "", "".into(), "".into(), "")
            };
            let m = module_kind
                .as_deref()
                .filter(|s| module(s))
                .ok_or(EditorError::Invalid("module"))?;
            let mut fields = vec![
                field("title", "Title", "text", true, t),
                field("body", "Details", "multiline", false, b),
                field("date", "Date (YYYY-MM-DD)", "date", false, d),
                field("status", "Status", "text", false, s),
            ];
            if m == "fees" {
                fields.extend([
                    field("amount", "Fee amount (INR)", "decimal", false, a),
                    field("paid", "Amount paid (INR)", "decimal", false, p),
                ]);
            }
            fields
        }
    };
    if let Some(f) = fields.iter_mut().find(|f| f.key == "subject_id") {
        f.choices = store
            .summaries(binding)
            .map_err(|_| EditorError::Unavailable)?
            .into_iter()
            .map(|r| Choice {
                value: r.id.to_string(),
                label: if r.code.is_empty() {
                    r.name
                } else {
                    format!("{} ({})", r.name, r.code)
                },
            })
            .collect();
    }
    Ok(Editor {
        sheet: EditorSheet {
            title: format!(
                "{} {}",
                if id.is_some() { "Edit" } else { "Add" },
                title(kind)
            ),
            fields,
            can_delete: version.is_some(),
        },
        binding,
        kind,
        version,
        module_kind,
        extra,
        finished: false,
    })
}
fn parse_time(s: &str) -> Option<i64> {
    let (h, m) = s.split_once(':')?;
    if !(1..=2).contains(&h.len())
        || m.len() != 2
        || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    (h <= 23 && m < 60 || h == 24 && m == 0).then_some(h * 60 + m)
}
pub(crate) fn date(s: &str) -> bool {
    if s.len() != 10 || !s.is_ascii() {
        return false;
    }
    let p = s.as_bytes();
    if p[4] != b'-'
        || p[7] != b'-'
        || !s
            .bytes()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return false;
    }
    let y: i32 = s[..4].parse().unwrap_or(0);
    let m: u8 = s[5..7].parse().unwrap_or(0);
    let d: u8 = s[8..].parse().unwrap_or(0);
    let max = match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    y > 0 && d > 0 && d <= max
}
pub fn submit(
    store: &mut ScopedStore,
    binding: [u8; 16],
    editor: &mut Editor,
    input: &[(String, String)],
    at: i64,
) -> Result<RowVersion> {
    if editor.finished || editor.binding != binding || binding == [0; 16] {
        return Err(EditorError::ChangedOrProtected);
    }
    if input.len() != editor.sheet.fields.len() {
        return Err(EditorError::Invalid("fields"));
    }
    let mut vals = BTreeMap::new();
    for (k, v) in input {
        let f = editor
            .sheet
            .fields
            .iter()
            .find(|f| f.key == k)
            .ok_or(EditorError::Invalid("fields"))?;
        let v = v.trim();
        if vals.insert(f.key, v).is_some()
            || f.required && v.is_empty()
            || v.len() > if f.widget == "multiline" { 32768 } else { 512 }
            || v.chars().any(|c| {
                c.is_control() && !(f.widget == "multiline" && matches!(c, '\n' | '\r' | '\t'))
            })
        {
            return Err(EditorError::Invalid(f.key));
        }
        if !v.is_empty() {
            let ok = match f.widget {
                "integer" => v.bytes().all(|b| b.is_ascii_digit()) && v.parse::<i64>().is_ok(),
                "decimal" => {
                    v.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                        && v.parse::<f64>().is_ok_and(|n| n.is_finite())
                }
                "time" => parse_time(v).is_some(),
                "date" => date(v),
                "choice" => f.choices.iter().any(|o| o.value == v),
                _ => true,
            };
            if !ok {
                return Err(EditorError::Invalid(f.key));
            }
        }
    }
    let g = |k: &str| vals.get(k).copied().unwrap_or("");
    let text = |k: &str| g(k).to_string();
    let i = |k: &'static str, max: i64| {
        g(k).parse::<i64>()
            .ok()
            .filter(|n| (0..=max).contains(n))
            .ok_or(EditorError::Invalid(k))
    };
    let opti = |k: &'static str, max: i64| (!g(k).is_empty()).then(|| i(k, max)).transpose();
    let dec = |k: &'static str| max_decimal(g(k)).ok_or(EditorError::Invalid(k));
    let optd = |k: &'static str| (!g(k).is_empty()).then(|| dec(k)).transpose();
    let record = match editor.kind {
        K::Subject => {
            let total = i("total", i64::MAX)?;
            let attended = i("attended", total)?;
            let target = opti("target", 100)?;
            if target == Some(0) {
                return Err(EditorError::Invalid("target"));
            }
            M::Subject {
                name: text("name"),
                code: text("code"),
                credits: i("credits", 100)?,
                teacher: text("teacher"),
                leaves: i("leaves", i64::MAX)?,
                target,
                attended,
                total,
            }
        }
        K::Slot => {
            let start = parse_time(g("start")).ok_or(EditorError::Invalid("start"))?;
            let end = parse_time(g("end")).ok_or(EditorError::Invalid("end"))?;
            if end <= start {
                return Err(EditorError::Invalid("end"));
            }
            M::Slot {
                subject_id: i("subject_id", i64::MAX)?,
                day: i("day", 7)?,
                start,
                end,
                room: text("room"),
                teacher: text("teacher"),
                teacher_code: text("teacher_code"),
                group: text("group"),
                kind: text("kind"),
            }
        }
        K::Assessment => {
            let earned = dec("earned")?;
            let maximum = dec("maximum")?;
            if maximum <= 0.0 || earned > maximum {
                return Err(EditorError::Invalid("maximum"));
            }
            M::Assessment {
                subject_id: i("subject_id", i64::MAX)?,
                name: text("name"),
                earned,
                maximum,
                date: text("date"),
                kind: text("kind"),
            }
        }
        K::Result => {
            let points = optd("points")?;
            let grade = (!g("grade").is_empty()).then(|| text("grade"));
            if grade.is_none() && points.is_none() || points.is_some_and(|p| p > 10.) {
                return Err(EditorError::Invalid("points"));
            }
            let semester = i("semester", 20)?;
            if semester == 0 {
                return Err(EditorError::Invalid("semester"));
            }
            M::Result {
                semester,
                name: text("name"),
                code: text("code"),
                grade,
                points,
                credits: opti("credits", 100)?,
            }
        }
        K::Module => {
            let amount = optd("amount")?;
            let paid = optd("paid")?;
            if paid.zip(amount).is_some_and(|(p, a)| p > a)
                || ["amount", "paid"]
                    .iter()
                    .any(|k| g(k).split_once('.').is_some_and(|(_, frac)| frac.len() > 2))
            {
                return Err(EditorError::Invalid("paid"));
            }
            M::Module {
                kind: editor
                    .module_kind
                    .clone()
                    .ok_or(EditorError::Invalid("module"))?,
                title: text("title"),
                body: text("body"),
                date: text("date"),
                amount,
                paid,
                status: text("status"),
                extra: editor.extra.clone(),
            }
        }
    };
    let v = store
        .save_manual(binding, editor.version, &record, at)
        .map_err(|_| EditorError::ChangedOrProtected)?;
    editor.finished = true;
    Ok(v)
}
fn max_decimal(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.)
}
pub fn request_delete(e: &Editor) -> Result<DeleteConfirmation> {
    if e.finished {
        return Err(EditorError::ChangedOrProtected);
    }
    Ok(DeleteConfirmation {
        binding: e.binding,
        kind: e.kind,
        version: e.version.ok_or(EditorError::Invalid("new record"))?,
    })
}
/// Consumes the ticket; the host must invalidate it on lock / account switch / dismissal.
pub fn confirm_delete(
    store: &mut ScopedStore,
    binding: [u8; 16],
    ticket: DeleteConfirmation,
) -> Result<()> {
    if binding != ticket.binding {
        return Err(EditorError::ChangedOrProtected);
    }
    store
        .delete_manual(binding, ticket.kind, ticket.version)
        .map_err(|_| EditorError::ChangedOrProtected)
}
