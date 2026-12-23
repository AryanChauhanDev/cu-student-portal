//! Visible table parsing after the WebView has independently verified the
//! requested section and authenticated account. Never consumes raw HTML/DOM.

use super::*;

const MAX_COLUMNS: usize = 64;
const MAX_CELL_BYTES: usize = 8_192;
const SUBJECT_NAMES: &[&str] = &[
    "subjectname",
    "coursename",
    "coursetitle",
    "subjecttitle",
    "papername",
    "subjectdescription",
    "coursedescription",
    "nameofsubject",
    "nameofcourse",
    "subjectcodename",
    "coursecodename",
    "subjectcodeandname",
    "coursecodeandname",
];
const SUBJECT_CODES: &[&str] = &[
    "subjectcode",
    "coursecode",
    "code",
    "papercode",
    "subjectid",
    "courseid",
];
const SEMESTER: &[&str] = &["semester", "sem"];
const SCORE: &[&str] = &[
    "obtained",
    "marksobtained",
    "obtainedmarks",
    "score",
    "marks",
    "securedmarks",
    "markssecured",
    "obtainedscore",
    "marksawarded",
];
const MAXIMUM: &[&str] = &[
    "maxmarks",
    "maximummarks",
    "max",
    "maximum",
    "totalmarks",
    "outof",
    "maximumscore",
    "maxscore",
];
const EXAM: &[&str] = &[
    "exam",
    "examname",
    "examtype",
    "assessment",
    "assessmentname",
    "component",
    "testname",
    "assessmenttype",
    "componentname",
    "examcomponent",
    "examination",
];

/// One already-selected table at a verified portal section. The selected
/// semester is set only for an explicit visible portal selection or heading.
/// An unknown or different section is signaled with `None` or its actual type,
/// never by echoing the target name.
pub fn parse_structured_table(
    target: Section,
    verified_section: Option<Section>,
    selected_semester: Option<&str>,
    headers: &[&str],
    rows: &[&[&str]],
) -> Capture {
    if verified_section != Some(target) {
        return Capture::UncertainPage;
    }
    parse_section_table(target, selected_semester, headers, rows)
}

/// Shared table-shape parser. A typed local draft is explicitly not an
/// authenticated portal snapshot or evidence of any account.
pub(crate) fn parse_section_table(
    target: Section,
    selected_semester: Option<&str>,
    headers: &[&str],
    rows: &[&[&str]],
) -> Capture {
    if headers.is_empty()
        || headers.len() > MAX_COLUMNS
        || headers.iter().any(|header| header.len() > MAX_CELL_BYTES)
    {
        return Capture::UncertainPage;
    }
    let columns = Columns(headers.iter().map(|value| header_key(value)).collect());
    let selected = match selected_semester {
        Some(raw) => match semester(raw) {
            Some(value) => Some(value),
            None => return Capture::UncertainPage,
        },
        None => None,
    };
    let shape = match shape(target, &columns) {
        Ok(Some(shape)) => shape,
        Ok(None) => return Capture::NoRecognizedRows,
        Err(()) => return Capture::UncertainPage,
    };
    let mut valid = Vec::new();
    let mut rejected_rows = 0;
    for row in rows.iter().take(MAX_ROWS_PER_SECTION) {
        if row.len() > MAX_COLUMNS || row.iter().any(|cell| cell.len() > MAX_CELL_BYTES) {
            rejected_rows += 1;
            continue;
        }
        match parse_row(&shape, selected, row, headers) {
            RowRead::Ignored => {}
            RowRead::Invalid => rejected_rows += 1,
            RowRead::Valid(row) if row.key.len() <= MAX_ROW_KEY_BYTES => valid.push(row),
            RowRead::Valid(_) => rejected_rows += 1,
        }
    }
    Capture::Rows {
        rows: valid,
        rejected_rows,
        limited: rows.len() > MAX_ROWS_PER_SECTION,
    }
}

struct Columns(Vec<String>);
impl Columns {
    /// Ambiguous duplicate aliases are not silently resolved by column order.
    fn unique(&self, keys: &[&str]) -> Result<Option<usize>, ()> {
        let mut entries = self
            .0
            .iter()
            .enumerate()
            .filter(|(_, value)| keys.contains(&value.as_str()))
            .map(|(index, _)| index);
        let first = entries.next();
        if entries.next().is_some() {
            Err(())
        } else {
            Ok(first)
        }
    }

    fn prefer(&self, keys: &[&str], fallback: &[&str]) -> Result<Option<usize>, ()> {
        if let Some(value) = self.unique(keys)? {
            Ok(Some(value))
        } else {
            self.unique(fallback)
        }
    }
}

fn header_key(cell: &str) -> String {
    cell.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|value| value.to_ascii_lowercase())
        .collect()
}

struct Academic {
    title: usize,
    code: Option<usize>,
    semester: Option<usize>,
}
struct ModuleTable {
    module: Module,
    title: usize,
    date: Option<usize>,
    due_or_from: Option<usize>,
    paid_or_applied: Option<usize>,
    end_date: Option<usize>,
    sender: Option<usize>,
    detail: Option<usize>,
    code: Option<usize>,
    time: Option<usize>,
    seat: Option<usize>,
    amount: Option<usize>,
    paid: Option<usize>,
    due: Option<usize>,
    status: Option<usize>,
    portal_id: Option<usize>,
}
enum Shape {
    Timetable {
        academic: Academic,
        day: usize,
        range: Option<usize>,
        start: Option<usize>,
        end: Option<usize>,
        teacher: Option<usize>,
        teacher_code: Option<usize>,
        group: Option<usize>,
        class_type: Option<usize>,
        room: Option<usize>,
    },
    Marks {
        academic: Academic,
        earned: usize,
        maximum: usize,
        exam: usize,
        id: Option<usize>,
    },
    Result {
        academic: Academic,
        grade: Option<usize>,
        points: Option<usize>,
        credits: Option<usize>,
    },
    Module(ModuleTable),
}

fn shape(target: Section, columns: &Columns) -> Result<Option<Shape>, ()> {
    use Section::*;
    if matches!(target, Timetable | Marks | Result) {
        let Some(title) = columns.prefer(SUBJECT_NAMES, &["subject", "course"])? else {
            return Ok(None);
        };
        let academic = Academic {
            title,
            code: columns.unique(SUBJECT_CODES)?,
            semester: columns.unique(SEMESTER)?,
        };
        if target == Timetable {
            let Some(day) = columns.unique(&["day", "weekday", "dayofweek"])? else {
                return Ok(None);
            };
            let range = columns.unique(&["time", "timing", "timeslot", "classtime"])?;
            let start = columns.unique(&["start", "starttime", "from", "fromtime"])?;
            let end = columns.unique(&["end", "endtime", "to", "totime"])?;
            if range.is_none() && (start.is_none() || end.is_none()) {
                return Ok(None);
            }
            return Ok(Some(Shape::Timetable {
                academic,
                day,
                range,
                start,
                end,
                teacher: columns.unique(&["teacher", "faculty", "teachername", "facultyname"])?,
                teacher_code: columns.unique(&[
                    "ecode",
                    "teachercode",
                    "facultycode",
                    "teacherecode",
                ])?,
                group: columns.unique(&["group", "groupname", "batch", "subgroup"])?,
                class_type: columns.unique(&["type", "classtype", "sessiontype"])?,
                room: columns.unique(&["room", "roomno", "venue", "classroom"])?,
            }));
        }
        return if target == Marks {
            let (Some(earned), Some(maximum), Some(exam)) = (
                columns.unique(SCORE)?,
                columns.unique(MAXIMUM)?,
                columns.unique(EXAM)?,
            ) else {
                return Ok(None);
            };
            Ok(Some(Shape::Marks {
                academic,
                earned,
                maximum,
                exam,
                id: columns.unique(&["assessmentid", "examid", "componentid", "assessmentcode"])?,
            }))
        } else {
            let grade = columns.unique(&["grade", "lettergrade"])?;
            let points = columns.unique(&["gradepoint", "gradepoints", "gp"])?;
            if grade.is_none() && points.is_none() {
                return Ok(None);
            }
            Ok(Some(Shape::Result {
                academic,
                grade,
                credits: columns.unique(&["credit", "credits", "coursecredits", "creditvalue"])?,
                points,
            }))
        };
    }
    let (module, title_aliases): (Module, &[&str]) = match target {
        Syllabus => (
            Module::Syllabus,
            &[
                "topic",
                "unit",
                "chapter",
                "subject",
                "subjectname",
                "course",
                "coursename",
            ],
        ),
        DateSheet => (
            Module::DateSheet,
            &[
                "subject",
                "subjectname",
                "course",
                "coursename",
                "coursetitle",
                "paper",
            ],
        ),
        Notices => (
            Module::Notices,
            &["notice", "noticetitle", "announcement", "subject", "title"],
        ),
        Messages => (Module::Messages, &["subject", "title", "messagetitle"]),
        Fees => (
            Module::Fees,
            &[
                "feetype",
                "feehead",
                "head",
                "particulars",
                "description",
                "installment",
                "receiptno",
            ],
        ),
        Leaves => (
            Module::Leaves,
            &["leavetype", "reason", "leavereason", "type", "leave"],
        ),
        HostelMess => (
            Module::HostelMess,
            &[
                "hostel",
                "hostelname",
                "mess",
                "messname",
                "particulars",
                "service",
                "description",
            ],
        ),
        _ => return Ok(None),
    };
    // Named headers such as message title/body and fee type/receipt can both
    // legitimately appear. Prefer the title role instead of rejecting the table.
    let (primary, fallback) = match target {
        Fees => (
            &[
                "feetype",
                "feehead",
                "head",
                "particulars",
                "description",
                "installment",
            ][..],
            &["receiptno"][..],
        ),
        _ => (title_aliases, &[][..]),
    };
    let Some(title) = columns.prefer(primary, fallback)? else {
        return Ok(None);
    };
    let date = columns.prefer(
        match target {
            DateSheet => &["examdate"],
            Notices | Messages => &["posteddate", "receiveddate"],
            _ => &[],
        },
        &["date"],
    )?;
    let detail = columns.prefer(
        match target {
            DateSheet => &["room", "roomno", "allocatedroom"],
            Messages => &["message", "content", "details", "description"],
            _ => &[],
        },
        &[
            "details",
            "description",
            "content",
            "faculty",
            "remarks",
        ],
    )?;
    let due_or_from = match target {
        Fees => columns.unique(&["duedate"])?,
        Leaves => columns.unique(&["fromdate", "startdate"])?,
        _ => None,
    };
    let paid_or_applied = match target {
        Fees => columns.unique(&["paymentdate"])?,
        Leaves => columns.unique(&["applieddate", "applicationdate"])?,
        _ => None,
    };
    let end_date = if target == Leaves {
        columns.unique(&["enddate", "todate"])?
    } else {
        None
    };
    let sender = if target == Messages {
        columns.unique(&["sender", "sentby"])?
    } else {
        None
    };
    let code = columns.unique(&["subjectcode", "coursecode", "papercode"])?;
    let time = columns.unique(&["time", "examtime", "timing"])?;
    let seat = if target == DateSheet {
        columns.unique(&["seat", "seatno", "seatnumber"])?
    } else {
        None
    };
    let amount = columns.unique(&["amount", "feeamount", "totalamount", "fees"])?;
    let paid = columns.unique(&["paid", "paidamount", "amountpaid", "paymentamount"])?;
    let due = columns.unique(&[
        "due",
        "dueamount",
        "balance",
        "balanceamount",
        "outstandingamount",
    ])?;
    let status = columns.unique(&["status", "leavestatus", "paymentstatus", "feestatus"])?;
    if (module == Module::DateSheet && date.is_none())
        || (module == Module::Fees && amount.is_none() && paid.is_none() && due.is_none())
        || (module == Module::Leaves
            && [date, due_or_from, paid_or_applied, end_date, status]
                .into_iter()
                .all(|field| field.is_none()))
    {
        return Ok(None);
    }
    Ok(Some(Shape::Module(ModuleTable {
        module,
        title,
        date,
        due_or_from,
        paid_or_applied,
        end_date,
        sender,
        detail,
        code,
        time,
        seat,
        amount,
        paid,
        due,
        status,
        portal_id: columns.unique(&[
            "receiptno",
            "messageid",
            "noticeid",
            "applicationid",
            "recordid",
        ])?,
    })))
}

enum RowRead {
    Ignored,
    Invalid,
    Valid(VisibleRow),
}
fn cell<'a>(row: &[&'a str], column: Option<usize>) -> &'a str {
    column
        .and_then(|index| row.get(index))
        .map_or("", |value| value.trim())
}
fn optional(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

fn ignore_title(value: &str, header: &str) -> bool {
    if value.is_empty() || value.eq_ignore_ascii_case(header.trim()) {
        return true;
    }
    matches!(
        value
            .trim_end_matches(['.', '!', '…'])
            .to_ascii_lowercase()
            .as_str(),
        "total"
            | "grand total"
            | "overall"
            | "no data"
            | "no records found"
            | "no records"
            | "no results found"
            | "loading"
            | "please wait"
            | "not available"
            | "dashboard"
            | "important links"
            | "student facilitation"
            | "my attendance"
            | "pay now"
            | "logout"
    )
}

fn subject(academic: &Academic, row: &[&str]) -> Option<Subject> {
    let original = cell(row, Some(academic.title));
    let combined = [":", "|", " – ", " - ", "  "].iter().find_map(|delimiter| {
        let (head, tail) = original.split_once(delimiter)?;
        let head = head.trim();
        let tail = tail.trim();
        (!head.is_empty()
            && head.chars().any(|c| c.is_ascii_digit())
            && head.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !tail.is_empty())
        .then_some((head, tail))
    });
    let title = combined.map_or(original, |(_, name)| name);
    if !(3..=120).contains(&title.chars().count())
        || title.chars().any(char::is_control)
        || !title.chars().any(char::is_alphabetic)
    {
        return None;
    }
    let explicit_code = optional(cell(row, academic.code));
    if let (Some(explicit), Some((embedded, _))) = (explicit_code.as_deref(), combined) {
        if !explicit.eq_ignore_ascii_case(embedded) {
            return None;
        }
    }
    let code = explicit_code.or_else(|| combined.map(|(code, _)| code.to_owned()));
    Some(Subject {
        title: title.to_owned(),
        code,
    })
}

fn semester(value: &str) -> Option<u8> {
    let input = value.trim().to_ascii_lowercase();
    let number = input
        .strip_prefix("semester")
        .or_else(|| input.strip_prefix("sem"))
        .unwrap_or(&input)
        .trim_start_matches([' ', ':', '-'])
        .trim();
    if number.is_empty() || number.len() > 2 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let result = number.parse().ok()?;
    (1..=12).contains(&result).then_some(result)
}

fn semester_for(
    row: &[&str],
    column: Option<usize>,
    selected: Option<u8>,
) -> Result<Option<u8>, ()> {
    if column.is_none() {
        return Ok(selected);
    }
    let actual = semester(cell(row, column)).ok_or(())?;
    if selected.is_some_and(|expected| actual != expected) {
        Err(())
    } else {
        Ok(Some(actual))
    }
}

fn plain_number(value: &str) -> Option<f64> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
    {
        return None;
    }
    value.parse::<f64>().ok().filter(|value| value.is_finite())
}

fn key(parts: &[&str]) -> String {
    // Prefix each normalized component length to avoid collision across delimiters.
    parts
        .iter()
        .map(|part| {
            let normalized = part
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            format!("{}:{normalized}", normalized.len())
        })
        .collect()
}

fn observed_credits(value: &str) -> Option<f64> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value
        .parse::<u32>()
        .ok()
        .filter(|value| *value <= 2048)
        .map(f64::from)
}

fn parse_row(shape: &Shape, selected: Option<u8>, row: &[&str], headers: &[&str]) -> RowRead {
    match shape {
        Shape::Timetable {
            academic,
            day,
            range,
            start,
            end,
            teacher,
            teacher_code,
            group,
            class_type,
            room,
        } => {
            if ignore_title(cell(row, Some(academic.title)), headers[academic.title]) {
                return RowRead::Ignored;
            }
            let (Some(subject), Some(day), Some((starts_at, ends_at)), Ok(sem)) = (
                subject(academic, row),
                weekday(cell(row, Some(*day))),
                access_time_range(row, *range, *start, *end),
                semester_for(row, academic.semester, selected),
            ) else {
                return RowRead::Invalid;
            };
            let teacher = optional(cell(row, *teacher));
            let teacher_code = optional(cell(row, *teacher_code));
            let group = optional(cell(row, *group));
            let class_type = optional(cell(row, *class_type));
            let room = optional(cell(row, *room));
            let key = key(&[
                &sem.map_or_else(String::new, |value| value.to_string()),
                &day.to_string(),
                &starts_at.to_string(),
                &ends_at.to_string(),
                subject.code.as_deref().unwrap_or(&subject.title),
                group.as_deref().unwrap_or(""),
                class_type.as_deref().unwrap_or(""),
            ]);
            RowRead::Valid(VisibleRow {
                key,
                record: Record::Timetable {
                    subject,
                    day,
                    starts_at,
                    ends_at,
                    teacher,
                    teacher_code,
                    group,
                    class_type,
                    room,
                },
            })
        }
        Shape::Marks {
            academic,
            earned,
            maximum,
            exam,
            id,
        } => {
            if ignore_title(cell(row, Some(academic.title)), headers[academic.title]) {
                return RowRead::Ignored;
            }
            let (Some(subject), Some(earned), Some(maximum), Ok(sem)) = (
                subject(academic, row),
                plain_number(cell(row, Some(*earned))),
                plain_number(cell(row, Some(*maximum))),
                semester_for(row, academic.semester, selected),
            ) else {
                return RowRead::Invalid;
            };
            if maximum <= 0.0 || earned > maximum {
                return RowRead::Invalid;
            }
            let exam_name = cell(row, Some(*exam));
            if ignore_title(exam_name, headers[*exam]) {
                return RowRead::Invalid;
            }
            let exam = exam_name.to_owned();
            let semester = sem.map(|value| value.to_string());
            let id = cell(row, *id);
            let code_or_title = subject.code.as_deref().unwrap_or(&subject.title);
            let key = key(&[semester.as_deref().unwrap_or(""), code_or_title, &exam, id]);
            RowRead::Valid(VisibleRow {
                key,
                record: Record::Mark {
                    subject,
                    exam,
                    assessment_id: optional(id),
                    earned,
                    maximum,
                    semester,
                },
            })
        }
        Shape::Result {
            academic,
            grade,
            points,
            credits,
        } => {
            if ignore_title(cell(row, Some(academic.title)), headers[academic.title]) {
                return RowRead::Ignored;
            }
            let (Some(subject), Ok(Some(sem))) = (
                subject(academic, row),
                semester_for(row, academic.semester, selected),
            ) else {
                return RowRead::Invalid;
            };
            let semester = sem.to_string();
            let raw_grade = cell(row, *grade);
            let grade = if raw_grade.is_empty() {
                None
            } else {
                // CU's published letter table includes C+, D, E and I.
                // Normalize only the documented superscript-plus typography;
                // a visible letter never manufactures numeric grade points.
                // https://www.cuchd.in/academics/system-of-evaluation.php
                let value = raw_grade.to_ascii_uppercase().replace('⁺', "+");
                if !matches!(value.as_str(), "O" | "A+" | "A" | "B+" | "B" | "C+" | "C" | "D" | "E" | "P" | "F" | "I") {
                    return RowRead::Invalid;
                }
                Some(value)
            };
            let raw_points = cell(row, *points);
            let explicit_points = if raw_points.is_empty() {
                None
            } else {
                match plain_number(raw_points) {
                    Some(value) if value <= 10.0 => Some(value),
                    _ => return RowRead::Invalid,
                }
            };
            let raw_credits = cell(row, *credits);
            let credits = if raw_credits.is_empty() {
                None
            } else {
                let Some(value) = observed_credits(raw_credits) else {
                    return RowRead::Invalid;
                };
                Some(value)
            };
            if grade.is_none() && explicit_points.is_none() {
                return RowRead::Invalid;
            }
            let key = key(&[&semester, subject.code.as_deref().unwrap_or(&subject.title)]);
            RowRead::Valid(VisibleRow {
                key,
                record: Record::Result {
                    subject,
                    semester,
                    grade,
                    points: explicit_points,
                    credits,
                },
            })
        }
        Shape::Module(shape) => parse_module_row(shape, row, headers),
    }
}

fn normalize_date(raw: &str) -> Option<String> {
    let parts: Vec<_> = raw
        .split(|c: char| matches!(c, '-' | '/' | ',') || c.is_ascii_whitespace())
        .filter(|part| !part.is_empty())
        .take(4)
        .collect();
    let [first, second, third] = parts.as_slice() else {
        return None;
    };
    let (year, month, day): (u16, u8, u8) = if first.len() == 4 {
        (
            first.parse().ok()?,
            second.parse().ok()?,
            third.parse().ok()?,
        )
    } else {
        // A short year or a date with two possible month/day orders is not
        // a reliable date to put on the student's schedule.
        if third.len() != 4 || !third.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let year = third.parse().ok()?;
        let day = first.parse::<u8>().ok()?;
        if let Ok(number) = second.parse::<u8>() {
            if day <= 12 && number <= 12 && number != day {
                return None;
            }
        }
        let month = second.parse().ok().or_else(|| {
            let label = second.to_ascii_lowercase();
            let abbreviations = [
                ("jan", "january"),
                ("feb", "february"),
                ("mar", "march"),
                ("apr", "april"),
                ("may", "may"),
                ("jun", "june"),
                ("jul", "july"),
                ("aug", "august"),
                ("sep", "september"),
                ("oct", "october"),
                ("nov", "november"),
                ("dec", "december"),
            ];
            abbreviations
                .iter()
                .position(|(short, full)| &label == short || &label == full)
                .map(|index| index as u8 + 1)
        })?;
        (year, month, day)
    };
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => return None,
    };
    (year > 0 && (1..=days).contains(&day)).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

fn money(raw: &str) -> Result<Option<f64>, ()> {
    if raw.is_empty() {
        return Ok(None);
    }
    let lower = raw.to_ascii_lowercase();
    let body = lower
        .strip_prefix('₹')
        .or_else(|| lower.strip_prefix("inr"))
        .or_else(|| lower.strip_prefix("rs."))
        .or_else(|| lower.strip_prefix("rs"))
        .unwrap_or(&lower)
        .trim();
    let (whole, fractional) = body.split_once('.').unwrap_or((body, ""));
    if whole.is_empty()
        || (body.contains('.') && !(1..=2).contains(&fractional.len()))
        || !fractional.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(());
    }
    let groups: Vec<_> = whole.split(',').collect();
    if !groups.iter().all(|part| {
        !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
    }) {
        return Err(());
    }
    if groups.len() > 1 {
        let inside = &groups[1..groups.len() - 1];
        let west = groups[0].len() <= 3 && inside.iter().all(|part| part.len() == 3);
        let india = groups[0].len() <= 2 && inside.iter().all(|part| part.len() == 2);
        if groups.last().is_none_or(|last| last.len() != 3) || !(west || india) {
            return Err(());
        }
    }
    plain_number(&body.replace(',', "")).map(Some).ok_or(())
}

fn parse_module_row(shape: &ModuleTable, row: &[&str], headers: &[&str]) -> RowRead {
    let name = cell(row, Some(shape.title));
    if ignore_title(name, headers[shape.title]) {
        return RowRead::Ignored;
    }
    let observed_date = |column| {
        let raw = cell(row, column);
        if raw.is_empty() {
            Ok(None)
        } else {
            normalize_date(raw).map(Some).ok_or(())
        }
    };
    let (Ok(generic_date), Ok(due_or_from), Ok(paid_or_applied), Ok(end_date)) = (
        observed_date(shape.date),
        observed_date(shape.due_or_from),
        observed_date(shape.paid_or_applied),
        observed_date(shape.end_date),
    ) else {
        return RowRead::Invalid;
    };
    if shape.module == Module::Leaves
        && due_or_from.as_ref().zip(end_date.as_ref()).is_some_and(|(from, end)| from > end)
    {
        return RowRead::Invalid;
    }
    let date = due_or_from
        .as_ref()
        .or(paid_or_applied.as_ref())
        .or(generic_date.as_ref())
        .or(end_date.as_ref())
        .cloned();
    if shape.module == Module::DateSheet && date.is_none() {
        return RowRead::Invalid;
    }
    let mut amount = None;
    let mut paid = None;
    let mut due_amount = None;
    let status = optional(cell(row, shape.status));
    if shape.module == Module::Fees {
        let (Ok(total), Ok(actual_paid), Ok(due)) = (
            money(cell(row, shape.amount)),
            money(cell(row, shape.paid)),
            money(cell(row, shape.due)),
        ) else {
            return RowRead::Invalid;
        };
        if total.is_none() && actual_paid.is_none() && due.is_none() {
            return RowRead::Invalid;
        }
        if let (Some(total), Some(seen_paid), Some(due)) = (total, actual_paid, due) {
            if (total - seen_paid - due).abs() > 0.01 {
                return RowRead::Invalid;
            }
        }
        if let Some(total) = total {
            if actual_paid.is_some_and(|value| value > total)
                || due.is_some_and(|value| value > total)
            {
                return RowRead::Invalid;
            }
        }
        due_amount = due;
        // A derived amount is not an observed CUIMS column. In particular,
        // "amount + balance" never certifies a payment or a bank receipt.
        amount = total;
        paid = actual_paid;
    }
    let code = cell(row, shape.code);
    let title = if code.is_empty() {
        name.to_owned()
    } else {
        format!("{name} ({code})")
    };
    let detail = cell(row, shape.detail);
    let time = cell(row, shape.time);
    let seat =
        optional(cell(row, shape.seat)).map_or_else(String::new, |value| format!("Seat {value}"));
    let labeled_sender = optional(cell(row, shape.sender)).map(|value| format!("Sender: {value}"));
    let labeled_date = |label: &str, value: Option<&String>| {
        value.map(|value| format!("{label}: {value}"))
    };
    let dates = if shape.module == Module::Fees {
        [
            labeled_date("Due date", due_or_from.as_ref()),
            labeled_date("Payment date", paid_or_applied.as_ref()),
            None,
        ]
    } else if shape.module == Module::Leaves {
        [
            labeled_date("From date", due_or_from.as_ref()),
            labeled_date("Applied date", paid_or_applied.as_ref()),
            labeled_date("To date", end_date.as_ref()),
        ]
    } else {
        [None, None, None]
    };
    let details = [labeled_sender.as_deref().unwrap_or(""), detail, time, seat.as_str()]
        .into_iter()
        .chain(dates.iter().filter_map(Option::as_deref))
        .filter(|part| !part.is_empty() && *part != name)
        .collect::<Vec<_>>()
        .join(" · ");
    let id = cell(row, shape.portal_id);
    let key = key(&[name, code, date.as_deref().unwrap_or(""), time, id]);
    RowRead::Valid(VisibleRow {
        key,
        record: Record::Module {
            module: shape.module,
            title,
            date,
            details: optional(&details),
            amount,
            paid,
            due_amount,
            status,
        },
    })
}

fn weekday(value: &str) -> Option<u8> {
    match value.to_ascii_lowercase().as_str() {
        "mon" | "monday" => Some(1),
        "tue" | "tuesday" => Some(2),
        "wed" | "wednesday" => Some(3),
        "thu" | "thursday" => Some(4),
        "fri" | "friday" => Some(5),
        "sat" | "saturday" => Some(6),
        "sun" | "sunday" => Some(7),
        _ => None,
    }
}

fn clock(value: &str) -> Option<(u16, bool)> {
    let lowered = value.trim().to_ascii_lowercase();
    let (time, meridiem) = if let Some(time) = lowered.strip_suffix("am") {
        (time.trim_end(), Some(false))
    } else if let Some(time) = lowered.strip_suffix("pm") {
        (time.trim_end(), Some(true))
    } else {
        (lowered.as_str(), None)
    };
    let (hours, minutes) = time.split_once(':')?;
    if !(1..=2).contains(&hours.len())
        || minutes.len() != 2
        || !hours
            .bytes()
            .chain(minutes.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let hour: u16 = hours.parse().ok()?;
    let minute: u16 = minutes.parse().ok()?;
    if minute > 59 || hour > 24 || (hour == 24 && minute != 0) {
        return None;
    }
    let hour = match meridiem {
        Some(post_noon) if (1..=12).contains(&hour) => (hour % 12) + if post_noon { 12 } else { 0 },
        Some(_) => return None,
        None => hour,
    };
    Some((hour * 60 + minute, meridiem.is_some()))
}

fn access_time_range(
    row: &[&str],
    range: Option<usize>,
    start: Option<usize>,
    end: Option<usize>,
) -> Option<(u16, u16)> {
    let pair = |from, to| {
        let (start, ampm_start) = clock(from)?;
        let (end, ampm_end) = clock(to)?;
        (ampm_start == ampm_end && start < end).then_some((start, end))
    };
    let from = cell(row, start);
    let to = cell(row, end);
    let raw = cell(row, range);
    let exact = if from.is_empty() && to.is_empty() {
        None
    } else {
        Some(pair(from, to)?)
    };
    let joined = if raw.is_empty() {
        None
    } else {
        let (first, last) = raw
            .split_once(" to ")
            .or_else(|| raw.split_once(['-', '–', '—']))?;
        Some(pair(first, last)?)
    };
    match (exact, joined) {
        (Some(a), Some(b)) if a != b => None,
        (a, b) => a.or(b),
    }
}

/// Parse explicit portal profile labels only after verifying the view belongs
/// to the current account. Generic "Name" may be someone's mentor and is not
/// accepted by this slice. Conflicting visible values are not overwritten.
pub fn parse_profile_labels(verified_section: Option<Section>, pairs: &[(&str, &str)]) -> Capture {
    if verified_section != Some(Section::Profile) || pairs.len() > MAX_COLUMNS {
        return Capture::UncertainPage;
    }
    let mut profile = Profile {
        name: None,
        course: None,
        section: None,
        mentor: None,
    };
    let mut rejected_rows = 0;
    for (raw_label, raw_value) in pairs {
        if raw_label.len() > MAX_CELL_BYTES {
            return Capture::UncertainPage;
        }
        let target = match header_key(raw_label).as_str() {
            "studentname" | "studentsname" | "nameofstudent" | "studentfullname" => {
                &mut profile.name
            }
            "programname" | "programmename" | "degreeprogramme" | "degree" | "programme"
            | "program" | "coursename" | "course" => &mut profile.course,
            "section" | "classsection" | "sectionname" => &mut profile.section,
            "mentorname" | "classmentor" | "facultymentor" | "mentor" => &mut profile.mentor,
            _ => continue,
        };
        let value = raw_value.trim();
        if value.is_empty() {
            continue;
        }
        if value.len() > 240
            || value.chars().any(char::is_control)
            || ignore_title(value, raw_label)
            || matches!(
                header_key(value).as_str(),
                "coursecode"
                    | "subjectcode"
                    | "credits"
                    | "grade"
                    | "semester"
                    | "attendance"
                    | "present"
                    | "marks"
                    | "subjectname"
                    | "studentname"
                    | "programmename"
                    | "classsection"
            )
        {
            rejected_rows += 1;
            continue;
        }
        if target.as_deref().is_some_and(|previous| previous != value) {
            return Capture::UncertainPage;
        }
        *target = Some(value.to_owned());
    }
    let rows = if profile.usable() {
        vec![VisibleRow {
            key: "profile".to_owned(),
            record: Record::Profile(profile),
        }]
    } else {
        Vec::new()
    };
    Capture::Rows {
        rows,
        rejected_rows,
        limited: false,
    }
}

/// A generic Name column is student evidence only when a positively verified
/// expected student reference appears in the same visible group. The student
/// identifier is never copied into a record or status report.
pub fn parse_profile_grid(
    verified_section: Option<Section>,
    expected_student: Option<&str>,
    rows: &[&[&str]],
) -> Capture {
    if verified_section != Some(Section::Profile)
        || rows.len() > MAX_COLUMNS
        || rows.iter().any(|row| {
            row.len() > MAX_COLUMNS || row.iter().any(|cell| cell.len() > MAX_CELL_BYTES)
        })
    {
        return Capture::UncertainPage;
    }
    fn role(label: &str) -> Option<&'static str> {
        match header_key(label).as_str() {
            "uid" | "studentuid" | "universityid" | "studentuniversityid" => Some("identity"),
            "name" => Some("generic"),
            "studentname" | "studentsname" | "nameofstudent" | "studentfullname" => {
                Some("Student Name")
            }
            "programname" | "programmename" | "degreeprogramme" | "degree" | "programme"
            | "program" | "coursename" | "course" => Some("Programme Name"),
            "section" | "classsection" | "sectionname" => Some("Class Section"),
            "mentorname" | "classmentor" | "facultymentor" | "mentor" => Some("Mentor Name"),
            _ => None,
        }
    }
    fn plausible_id(value: &str) -> bool {
        (5..=24).contains(&value.len())
            && value.bytes().any(|byte| byte.is_ascii_digit())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    }
    let expected = expected_student
        .map(str::trim)
        .filter(|value| plausible_id(value));
    let mut values = Vec::new();
    let mut row_index = 0;
    while let Some(row) = rows.get(row_index) {
        row_index += 1;
        let labels: Vec<_> = row.iter().map(|cell| role(cell)).collect();
        let header = labels.iter().filter(|role| role.is_some()).count() >= 2
            && row
                .iter()
                .zip(&labels)
                .all(|(cell, role)| cell.trim().is_empty() || role.is_some());
        let group: Vec<(&str, &str)> = if header {
            let Some(data) = rows.get(row_index) else {
                continue;
            };
            if data.len() != row.len()
                || data
                    .iter()
                    .all(|value| value.trim().is_empty() || role(value).is_some())
            {
                continue;
            }
            row_index += 1;
            labels
                .into_iter()
                .zip(*data)
                .filter_map(|(label, data)| Some((label?, data.trim())))
                .collect()
        } else {
            row.windows(2)
                .filter_map(|cells| {
                    let label = role(cells[0])?;
                    role(cells[1]).is_none().then_some((label, cells[1].trim()))
                })
                .collect()
        };
        let identities: Vec<_> = group
            .iter()
            .filter_map(|(label, value)| (*label == "identity").then_some(*value))
            .collect();
        if let Some(expected) = expected {
            if identities
                .iter()
                .any(|id| plausible_id(id) && !id.eq_ignore_ascii_case(expected))
            {
                return Capture::DifferentAccount;
            }
        }
        let bound = expected.is_some_and(|expected| {
            !identities.is_empty()
                && identities
                    .iter()
                    .all(|id| id.eq_ignore_ascii_case(expected))
        });
        for (label, value) in group {
            match label {
                "identity" => (),
                "generic" if bound => values.push(("Student Name", value)),
                "generic" => (),
                _ => values.push((label, value)),
            }
        }
    }
    parse_profile_labels(verified_section, &values)
}
