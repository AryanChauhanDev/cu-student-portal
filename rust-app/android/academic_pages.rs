//! Private read-only pages; all user-supplied text is escaped and never appears in a URL.
//! Called only after the trusted local account + device gate has succeeded.
use cu_ui_model::{AccountScreens, AssessmentEntry, Module, ModuleEntry, Weekday};
use std::{collections::BTreeMap, fmt::Write};

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}
fn note(s: &str) -> String {
    format!("<p class=\"note\">{}</p>", esc(s))
}
fn optional(out: &mut String, label: &str, value: Option<&str>) {
    if let Some(s) = value.filter(|s| !s.trim().is_empty()) {
        let _ = write!(out, "<p>{}: {}</p>", esc(label), esc(s));
    }
}
fn link(out: &mut String, route: &str, label: &str, current: bool) {
    // route comes exclusively from this code's exact route table/day enum.
    let _ = write!(
        out,
        r#"<a href="/screen/{}"{}>{}</a>"#,
        route,
        if current {
            r#" aria-current="page""#
        } else {
            ""
        },
        esc(label)
    );
}
const MAIN: [(&str, &str); 4] = [
    ("marks", "Marks"),
    ("home", "Home"),
    ("timetable", "Timetable"),
    ("results", "Result"),
];
fn subjects_list(data: &AccountScreens) -> String {
    let mut out = String::new();
    let Some(rows) = &data.subjects else {
        return note("Subjects unavailable on this device.");
    };
    if rows.is_empty() {
        return note("No saved subjects.");
    }
    for row in cu_ui_model::sorted_subjects(rows, cu_ui_model::SubjectSort::Name) {
        let _ = write!(
            out,
            r#"<details class="subject-card"><summary><span class="subject-text"><strong>{}</strong>"#,
            esc(&row.name)
        );
        if !row.code.trim().is_empty() {
            let _ = write!(out, "<small>{}</small>", esc(&row.code));
        }
        if let (Some((a, t)), Some(target)) = (
            row.attendance,
            crate::course_targets::target_for(
                &row.name,
                &row.code,
                data.local.target.unwrap_or(0),
                data.local.attendance_targets.get(&row.id).copied(),
            ),
        ) {
            if let Some(f) = crate::academics::Attendance::new(a, t)
                .ok()
                .filter(|x| x.total() > 0)
                .and_then(|x| x.forecast(target).ok())
            {
                let phrase = match f.must_attend {
                    crate::academics::Required::Classes(0) => {
                        format!("Safe to miss {} at {target}%", f.can_miss)
                    }
                    crate::academics::Required::Classes(n) => {
                        format!("Attend next {n} for {target}%")
                    }
                    crate::academics::Required::Unreachable => {
                        format!("Target {target}% cannot be reached")
                    }
                };
                let _ = write!(out, "<small class=\"forecast-badge\">{phrase}</small>");
            }
        }
        out.push_str("</span>");
        if let Some((a, t)) = row.attendance.filter(|(a, t)| a <= t && *t > 0) {
            let pct = (u64::from(a) * 100 / u64::from(t)) as u8;
            let target = crate::course_targets::target_for(
                &row.name,
                &row.code,
                data.local.target.unwrap_or(0),
                data.local.attendance_targets.get(&row.id).copied(),
            );
            let tone = match target {
                Some(n) if u64::from(a) * 100 >= u64::from(t) * u64::from(n) => "on-track",
                Some(_) => "low",
                None => "unknown",
            };
            let _ = write!(
                out,
                r#"<span class="ring {tone}" style="--fill:{pct}%" aria-label="{pct}% attendance"><b>{pct}</b></span>"#
            );
        }
        if let Some(v) = data
            .local
            .latest_local
            .get(&row.id)
            .filter(|v| !v.is_empty())
        {
            out.push_str(r#"<span class="evidence-dots" aria-hidden="true">"#);
            for (_, status) in v.iter().take(5) {
                let color = match status.as_str() {
                    "Present" => "present",
                    "Absent" => "absent",
                    "Cancelled" => "cancelled",
                    _ => "unknown",
                };
                let _ = write!(out, r#"<i class="{color}"></i>"#);
            }
            out.push_str("</span>");
        }
        out.push_str("</summary>");
        optional(&mut out, "Course code", Some(&row.code));
        match row.attendance {
            Some((a, t)) if a <= t && t > 0 => {
                let _ = write!(
                    out,
                    "<p>{a} of {t} classes attended ({:.1}%)</p>",
                    100.0 * f64::from(a) / f64::from(t)
                );
            }
            Some((0, 0)) => {
                out.push_str("<p>No classes held. Attendance percentage unavailable.</p>")
            }
            _ => out.push_str("<p>Attendance unavailable.</p>"),
        }
        if let Some(dates) = data
            .local
            .latest_local
            .get(&row.id)
            .filter(|rows| !rows.is_empty())
        {
            out.push_str("<p>Latest local attendance notes:</p><ul class=\"marks-strip\">");
            for (date, status) in dates.iter().take(5) {
                let class = match status.as_str() {
                    "Present" => "present",
                    "Absent" => "absent",
                    "Cancelled" => "cancelled",
                    _ => "unknown",
                };
                let _ = write!(
                    out,
                    "<li class=\"{class}\">{} · {}</li>",
                    esc(date),
                    esc(status)
                );
            }
            out.push_str("</ul>");
        }
        if let Some(cr) = row.credits {
            let _ = write!(out, "<p>Credits: {cr}</p>");
        }
        if row.id > 0 {
            link(
                &mut out,
                &format!("subject-{}", row.id),
                "Open subject detail",
                false,
            );
        }
        out.push_str("</details>");
    }
    out
}
fn home(a: &AccountScreens) -> String {
    let greeting = match a.clock.and_then(|c| c.minute) {
        Some(0..=719) => "Good morning",
        Some(720..=1079) => "Good afternoon",
        Some(1080..=1439) => "Good evening",
        _ => "Welcome",
    };
    let mut s = format!(
        r#"<header class="identity-header">{}<div><p>{greeting}</p>"#,
        photo(a)
    );
    if let Some(name) = a.display_name.as_deref().filter(|n| !n.trim().is_empty()) {
        let _ = write!(s, "<h2>{}</h2>", esc(name));
    }
    s.push_str("</div></header><section class=\"identity-strip\">");
    optional(&mut s, "Course", a.course.as_deref());
    optional(&mut s, "Mentor", a.mentor.as_deref());
    optional(&mut s, "Section", a.local.section.as_deref());
    let cgpa = if a.cgpa_hidden {
        "Hidden".into()
    } else {
        a.cgpa
            .filter(|v| (0.0..=10.0).contains(v))
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "Unavailable".into())
    };
    let _ = write!(
        s,
        "<p>CGPA: {cgpa}</p></section><h2>Quick access</h2><nav aria-label=\"Quick access\">"
    );
    for (route, label) in [
        ("messages", "Messages"),
        ("prediction", "Prediction"),
        ("datesheet", "Date Sheet"),
        ("leaves", "Leaves"),
        ("notices", "Notices"),
        ("fees", "Fees"),
        ("hostel", "Hostel & Mess"),
        ("idcard", "ID Card"),
    ] {
        link(&mut s, route, label, false);
    }
    s.push_str("</nav><nav aria-label=\"Home options\">");
    for (r, l) in [
        ("subjects", "All subjects"),
        ("settings", "Settings"),
        ("more", "More"),
    ] {
        link(&mut s, r, l, false);
    }
    s.push_str("</nav><h2>Subjects</h2>");
    if let Some(rows) = a.subjects.as_ref().filter(|rows| rows.len() > 1) {
        s.push_str("<details><summary>Sort subjects</summary>");
        for (order, title) in [
            (
                cu_ui_model::SubjectSort::LowestAttendance,
                "Lowest attendance first",
            ),
            (cu_ui_model::SubjectSort::Credits, "Highest credits first"),
            (cu_ui_model::SubjectSort::Name, "By name"),
        ] {
            let _ = write!(s, "<h3>{title}</h3><ol>");
            for row in cu_ui_model::sorted_subjects(rows, order) {
                if row.id > 0 {
                    s.push_str("<li>");
                    link(&mut s, &format!("subject-{}", row.id), &row.name, false);
                    s.push_str("</li>");
                }
            }
            s.push_str("</ol>");
        }
        s.push_str("</details>");
    }
    s.push_str(&subjects_list(a));
    s
}
fn time(m: u16) -> String {
    let h = m / 60;
    format!(
        "{}:{:02} {}",
        match h % 12 {
            0 => 12,
            h => h,
        },
        m % 60,
        if h < 12 { "AM" } else { "PM" }
    )
}
fn schedule(a: &AccountScreens, selected: Option<Weekday>) -> String {
    let day = selected.or_else(|| a.clock.map(|c| c.day));
    let entries = a.timetable.as_deref();
    let mut s = String::from(r#"<nav aria-label="Choose weekday" class="days">"#);
    for d in Weekday::DAYS {
        let label = entries.map_or_else(
            || d.label().to_owned(),
            |e| {
                format!(
                    "{} ({})",
                    d.label(),
                    e.iter().filter(|r| r.day == d).count()
                )
            },
        );
        link(
            &mut s,
            &format!("timetable-{}", d.iso()),
            &label,
            day == Some(d),
        );
    }
    s.push_str("</nav>");
    let Some(d) = day else {
        s.push_str(&note("Choose a weekday. Current local day unavailable."));
        return s;
    };
    let today = a.clock.map(|c| c.day) == Some(d);
    let _ = write!(
        s,
        "<h2>{}{}</h2>",
        d.label(),
        if today { " · Today" } else { "" }
    );
    let Some(entries) = entries else {
        s.push_str(&note("Timetable unavailable on this device."));
        return s;
    };
    let mut rows: Vec<_> = entries.iter().filter(|r| r.day == d).collect();
    rows.sort_by_key(|r| r.start);
    if rows.is_empty() {
        s.push_str(&note("No classes scheduled for this day."));
        return s;
    }
    let minute = a
        .clock
        .filter(|_| today)
        .and_then(|c| c.minute)
        .filter(|m| *m < 1440);
    let next = minute.and_then(|m| {
        rows.iter()
            .position(|r| r.start > m && r.start < r.end && r.end <= 1440)
    });
    for (i, r) in rows.iter().enumerate() {
        let _ = write!(
            s,
            r#"<article class="schedule-card"><h3>{}</h3>"#,
            esc(&r.subject)
        );
        if r.start < r.end && r.end <= 1440 {
            let marker = if minute.is_some_and(|m| (r.start..r.end).contains(&m)) {
                "Now · "
            } else if next == Some(i) {
                "Up next · "
            } else {
                ""
            };
            let _ = write!(s, "<p>{marker}{} – {}</p>", time(r.start), time(r.end));
        } else {
            s.push_str(&note("Time unavailable."));
        }
        for (label, raw) in [
            ("Course code", &r.code),
            ("Teacher", &r.teacher),
            ("Teacher code", &r.teacher_code),
            ("Room", &r.room),
            ("Group", &r.group),
            ("Class type", &r.kind),
        ] {
            optional(&mut s, label, Some(raw));
        }
        s.push_str("</article>");
    }
    s
}
fn score(row: &AssessmentEntry) -> Option<(f64, f64)> {
    let (v, m) = (row.earned?, row.maximum?);
    (m.is_finite() && m > 0.0 && v.is_finite() && (0.0..=m).contains(&v)).then_some((v, m))
}
fn radar(groups: &BTreeMap<(String, i64), Vec<&AssessmentEntry>>) -> String {
    let mut valid = Vec::new();
    for rows in groups.values() {
        if let Some((e, m)) = rows
            .iter()
            .try_fold((0.0, 0.0), |(e, m), r| {
                score(r).map(|(n, d)| (e + n, m + d))
            })
            .filter(|(e, m)| e.is_finite() && m.is_finite() && *m > 0.)
        {
            valid.push((&rows[0].subject, rows[0].subject_id, e / m, rows.len()));
        }
    }
    let mut s = String::from("<h2>Performance radar</h2>");
    if valid.len() < 3 {
        return s + &note("At least three subjects with complete scores are needed for the chart.");
    }
    let mut polygon = String::new();
    let mut axes = String::new();
    let mut table = String::new();
    let mut points = String::new();
    let mut chart_labels = String::new();
    let mut choices = String::new();
    let mut rings = String::new();
    for level in [0.25, 0.5, 0.75, 1.0] {
        let mut frame = String::new();
        for idx in 0..valid.len() {
            let theta = std::f64::consts::TAU * idx as f64 / valid.len() as f64
                - std::f64::consts::FRAC_PI_2;
            let _ = write!(
                frame,
                "{:.2},{:.2} ",
                100. + 78. * level * theta.cos(),
                100. + 78. * level * theta.sin()
            );
        }
        let _ = write!(
            rings,
            r##"<polygon points="{frame}" fill="none" stroke="#393939" />"##
        );
    }
    for (i, (name, id, f, exams)) in valid.iter().enumerate() {
        let angle =
            std::f64::consts::TAU * (i as f64) / (valid.len() as f64) - std::f64::consts::FRAC_PI_2;
        let (x, y) = (angle.cos(), angle.sin());
        let _ = write!(
            axes,
            r##"<line x1="100" y1="100" x2="{:.2}" y2="{:.2}" stroke="#777"/>"##,
            100. + x * 78.,
            100. + y * 78.
        );
        let _ = write!(
            polygon,
            "{:.2},{:.2} ",
            100. + x * 78. * f,
            100. + y * 78. * f
        );
        let short: String = name.chars().take(12).collect();
        let lx = 100. + 90. * x;
        let ly = (100. + 90. * y).clamp(9., 182.);
        let align = if x < -0.25 {
            "start"
        } else if x > 0.25 {
            "end"
        } else {
            "middle"
        };
        let _ = write!(
            chart_labels,
            r#"<text x="{lx:.1}" y="{ly:.1}" text-anchor="{align}" class="axis-label"><tspan x="{lx:.1}">{}</tspan><tspan x="{lx:.1}" dy="8">{:.0}%</tspan></text>"#,
            esc(&short),
            100. * f
        );
        if *id > 0 {
            let unit = if *exams == 1 { "exam" } else { "exams" };
            let label = esc(&format!("{name}: {:.1}% ({exams} {unit})", 100. * f));
            let (cx, cy) = (100. + 78. * x * f, 100. + 78. * y * f);
            let _ = write!(
                points,
                r##"<circle cx="{cx:.2}" cy="{cy:.2}" r="3.2" fill="#e64561"/>"##
            );
            let _ = write!(
                choices,
                r#"<input type="radio" id="radar-point-{id}" class="radar-pick" name="radar-subject" aria-label="{label}" aria-controls="picked-{id}" style="--x:{:.2}%;--y:{:.2}%"><output id="picked-{id}" class="radar-selection">{label}</output>"#,
                cx / 2.,
                cy / 2.
            );
            let _ = write!(
                table,
                r#"<li><label for="radar-point-{id}">Show {label} on the chart</label>"#
            );
            link(
                &mut table,
                &format!("subject-{id}"),
                &format!("Open {name} subject details"),
                false,
            );
            table.push_str("</li>");
        }
    }
    let avg = valid.iter().map(|r| r.2).sum::<f64>() * 100. / valid.len() as f64;
    let _ = write!(
        s,
        r##"<p>{avg:.1}% average across {} subjects with complete assessments.</p><div class="radar-control" role="radiogroup" aria-label="Select a subject on the marks radar"><svg role="img" aria-label="Subject marks radar" class="radar" viewBox="0 0 200 200" width="200" height="200">{rings}{axes}<polygon points="{polygon}" fill="#b22e42" fill-opacity=".28" stroke="#e64561" stroke-width="2"/>{chart_labels}{points}</svg>{choices}</div><details class="radar-index"><summary>Subject percentages</summary><ul>{table}</ul></details>"##,
        valid.len()
    );
    s
}
fn marks(a: &AccountScreens) -> String {
    let rows = a.marks.as_deref().unwrap_or_default();
    let mut s = String::new();
    if let (Some(roster), Some(exams)) = (&a.local.marks_roster, a.local.saved_assessments) {
        let _ = write!(
            s,
            "<p>{} saved subjects · {exams} saved exams</p>",
            roster.len()
        );
    }
    link(&mut s, "autosync", "Refresh marks from CUIMS", false);
    let mut grouped = BTreeMap::new();
    for r in rows {
        grouped
            .entry((r.subject.to_lowercase(), r.subject_id))
            .or_insert_with(Vec::new)
            .push(r);
    }
    if !rows.is_empty() {
        s.push_str(&radar(&grouped));
    } else if a.marks.is_some() {
        s.push_str(&note("No saved assessments."));
    } else {
        s.push_str(&note("Marks unavailable on this device."));
    }
    if let Some(cards) = a.local.marks_syllabus.as_ref().filter(|v| !v.is_empty()) {
        s.push_str("<section><h2>Syllabus</h2><p>Saved syllabus entries on this device.</p>");
        for (title, body) in cards {
            let _ = write!(s, "<article><h3>{}</h3>", esc(title));
            if !body.trim().is_empty() {
                let _ = write!(s, "<p>{}</p>", esc(body));
            }
            s.push_str("</article>");
        }
        s.push_str("</section>");
    }
    let mut roster: BTreeMap<_, _> = rows
        .iter()
        .map(|r| {
            (
                (r.subject.to_lowercase(), r.subject_id),
                (&r.subject, &r.code),
            )
        })
        .collect();
    for (id, name, code) in a.local.marks_roster.iter().flatten() {
        roster.insert((name.to_lowercase(), *id), (name, code));
    }
    if !roster.is_empty() {
        s.push_str("<h2>Assessment details</h2>");
    }
    for (key, (name, code)) in &roster {
        let group = grouped.get(key).map(Vec::as_slice).unwrap_or_default();
        if group.is_empty() {
            let _=write!(s,"<details class=\"assessment-entry\" name=\"selected-mark\"><summary>{} · 0 saved exams</summary><p>Marks unavailable.</p>",esc(name));
            optional(&mut s, "Course code", Some(code));
            s.push_str("</details>");
            continue;
        }
        let _ = write!(
            s,
            "<details class=\"assessment-entry\" name=\"selected-mark\"><summary>{} · {} {}</summary>",
            esc(name),
            group.len(),
            if group.len() == 1 {
                "assessment"
            } else {
                "assessments"
            }
        );
        optional(&mut s, "Course code", Some(&group[0].code));
        let sums = group.iter().try_fold((0.0, 0.0), |(e, m), r| {
            score(r).map(|(v, max)| (e + v, m + max))
        });
        if let Some((e, m)) = sums.filter(|(e, m)| e.is_finite() && m.is_finite() && *m > 0.0) {
            let _ = write!(s, "<p>{:.1}% overall</p>", (e / m) * 100.0);
        }
        for r in group {
            let _ = write!(s, "<h3>{}</h3>", esc(&r.exam));
            optional(&mut s, "Date", Some(&r.date));
            if let Some((v, m)) = score(r) {
                let _ = write!(s, "<p>{v} / {m}</p>");
            } else {
                s.push_str(&note("Score unavailable."));
            }
        }
        s.push_str("</details>");
    }
    s
}
fn results(a: &AccountScreens) -> String {
    let Some(rows) = &a.results else {
        return note("Results unavailable on this device.");
    };
    if rows.is_empty() {
        return note("No saved result rows.");
    }
    let cgpa = if a.cgpa_hidden {
        "Hidden".into()
    } else {
        a.cgpa
            .filter(|v| v.is_finite() && (0.0..=10.0).contains(v))
            .map_or_else(|| "Unavailable".into(), |v| format!("{v:.2}"))
    };
    let mut s = format!("<p class=\"cumulative\">Reported CGPA: {cgpa}</p>");
    let mut semesters = BTreeMap::new();
    for r in rows {
        semesters
            .entry(r.semester.filter(|n| (1..=20).contains(n)))
            .or_insert_with(Vec::new)
            .push(r);
    }
    if !a.cgpa_hidden && semesters.keys().filter(|n| n.is_some()).count() > 1 {
        s.push_str("<details><summary>Progress across saved semesters</summary><p>Credit-weighted cumulative trend from saved grades, not the university’s reported CGPA.</p>");
        let mut all = Vec::new();
        let unplaced = semesters.contains_key(&None);
        for (term, rows) in &semesters {
            let Some(sem) = term else {
                continue;
            };
            all.extend(rows.iter().map(|r| (r.points, r.credits.map(u32::from))));
            let weighted = if unplaced {
                None
            } else {
                crate::academics::weighted_grade(all.iter().copied())
            };
            let n = weighted.map_or_else(|| "Unavailable".into(), |v| format!("{v:.2}"));
            let _ = write!(s, "<p>Through semester {sem}: {n}</p>");
        }
        s.push_str("</details>");
    }
    for (idx, (term, mut rows)) in semesters.into_iter().rev().enumerate() {
        rows.sort_by_cached_key(|r| (r.subject.to_lowercase(), r.code.to_lowercase()));
        let heading = term.map_or_else(
            || "Semester not reported".into(),
            |n| format!("Semester {n}"),
        );
        let opened = if idx == 0 { " open" } else { "" };
        let _ = write!(
            s,
            r#"<details class="term" name="semester-selector"{opened}><summary><h2>{heading}</h2></summary>"#
        );
        if term.is_some() {
            let weighted = crate::academics::weighted_grade(
                rows.iter().map(|r| (r.points, r.credits.map(u32::from))),
            );
            let n = weighted.map_or_else(|| "Unavailable".into(), |v| format!("{v:.2}"));
            let _ = write!(s, "<p>SGPA from saved grade points and credits: {n}</p>");
        }
        for r in rows {
            let badge = if r.grade.trim().is_empty() {
                "Unavailable"
            } else {
                r.grade.trim()
            };
            let _ = write!(
                s,
                r#"<article class="grade-card"><div class="grade-head"><h3>{}</h3><span class="grade-pill" aria-label="Grade: {}">{}</span></div>"#,
                esc(&r.subject),
                esc(badge),
                esc(badge)
            );
            optional(&mut s, "Course code", Some(&r.code));
            let text = r
                .points
                .filter(|v| (0.0..=10.0).contains(v))
                .map(|v| v.to_string())
                .unwrap_or_else(|| "Unavailable".into());
            let _ = write!(
                s,
                "<p>Grade points: {text}</p><p>Credits: {}</p></article>",
                r.credits
                    .map_or_else(|| "Unavailable".into(), |n| n.to_string())
            );
        }
        s.push_str("</details>");
    }
    s
}
fn money(paise: u64) -> String {
    format!("₹{}.{:02}", paise / 100, paise % 100)
}
fn module_page(a: &AccountScreens, m: Module) -> String {
    let Some(rows) = &a.modules else {
        return note("This section is unavailable on this device.");
    };
    let rows: Vec<&ModuleEntry> = rows.iter().filter(|r| r.module == m).collect();
    if rows.is_empty() {
        return note("No saved entries in this section.");
    }
    let mut s = String::new();
    if m == Module::Fees {
        let latest = rows.first().and_then(|r| r.current_fee_snapshot);
        let totals = rows.iter().try_fold((0u64, 0u64), |(ta, tp), row| {
            if matches!(
                row.status.as_str(),
                "Payment status unavailable" | "Due amount only" | "Paid receipt"
            ) {
                return None;
            }
            let (a, p) = (row.amount_paise?, row.paid_paise?);
            if latest.is_none()
                || latest != row.current_fee_snapshot
                || p > a
                || row
                    .recorded_due_paise
                    .is_some_and(|d| Some(d) != a.checked_sub(p))
            {
                return None;
            }
            Some((ta.checked_add(a)?, tp.checked_add(p)?))
        });
        if let Some((a, p)) = totals {
            let _ = write!(
                s,
                "<p>Listed items from one saved fee snapshot. Total: {} · Paid: {} · Due: {}</p>",
                money(a),
                money(p),
                money(a - p)
            );
        } else {
            s.push_str(&note(
                "Full fee totals unavailable. Individual entries follow.",
            ));
        }
    }
    for r in rows {
        let _ = write!(s, "<article><h2>{}</h2>", esc(&r.title));
        if !r.body.is_empty() {
            let _ = write!(s, "<p>{}</p>", esc(&r.body));
        }
        optional(&mut s, "Date", Some(&r.date));
        if m==Module::DateSheet {
            if let Some(label)=a.local.today_epoch_day.and_then(|today|crate::civil_day::countdown(today,&r.date)){
                let _=write!(s,"<p><strong>{}</strong></p>",esc(&label));
            }
        }
        optional(&mut s, "Status", Some(&r.status));
        if m == Module::Fees {
            if let Some(v) = r.recorded_due_paise {
                let _ = write!(s, "<p>Recorded balance due: {}</p>", money(v));
            }
            if let Some(v) = r.amount_paise {
                let _ = write!(s, "<p>Recorded amount: {}</p>", money(v));
            }
            if let Some(v) = r.paid_paise {
                let _ = write!(s, "<p>Paid: {}</p>", money(v));
            }
        }
        s.push_str("</article>");
    }
    s
}
pub(super) fn content(route: &str, a: &AccountScreens) -> Option<(&'static str, String)> {
    let (title, mut s) = match route {
        "home" => ("Home", home(a)),
        "marks" => ("Marks", marks(a)),
        "results" => ("Result", results(a)),
        "timetable" => ("Timetable", schedule(a, None)),
        "subjects" => ("Subjects", subjects_list(a)),
        "more" => ("More", more()),
        "settings" => ("Settings", settings(a)),
        "prediction" => ("Prediction", predictions(a, 30)),
        "sync" | "autosync" => (
            "CUIMS",
            String::from(
                r#"<p>Open the official portal. A visited page is not a saved record.</p><a href="/portal/students">Open CUIMS Students</a><a href="/portal/uims">Open CUIMS UIMS</a>"#,
            ),
        ),
        _ if route.starts_with("subject-") => {
            let cu_ui_model::Destination::Screen(cu_ui_model::Route::Subject(id)) =
                cu_ui_model::destination(route)?
            else {
                return None;
            };
            ("Subject details", scoped_subject(a, id))
        }
        _ if route.starts_with("prediction-") => {
            let cu_ui_model::Destination::Horizon(days) = cu_ui_model::destination(route)? else {
                return None;
            };
            ("Prediction", predictions(a, days))
        }
        "idcard" => {
            let mut body = photo(a);
            optional(&mut body, "Student", a.display_name.as_deref());
            optional(&mut body, "Course", a.course.as_deref());
            optional(&mut body, "Section", a.local.section.as_deref());
            if a.local.native.uid {
                if let Some(uid) = &a.local.revealed_uid {
                    optional(&mut body, "University UID", Some(uid));
                    link(&mut body, "hide-uid", "Hide UID", false);
                } else {
                    body.push_str("<p>University UID: hidden.</p>");
                    link(&mut body, "reveal-uid", "Show UID for this view", false);
                }
            } else {
                body.push_str("<p>University UID: hidden.</p>");
            }
            if a.local.native.photo {
                link(&mut body, "select-photo", "Choose profile photo", false);
            }
            body.push_str(
                "<p>For personal reference only; this is not an official university ID.</p>",
            );
            ("ID Card", body)
        }
        _ if route.starts_with("timetable-") => {
            let day = Weekday::DAYS
                .into_iter()
                .find(|d| route == format!("timetable-{}", d.iso()))?;
            ("Timetable", schedule(a, Some(day)))
        }
        _ => {
            let m = Module::ALL.into_iter().find(|m| m.id() == route)?;
            (m.label(), module_page(a, m))
        }
    };
    if a.local.native.sync_tools && matches!(route, "settings" | "sync" | "autosync") {
        s.push_str(r#"<section aria-label="Local sync tools"><h2>Sync tools</h2><p>Only paste academic records you intend to review. Pasted rows are local and never reported as official CUIMS data.</p><a href="/action/manual-import">Paste an academic table for local review</a><a href="/screen/copy-sync-status">Copy redacted sync status</a></section>"#);
    }
    match cu_ui_model::destination(route).map(|d| d.route()) {
        Some(cu_ui_model::Route::Subjects) => manual_actions(&mut s, a, "subject", None),
        Some(cu_ui_model::Route::Marks) => manual_actions(&mut s, a, "assessment", None),
        Some(cu_ui_model::Route::Timetable) => manual_actions(&mut s, a, "slot", None),
        Some(cu_ui_model::Route::Result) => manual_actions(&mut s, a, "result", None),
        Some(cu_ui_model::Route::Module(m)) => manual_actions(&mut s, a, "module", Some(m.id())),
        _ => {}
    }
    s.push_str("<nav aria-label=\"Academic pages\">");
    for (id, label) in MAIN {
        link(
            &mut s,
            id,
            label,
            route == id || (id == "timetable" && route.starts_with("timetable-")),
        );
    }
    s.push_str("</nav>");
    Some((title, s))
}

fn photo(a: &AccountScreens) -> String {
    if let Some(pic) = &a.local.photo {
        return format!(
            r#"<img class="avatar" alt="Selected profile photo" width="64" height="64" src="{}">"#,
            pic.data_uri()
        );
    }
    let letter = a
        .display_name
        .as_deref()
        .and_then(|s| s.trim().chars().next())
        .map_or_else(|| "•".into(), |c| c.to_uppercase().to_string());
    format!(
        "<span class=\"avatar\" aria-hidden=\"true\">{}</span>",
        esc(&letter)
    )
}
fn forecast_subject(a: &AccountScreens, r: &cu_ui_model::SubjectRow, days: u8) -> String {
    use crate::academics::{scheduled_classes, Attendance, Required};
    let Some(observed) = r
        .attendance
        .and_then(|(a, t)| Attendance::new(a, t).ok())
        .filter(|v| v.total() > 0)
    else {
        return note("Attendance unavailable. A forecast needs observed class counts.");
    };
    let target = crate::course_targets::target_for(
        &r.name,
        &r.code,
        a.local.target.unwrap_or(0),
        a.local.attendance_targets.get(&r.id).copied(),
    );
    let mut out = format!(
        "<p>{}/{} attended · {:.1}%</p>",
        observed.attended(),
        observed.total(),
        observed.percentage().unwrap_or(0.0)
    );
    if let Some(t) = target {
        if let Ok(f) = observed.forecast(t) {
            let msg = match f.must_attend {
                Required::Classes(0) => {
                    format!("Safe to miss up to {} classes at {t}%.", f.can_miss)
                }
                Required::Classes(n) => format!("Attend the next {n} classes to reach {t}%."),
                Required::Unreachable => {
                    format!("The target of {t}% cannot be reached from these counts.")
                }
            };
            out.push_str(&note(&msg));
        }
    } else {
        out.push_str(&note("Attendance target unavailable."));
    }
    let planned = a
        .clock
        .and_then(|clock| {
            a.timetable.as_ref().and_then(|_| {
                let weekdays = a
                    .local
                    .weekdays
                    .get(&r.id)
                    .map(|v| v.iter().map(|d| d.iso()).collect::<Vec<_>>())
                    .unwrap_or_default();
                scheduled_classes(clock.day.iso(), u32::from(days), &weekdays).ok()
            })
        })
        .and_then(|n| u32::try_from(n).ok());
    match planned {
        Some(0) => out.push_str(&note("No classes in the saved timetable for this period.")),
        Some(n) => {
            let projected = observed
                .after(n, 0)
                .ok()
                .and_then(|p| p.percentage())
                .zip(observed.after(0, n).ok().and_then(|p| p.percentage()));
            if let Some((miss, attend)) = projected {
                let unit = if n == 1 { "class" } else { "classes" };
                let _=write!(out,"<p>{n} scheduled {unit} in {days} days. Miss all: {miss:.1}%. Attend all: {attend:.1}%.</p>");
            } else {
                out.push_str(&note("Projection unavailable."));
            }
        }
        None => out.push_str(&note(
            "Schedule or local day unavailable; no future class count was assumed.",
        )),
    };
    out
}
fn predictions(a: &AccountScreens, days: u8) -> String {
    let mut out=format!("<p>Forecast window: {days} days. Based on saved classes, not a change to CUIMS.</p><nav class=\"days\" aria-label=\"Forecast period\">");
    let mut changes = vec![
        7,
        30,
        60,
        90,
        days,
        days.saturating_sub(1).max(7),
        (days + 1).min(90),
    ];
    changes.sort_unstable();
    changes.dedup();
    for d in changes {
        link(
            &mut out,
            &format!("prediction-{d}"),
            &format!("{d} days"),
            d == days,
        );
    }
    out.push_str("</nav>");
    if a.local.native.horizon_picker {link(&mut out,&format!("choose-horizon-{days}"),"Choose any forecast window (slider)",false);}
    link(
        &mut out,
        "forecast",
        "Lock saved academics and open the separate what-if calculator",
        false,
    );
    match &a.subjects {
        None => out.push_str(&note("Subjects unavailable.")),
        Some(v) if v.is_empty() => out.push_str(&note("No saved subjects.")),
        Some(rows) => {
            for r in rows {
                let _ = write!(out, "<article><h2>{}</h2>", esc(&r.name));
                out.push_str(&forecast_subject(a, r, days));
                out.push_str("</article>");
            }
        }
    }
    out
}
fn scoped_subject(a: &AccountScreens, id: i64) -> String {
    let Some(r) = a
        .subjects
        .as_ref()
        .and_then(|v| v.iter().find(|r| r.id == id))
    else {
        return note("Subject unavailable in the current account.");
    };
    let mut s = format!("<h2>{}</h2>", esc(&r.name));
    optional(&mut s, "Course code", Some(&r.code));
    s.push_str("<h3>Timetable</h3>");
    match &a.timetable {
        None => s.push_str(&note("Subject timetable unavailable.")),
        Some(v) if v.is_empty() => s.push_str(&note("No saved classes.")),
        Some(v) => {
            // Use only class rows that the scoped loader explicitly attached to this subject.
            for (d, start, end, room) in a.local.subject_slots.get(&id).into_iter().flatten() {
                let _ = write!(
                    s,
                    "<p>{}: {} – {} · {}</p>",
                    d.label(),
                    time(*start),
                    time(*end),
                    esc(room)
                );
            }
            if !v.is_empty() && !a.local.subject_slots.contains_key(&id) {
                s.push_str(&note("No linked class times available."));
            }
        }
    }
    s.push_str("<div class=\"pair\"><section><h3>Prediction</h3>");
    s.push_str(&forecast_subject(a, r, 30));
    s.push_str("</section><section><h3>Course plan</h3>");
    match &a.local.course_plan {
        Some(rows) if !rows.is_empty() => {
            for (title, body) in rows {
                let _ = write!(
                    s,
                    "<details><summary>{}</summary><p>{}</p></details>",
                    esc(title),
                    esc(body)
                );
            }
        }
        _ => s.push_str(&note("No linked course plan available.")),
    };
    s.push_str("</section></div><h3>Local attendance notes</h3><p>Manually recorded on this device, not official CUIMS history.</p>");
    match &a.local.recent_attendance {
        Some(v) if !v.is_empty() => {
            for (date, status) in v.iter().take(10) {
                let _ = write!(s, "<p>{} · {}</p>", esc(date), esc(status));
            }
        }
        _ => s.push_str(&note("No dated attendance entries available.")),
    };
    if a.local.native.attendance_note {
        s.push_str("<p>Present and absent notes contribute to this local subject’s forecast. Cancelled classes do not. University attendance is unchanged.</p>");
        link(&mut s,&format!("new-attendance-note-{id}"),"Add local attendance note",false);
        if a.local.recent_attendance.as_ref().is_some_and(|v|!v.is_empty()) {
            link(&mut s,&format!("correct-attendance-note-{id}"),"Correct a saved local note",false);
        }
    }
    link(&mut s, "subjects", "All subjects", false);
    s
}
fn more() -> String {
    let mut s = String::from("<nav aria-label=\"More options\">");
    for r in cu_ui_model::MORE_ACTIONS {
        if let Some(id) = cu_ui_model::path_for_route(r) {
            link(&mut s, &id, r.label(), false);
        }
    }
    s.push_str("</nav>");
    s
}
fn settings(a: &AccountScreens) -> String {
    let n = &a.local.native;
    let mut s = String::from("<h2>Local profile</h2>");
    for (label, v) in [
        ("Student", &a.display_name),
        ("Course", &a.course),
        ("Section", &a.local.section),
        ("Mentor", &a.mentor),
    ] {
        optional(&mut s, label, v.as_deref());
    }
    if n.profile {
        link(&mut s, "edit-profile", "Edit local profile", false);
    }
    if n.photo {
        link(&mut s, "select-photo", "Choose profile photo", false);
    }
    s.push_str("<h2>Display and attendance</h2>");
    if let Some(d) = a.local.dark_theme {
        s.push_str(&note(if d { "Dark theme" } else { "Light theme" }));
    }
    if let Some(t) = a.local.target {
        let _ = write!(
            s,
            "<p>Attendance target: {t}% (professional development subjects normally use 90%).</p>"
        );
    }
    if n.preferences {
        link(
            &mut s,
            "edit-preferences",
            "Change display or attendance target",
            false,
        );
    }
    s.push_str("<h2>Data and privacy</h2>");
    link(&mut s, "sync", "Open CUIMS", false);
    if n.privacy {
        link(&mut s, "manage-privacy", "Lock and privacy settings", false);
        link(&mut s, "clear-academic-records", "Review clearing local academic records", false);
    }
    if n.backup {
        link(&mut s, "export-backup", "Export encrypted backup", false);
        link(&mut s, "import-backup", "Review an encrypted backup for import", false);
        link(&mut s, "import-legacy-backup", "Review legacy academic JSON as local data", false);
    }
    if n.logout {
        link(&mut s, "logout-review", "Review sign-out", false);
    }
    s.push_str("<h2>About</h2><p>CU Student Portal · Rust rewrite. Local changes do not modify university records.</p>");
    s
}
fn manual_actions(s: &mut String, a: &AccountScreens, kind: &str, slug: Option<&str>) {
    if !a.local.native.editors {
        return;
    }
    let label = match kind {
        "subject" => "subject",
        "slot" => "class",
        "assessment" => "assessment",
        "result" => "semester result",
        "module" => "entry",
        _ => return,
    };
    let add = if let Some(m) = slug {
        format!("new-module-{m}")
    } else {
        format!("new-{kind}")
    };
    link(s, &add, &format!("Add local {label}"), false);
    for (record_kind, id, title) in &a.local.manual_ids {
        let matches = match slug {
            Some(m) => record_kind == m,
            None => record_kind == kind,
        };
        if matches && *id > 0 {
            link(
                s,
                &format!("edit-{kind}-{id}"),
                &format!("Edit {title}"),
                false,
            );
        }
    }
}
#[cfg(test)]
mod workbench_render_tests {
    use super::*;
    #[test]
    fn radar_requires_complete_known_scores_not_fabricated_zero() {
        let mut a = AccountScreens::default();
        let row = |id, e, m| AssessmentEntry {
            subject_id: id,
            subject: format!("Course {id}"),
            code: String::new(),
            exam: "Exam".into(),
            date: String::new(),
            earned: e,
            maximum: m,
        };
        a.marks = Some(vec![
            row(1, Some(0.), Some(10.)),
            row(2, Some(8.), Some(10.)),
            row(3, None, Some(10.)),
        ]);
        assert!(!marks(&a).contains("<polygon"));
        a.marks.as_mut().unwrap()[2].earned = Some(10.);
        let s = marks(&a);
        assert!(s.contains("<polygon"));
        assert!(s.contains("60.0% average"));
        assert!(s.contains("Course 1: 0.0%"));
    }
    #[test]
    fn id_photo_renders_decoded_pixels_only_uid_only_on_explicit_reveal() {
        let mut a = AccountScreens::default();
        a.local.revealed_uid = Some("SYNTHETIC_PRIVATE".into());
        a.local.photo = cu_ui_model::LocalPhoto::from_rgba(1, 1, &[7, 8, 9, 255]);
        let (_, h) = content("idcard", &a).unwrap();
        assert!(h.contains("data:image/bmp;base64,"));
        assert!(!h.contains("SYNTHETIC_PRIVATE"));
        a.local.native.uid = true;
        assert!(content("idcard", &a)
            .unwrap()
            .1
            .contains("SYNTHETIC_PRIVATE"));
        assert!(super::super::document_with_store_status(
            "idcard",
            Some(&a),
            cu_ui_model::StoreStatus::Locked
        )
        .is_none());
    }
}
