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
// These are presentation tokens for explicit saved statuses, never inferred
// from attendance totals or from a leave request in a different section.
fn local_attendance_tone(status: &str) -> &'static str {
    match status {
        "Present" => "present",
        "Absent" => "absent",
        "Leave" | "On leave" => "leave",
        "Cancelled" | "Canceled" => "cancelled",
        "Pending" => "pending",
        _ => "unknown",
    }
}

fn home_section_icon(out: &mut String, path: &str) {
    // Called only with static, original icon geometry. Markup, not an image asset.
    let _ = write!(
        out,
        r#"<svg aria-hidden="true" viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="{path}"/></svg>"#
    );
}

// A rounded arc for recorded attendance, with a separate target tick only when
// the real threshold is known. The percentage and exact counts remain text.
fn home_attendance_gauge(out: &mut String, attended: u32, total: u32, target: Option<u8>) {
    let observed = u64::from(attended) * 10000 / u64::from(total);
    let pct = observed / 100;
    let tone = match target {
        Some(n) if observed >= u64::from(n) * 100 => "on-track",
        Some(_) => "low",
        None => "unknown",
    };
    let target_label = target.map_or_else(String::new, |n| format!(", target {n}%"));
    let _ = write!(
        out,
        r#"<span class="ring {tone}" role="img" aria-label="{pct}% attendance{target_label}"><svg aria-hidden="true" viewBox="0 0 64 64" fill="none"><circle class="ring-track" cx="32" cy="32" r="27.5" stroke-width="5"/>"#
    );
    if observed != 0 {
        let _ = write!(
            out,
            r#"<circle class="ring-arc" cx="32" cy="32" r="27.5" pathLength="100" stroke-width="5" stroke-linecap="round" stroke-dasharray="{}.{:02} 100" transform="rotate(-90 32 32)"/>"#,
            pct,
            observed % 100
        );
    }
    if let Some(n) = target {
        let angle = f64::from(n) * 3.6;
        let _ = write!(
            out,
            r#"<line class="ring-target" x1="32" x2="32" y1="1.8" y2="10" stroke-width="1.5" stroke-linecap="round" transform="rotate({angle:.1} 32 32)"/>"#
        );
    }
    let _ = write!(out, "</svg><b>{pct}%</b></span>");
}

fn subjects_list(data: &AccountScreens) -> String {
    let Some(rows) = &data.subjects else {
        return format!(r#"<div class="home-empty">{}</div>"#, note("Subjects unavailable on this device."));
    };
    if rows.is_empty() {
        return format!(r#"<div class="home-empty">{}</div>"#, note("No saved subjects."));
    }
    let mut out = String::from(r#"<div class="subject-stack">"#);
    for row in cu_ui_model::sorted_subjects(rows, cu_ui_model::SubjectSort::Name) {
        let observed = row.attendance.filter(|(a, t)| a <= t && *t > 0);
        let target = crate::course_targets::target_for(
            &row.name,
            &row.code,
            data.local.target.unwrap_or(0),
            data.local.attendance_targets.get(&row.id).copied(),
        );
        let _ = write!(
            out,
            r#"<details class="subject-card"><summary><span class="subject-text"><strong>{}</strong>"#,
            esc(&row.name)
        );
        if !row.code.trim().is_empty() || row.credits.is_some() {
            out.push_str("<small>");
            out.push_str(&esc(&row.code));
            if let Some(credits) = row.credits {
                if !row.code.trim().is_empty() {
                    out.push_str(" · ");
                }
                let _ = write!(out, "{credits} credits");
            }
            out.push_str("</small>");
        }
        if let Some((a, t)) = observed {
            if let Some((target, f)) = target.and_then(|target| {
                crate::academics::Attendance::new(a, t)
                    .ok()?
                    .forecast(target)
                    .ok()
                    .map(|f| (target, f))
            }) {
                let (tone, phrase) = match f.must_attend {
                    crate::academics::Required::Classes(0) => {
                        let text = match f.can_miss {
                            0 => format!("No classes to spare at {target}%"),
                            1 => format!("Safe to miss 1 class at {target}%"),
                            n => format!("Safe to miss {n} classes at {target}%"),
                        };
                        ("on-track", text)
                    }
                    crate::academics::Required::Classes(n) => {
                        ("low", format!("Attend next {n} for {target}%"))
                    }
                    crate::academics::Required::Unreachable => {
                        ("low", format!("Target {target}% cannot be reached"))
                    }
                };
                let _ = write!(out, r#"<small class="forecast-badge {tone}">{phrase}</small>"#);
            }
        } else {
            out.push_str(r#"<small class="forecast-badge unknown">Attendance unavailable</small>"#);
        }
        out.push_str("</span>");
        let history = data.local.latest_local.get(&row.id).filter(|v| !v.is_empty());
        if observed.is_some() || history.is_some() {
            out.push_str(r#"<span class="subject-evidence">"#);
            if let Some((a, t)) = observed {
                out.push_str(r#"<span class="subject-counts">"#);
                home_attendance_gauge(&mut out, a, t, target);
                let _ = write!(out, r#"<small>{a}/{t}</small></span>"#);
            }
            out.push_str(r#"<span class="evidence-dots" aria-hidden="true">"#);
            let recorded = history.map_or(0, |rows| rows.len().min(5));
            for (_, status) in history.into_iter().flatten().take(5) {
                let _ = write!(out, r#"<i class="{}"></i>"#, local_attendance_tone(status));
            }
            for _ in recorded..5 {
                out.push_str(r#"<span class="unrecorded"></span>"#);
            }
            out.push_str("</span>");
            out.push_str("</span>");
        }
        out.push_str(r#"<span class="subject-disclosure" aria-hidden="true"></span></summary><div class="subject-card-details">"#);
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
        if let Some(dates) = history {
            out.push_str(r#"<p>Latest local attendance notes:</p><ul class="home-attendance-history">"#);
            for (date, status) in dates.iter().take(5) {
                let _ = write!(
                    out,
                    r#"<li class="{}">{}</li>"#,
                    local_attendance_tone(status),
                    esc(&format!("{date} · {status}"))
                );
            }
            out.push_str("</ul>");
        }
        if row.id > 0 {
            link(
                &mut out,
                &format!("subject-{}", row.id),
                "Open subject detail",
                false,
            );
        }
        out.push_str("</div></details>");
    }
    out.push_str("</div>");
    out
}

fn home(a: &AccountScreens) -> String {
    let greeting = match a.clock.and_then(|c| c.minute) {
        Some(0..=719) => "Good morning",
        Some(720..=1079) => "Good afternoon",
        Some(1080..=1439) => "Good evening",
        _ => "Welcome",
    };
    let mut s = String::from(r#"<div class="home-dashboard"><header class="identity-header">"#);
    if a.local.native.photo {
        let _ = write!(
            s,
            r#"<a class="home-photo-action" href="/screen/select-photo" aria-label="Choose profile photo">{}</a>"#,
            photo(a)
        );
    } else {
        let _ = write!(
            s,
            r#"<a class="home-photo-action" href="/screen/idcard" aria-label="Open profile and ID card">{}</a>"#,
            photo(a)
        );
    }
    let name = a.display_name.as_deref().filter(|n| !n.trim().is_empty());
    let _ = write!(
        s,
        r#"<div class="home-greeting"><p>{greeting}</p><h2>{}</h2>"#,
        esc(name.unwrap_or("Student"))
    );
    optional(&mut s, "Section", a.local.section.as_deref());
    s.push_str(r#"</div><nav aria-label="Home options">"#);
    for (route, label, icon) in [
        ("subjects", "All subjects", "M12 5v14M5 12h14"),
        ("settings", "Settings", "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 1 0 0-7zM9.8 3h4.4l.5 2.6 1.8 1.1 2.5-.8 2.2 3.8-1.9 1.8v2.1l1.9 1.8-2.2 3.8-2.5-.8-1.8 1.1-.5 2.6H9.8l-.5-2.6-1.8-1.1-2.5.8-2.2-3.8 1.9-1.8v-2.1L2.8 9.7 5 5.9l2.5.8 1.8-1.1z"),
        ("more", "More", "M4 7h16M4 12h16M4 17h16"),
    ] {
        let _ = write!(
            s,
            r#"<a href="/screen/{route}" aria-label="{label}" title="{label}">"#
        );
        home_section_icon(&mut s, icon);
        s.push_str("</a>");
    }
    s.push_str("</nav></header>");
    let cgpa = if a.cgpa_hidden {
        "Hidden".into()
    } else {
        a.cgpa
            .filter(|v| (0.0..=10.0).contains(v))
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "Unavailable".into())
    };
    s.push_str(r#"<div class="home-overview"><section class="identity-strip" aria-label="Academic profile"><div class="home-profile-context">"#);
    s.push_str(r#"<p class="home-profile-course">"#);
    home_section_icon(&mut s, "m2 9 10-5 10 5-10 5-10-5zm4 2v5c3 2.5 9 2.5 12 0v-5m3-1v6");
    if let Some(course) = a.course.as_deref().filter(|value| !value.trim().is_empty()) {
        let _ = write!(s, r#"<span><span class="home-sr">Course: </span>{}</span>"#, esc(course));
    } else {
        s.push_str("<span>Course not available</span>");
    }
    s.push_str("</p>");
    if let Some(mentor) = a.mentor.as_deref().filter(|value| !value.trim().is_empty()) {
        s.push_str(r#"<p class="home-profile-mentor">"#);
        home_section_icon(&mut s, "M12 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zm-7 8v-1a4 4 0 0 1 4-4h6a4 4 0 0 1 4 4v1H5z");
        let _ = write!(s, r#"<span><span class="home-sr">Mentor: </span>{}</span></p>"#, esc(mentor));
    }
    s.push_str("</div>");
    if a.cgpa_hidden {
        s.push_str(r#"<p class="home-gpa">CGPA: Hidden</p>"#);
    } else {
        let css = if a.cgpa.is_some_and(|v| (0.0..=10.0).contains(&v)) {
            " is-measured"
        } else {
            ""
        };
        let _ = write!(s, r#"<p class="home-gpa{css}">CGPA: <strong>{cgpa}</strong></p>"#);
    }
    s.push_str(r#"</section><h2 class="home-section-title">Quick access</h2><nav aria-label="Quick access">"#);
    for (route, label, icon) in [
        ("messages", "Messages", "M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zm-1 2 9 6 9-6"),
        ("prediction", "Prediction", "M4 18v-4m5 4v-6m5 6V9m5 9V6M4 9l5-3 4 1 5-4m-3 0h3v3"),
        ("datesheet", "Date Sheet", "M5 5h14a1 1 0 0 1 1 1v13H4V6a1 1 0 0 1 1-1zm3-2v4m8-4v4M4 9h16m-12 4h3m-3 3h7"),
        ("leaves", "Leaves", "M9 13a3.5 3.5 0 1 0 0-7 3.5 3.5 0 1 0 0 7zM3 20v-1a4 4 0 0 1 4-4h4m3 3h7m-2-2 2 2-2 2"),
        ("notices", "Notices", "M9 9H4v6h5l8 4V5L9 9zm0 6 2 5h3m6-10 2-1m-2 4h2m-2 3 2 1"),
        ("fees", "Fees", "M4 5h16v14H4zM4 9h16m-13 6h4m3 0h3"),
        ("hostel", "Hostel & Mess", "M4 20h16M6 20V5h8v15m0-11h4v11M9 8h2m-2 4h2m-2 4h2"),
        ("idcard", "ID Card", "M3 6h18v13H3zm4 4a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0zm-1 6a2.5 2.5 0 0 1 5 0m3-5h4m-4 4h4"),
    ] {
        let _ = write!(s, r#"<a href="/screen/{route}" class="home-module home-module-{route}">"#);
        s.push_str(r#"<span class="home-module-icon" aria-hidden="true">"#);
        home_section_icon(&mut s, icon);
        let _ = write!(s, r#"</span><span class="home-module-label">{}</span></a>"#, esc(label));
    }
    s.push_str(r#"</nav></div><div class="home-subject-heading"><div><h2>Your subjects</h2>"#);
    if let Some(rows) = &a.subjects {
        let count = rows.len();
        let label = if count == 1 { "subject" } else { "subjects" };
        let _ = write!(s, r#"<p>{count} saved {label}</p>"#);
    }
    s.push_str(r#"</div><a class="home-sync" href="/screen/autosync">"#);
    home_section_icon(&mut s, "M20 11a8 8 0 0 0-13.5-5.5L4 8m0-4v4h4m-4 5a8 8 0 0 0 13.5 5.5L20 16m0 4v-4h-4");
    s.push_str(r#"<span>Auto Sync</span></a></div>"#);
    if let Some(rows) = a.subjects.as_ref().filter(|rows| rows.len() > 1) {
        s.push_str(r#"<details class="home-sort"><summary>"#);
        home_section_icon(&mut s, "M3 7h10m4 0h4M3 12h4m4 0h10M3 17h10m4 0h4M13 5v4m-6 1v4m6 1v4");
        s.push_str(r#"<span>Browse by attendance or credits</span></summary><div class="home-sort-body"><p>Jump to a subject in one of these lists.</p>"#);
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
        s.push_str("</div></details>");
    }
    s.push_str(&subjects_list(a));
    if a.subjects.as_ref().is_none_or(Vec::is_empty) {
        s.push_str(r#"<p class="home-empty-hint">Use Auto Sync to check CUIMS, or open All subjects to review your saved workspace.</p>"#);
    }
    s.push_str("</div>");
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
    let today = a.clock.map(|c| c.day);
    let day = selected.or(today);
    let entries = a.timetable.as_deref();
    let mut counts = [0usize; 7];
    if let Some(entries) = entries {
        for row in entries {
            counts[usize::from(row.day.iso()) - 1] += 1;
        }
    }

    let mut s = String::from(r#"<section class="timetable-panel" aria-label="Weekly schedule"><div class="timetable-toolbar">"#);
    if let Some(d) = day {
        let label = d.label();
        let full_label = [
            "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday",
        ][usize::from(d.iso()) - 1];
        let today_tag = if today == day { " · Today" } else { "" };
        let _ = write!(
            s,
            r#"<div class="timetable-day-head"><span class="timetable-eyebrow">Weekly schedule</span><h2 aria-label="{label}{today_tag}"><svg aria-hidden="true" viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="5.5" width="17" height="15" rx="2.5"/><path d="M8 3.5v4M16 3.5v4M3.5 10h17M8 14h2m4 0h2m-8 3h2"/></svg><span>{full_label}</span>"#
        );
        if today == day {
            s.push_str(r#"<span class="timetable-today"><span class="timetable-sr"> · </span>Today</span>"#);
        }
        s.push_str("</h2>");
        if entries.is_some() {
            let n = counts[usize::from(d.iso()) - 1];
            let classes = if n == 1 { "class" } else { "classes" };
            let _ = write!(s, r#"<p class="timetable-count">{n} saved {classes}</p>"#);
        } else {
            s.push_str(r#"<p class="timetable-count">Saved timetable unavailable</p>"#);
        }
        s.push_str("</div>");
    } else {
        s.push_str("<div class=\"timetable-day-head\"><h2>Choose a weekday</h2><p class=\"timetable-count\">Current local day unavailable.</p></div>");
    }
    if a.local.native.editors {
        s.push_str(r#"<a class="timetable-add" href="/screen/new-slot"><span aria-hidden="true">+</span> Add local class</a>"#);
    }
    s.push_str(r#"</div><nav aria-label="Choose weekday" class="days timetable-days">"#);
    for d in Weekday::DAYS {
        let title = d.label();
        let current = if day == Some(d) {
            r#" aria-current="page""#
        } else {
            ""
        };
        let _ = write!(s, r#"<a href="/screen/timetable-{}"{current}"#, d.iso());
        if entries.is_some() {
            let n = counts[usize::from(d.iso()) - 1];
            let _ = write!(
                s,
                r#" aria-label="{title} ({n})"><span>{title}</span><span class="timetable-day-count" aria-hidden="true">{n}</span>"#
            );
        } else {
            let _ = write!(s, ">{title}");
        }
        s.push_str("</a>");
    }
    s.push_str("</nav>");
    if day.is_some() && today.is_some() && today != day {
        s.push_str(r#"<a class="timetable-current" href="/screen/timetable">Back to current day</a>"#);
    }
    let empty = match (day, entries) {
        (None, _) => Some((
            "Choose a weekday.",
            "Select a day above to see its saved classes.",
            false,
        )),
        (Some(_), None) => Some((
            "Timetable unavailable on this device.",
            "Open CUIMS to review and import your timetable.",
            true,
        )),
        _ => None,
    };
    if let Some((title, body, sync)) = empty {
        timetable_empty(&mut s, title, body, sync);
    } else if let (Some(d), Some(entries)) = (day, entries) {
        let mut rows: Vec<_> = entries.iter().filter(|r| r.day == d).collect();
        rows.sort_by_key(|r| r.start);
        if rows.is_empty() {
            timetable_empty(
                &mut s,
                "No classes scheduled for this day.",
                "Check another weekday or refresh your timetable from CUIMS.",
                true,
            );
        } else {
            let minute = a
                .clock
                .filter(|_| today == day)
                .and_then(|c| c.minute)
                .filter(|m| *m < 1440);
            let next = minute.and_then(|m| {
                rows.iter()
                    .position(|r| r.start > m && r.start < r.end && r.end <= 1440)
            });
            s.push_str(r#"<div class="timetable-plan"><h3>Class timeline</h3></div><ol class="timetable-cards" role="list" aria-label="Classes in start-time order">"#);
            for (i, r) in rows.into_iter().enumerate() {
                let valid = r.start < r.end && r.end <= 1440;
                let (marker, state) =
                    if valid && minute.is_some_and(|m| (r.start..r.end).contains(&m)) {
                        ("Now · ", "is-now")
                    } else if valid && next == Some(i) {
                        ("Up next · ", "is-next")
                    } else {
                        ("", "")
                    };
                let _ = write!(
                    s,
                    r#"<li class="timetable-slot {state}"><article class="schedule-card {state}"><h3>{}</h3>"#,
                    if r.subject.trim().is_empty() {
                        "Subject unavailable".into()
                    } else {
                        esc(&r.subject)
                    }
                );
                if valid {
                    let _ = write!(s, "<p>{marker}{} – {}</p>", time(r.start), time(r.end));
                } else {
                    s.push_str("<p>Time unavailable.</p>");
                }
                if let Some(in_minutes) = minute.and_then(|m| {
                    if state == "is-now" {
                        r.end.checked_sub(m).map(|left| (left, "left"))
                    } else if state == "is-next" {
                        r.start.checked_sub(m).map(|until| (until, "until class"))
                    } else {
                        None
                    }
                }) {
                    let (count, timing) = in_minutes;
                    let _ = write!(
                        s,
                        r#"<span class="timetable-countdown">{count} min {timing}</span>"#
                    );
                }
                if !r.kind.trim().is_empty() {
                    let kind = match r.kind.trim().to_ascii_lowercase().as_str() {
                        "practical" | "lab" => "practical",
                        "tutorial" => "tutorial",
                        "lecture" => "lecture",
                        _ => "other",
                    };
                    let _ = write!(
                        s,
                        r#"<span class="timetable-kind {kind}"><span class="timetable-sr">Class type: </span>{}</span>"#,
                        esc(r.kind.trim())
                    );
                }
                if [&r.room, &r.teacher, &r.teacher_code, &r.group, &r.code]
                    .into_iter()
                    .any(|v| !v.trim().is_empty())
                {
                    s.push_str(r#"<dl class="timetable-details">"#);
                    for (label, raw) in [("Room", &r.room), ("Group", &r.group)] {
                        timetable_detail(&mut s, label, raw);
                    }
                    let teacher = r.teacher.trim();
                    let code = r.teacher_code.trim();
                    match (teacher.is_empty(), code.is_empty()) {
                        (false, false) => {
                            let _ = write!(
                                s,
                                r#"<div><dt>Teacher</dt><dd>{} <span class="timetable-teacher-code">({})</span></dd></div>"#,
                                esc(teacher),
                                esc(code)
                            );
                        }
                        (false, true) => timetable_detail(&mut s, "Teacher", teacher),
                        (true, false) => timetable_detail(&mut s, "Teacher code", code),
                        _ => {}
                    }
                    timetable_detail(&mut s, "Course code", &r.code);
                    s.push_str("</dl>");
                }
                s.push_str("</article></li>");
            }
            s.push_str("</ol>");
        }
    }
    if a.local.native.editors {
        let local = a
            .local
            .manual_ids
            .iter()
            .filter(|(kind, id, _)| kind == "slot" && *id > 0)
            .collect::<Vec<_>>();
        if !local.is_empty() {
            s.push_str(r#"<details class="timetable-edit"><summary>Edit local classes</summary><p>Only classes added on this device can be edited here.</p>"#);
            for (_, id, title) in local {
                link(
                    &mut s,
                    &format!("edit-slot-{id}"),
                    &format!("Edit {title}"),
                    false,
                );
            }
            s.push_str("</details>");
        }
    }
    s.push_str("</section>");
    s
}
fn timetable_detail(out: &mut String, label: &str, value: &str) {
    if !value.trim().is_empty() {
        let _ = write!(
            out,
            "<div><dt>{}</dt><dd>{}</dd></div>",
            esc(label),
            esc(value.trim())
        );
    }
}
fn timetable_empty(out: &mut String, title: &str, body: &str, sync: bool) {
    let _ = write!(
        out,
        r#"<section class="timetable-empty"><h3>{}</h3><p>{}</p>"#,
        esc(title),
        esc(body)
    );
    if sync {
        out.push_str(r#"<a href="/screen/sync">CUIMS Sync</a>"#);
    }
    out.push_str("</section>");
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
    let mut s = String::from(
        r#"<section class="performance-sheet" aria-labelledby="performance-radar"><div class="performance-heading"><div><p class="analytics-eyebrow">ASSESSMENT OVERVIEW</p><h2 id="performance-radar">Performance radar</h2></div>"#,
    );
    if valid.len() < 3 {
        s.push_str("</div>");
        s.push_str(&note(
            "At least three subjects with complete scores are needed for the chart.",
        ));
        s.push_str("</section>");
        return s;
    }
    const RADIUS: f64 = 68.0;
    let mut polygon = String::new();
    let mut axes = String::new();
    let mut table = String::new();
    let mut legend = String::new();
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
                100. + RADIUS * level * theta.cos(),
                100. + RADIUS * level * theta.sin()
            );
        }
        let _ = write!(
            rings,
            r#"<polygon points="{frame}" class="radar-grid" fill="none"/>"#
        );
    }
    for (i, (name, id, f, exams)) in valid.iter().enumerate() {
        let ordinal = i + 1;
        let angle =
            std::f64::consts::TAU * i as f64 / valid.len() as f64 - std::f64::consts::FRAC_PI_2;
        let (x, y) = (angle.cos(), angle.sin());
        let _ = write!(
            axes,
            r#"<line x1="100" y1="100" x2="{:.2}" y2="{:.2}" class="radar-grid"/>"#,
            100. + x * RADIUS,
            100. + y * RADIUS
        );
        let (cx, cy) = (100. + RADIUS * x * f, 100. + RADIUS * y * f);
        let _ = write!(polygon, "{cx:.2},{cy:.2} ");
        // Full course names always stay in the visible key, never clipped into SVG labels.
        // Dense charts still show all points; the full key remains usable without the plot.
        if valid.len() <= 12 {
            let lx = 100. + 84. * x;
            let ly = 100. + 84. * y;
            let _ = write!(
                chart_labels,
                r#"<g class="radar-axis-index" aria-hidden="true"><rect x="{:.1}" y="{:.1}" width="18" height="14" rx="5"/><text x="{lx:.1}" y="{:.1}" text-anchor="middle">{ordinal:02}</text></g>"#,
                lx - 9.,
                ly - 7.,
                ly + 2.7
            );
        }
        let percent = 100. * f;
        let name_text = esc(name);
        let key = format!(
            r#"<span class="radar-key-number" aria-hidden="true">{ordinal:02}</span><span class="radar-key-name">{name_text}</span><strong class="radar-key-score">{percent:.1}%</strong>"#
        );
        if *id > 0 {
            let unit = if *exams == 1 { "exam" } else { "exams" };
            let label = esc(&format!("{name}: {percent:.1}% ({exams} {unit})"));
            let _ = write!(
                points,
                r#"<circle cx="{cx:.2}" cy="{cy:.2}" r="3.2" class="radar-dot"/>"#
            );
            let _ = write!(
                choices,
                r#"<input type="radio" id="radar-point-{ordinal}" class="radar-pick" name="radar-subject" aria-label="{label}" aria-controls="picked-{ordinal}" style="--x:{:.2}%;--y:{:.2}%"><output id="picked-{ordinal}" class="radar-selection" aria-live="polite">{label}</output>"#,
                cx / 2.,
                cy / 2.
            );
            let _ = write!(
                legend,
                r#"<li><label class="radar-key-row" for="radar-point-{ordinal}">{key}</label></li>"#
            );
            let _ = write!(
                table,
                r#"<li><label for="radar-point-{ordinal}">{label}</label>"#
            );
            link(
                &mut table,
                &format!("subject-{id}"),
                &format!("Open {name} subject details"),
                false,
            );
            table.push_str("</li>");
        } else {
            let _ = write!(legend, r#"<li><div class="radar-key-row">{key}</div></li>"#);
        }
    }
    let avg = valid.iter().map(|r| r.2).sum::<f64>() * 100. / valid.len() as f64;
    let _ = write!(
        s,
        r#"<p class="radar-average">{avg:.1}% average</p></div><p class="radar-coverage analytics-hint">Across {} subjects with complete assessments.</p>
        <div class="radar-control" role="radiogroup" aria-label="Select a subject on the marks radar"><svg role="img" aria-label="Subject marks radar" class="radar" viewBox="0 0 200 200" width="200" height="200">{rings}{axes}<polygon points="{polygon}" class="radar-fill" stroke-width="1.8"/>{chart_labels}{points}</svg>{choices}</div>
        <div class="radar-key-heading"><strong>Course key</strong><span>Tap a course to select it</span></div>
        <ol class="radar-key" aria-label="Full course names and percentages">{legend}</ol>"#,
        valid.len()
    );
    if !table.is_empty() {
        let _ = write!(
            s,
            r#"<details class="radar-index"><summary>Exam counts &amp; course links</summary><ul>{table}</ul></details>"#
        );
    }
    s.push_str("</section>");
    s
}

fn marks(a: &AccountScreens) -> String {
    let rows = a.marks.as_deref().unwrap_or_default();
    let mut s = String::from(
        r#"<div class="marks-screen analytics-screen"><div class="analytics-toolbar">"#,
    );
    if let (Some(roster), Some(exams)) = (&a.local.marks_roster, a.local.saved_assessments) {
        let _ = write!(
            s,
            r#"<p class="analytics-count">{} saved subjects · {exams} saved exams</p>"#,
            roster.len()
        );
    }
    link(&mut s, "autosync", "Refresh marks from CUIMS", false);
    s.push_str("</div>");
    let mut grouped = BTreeMap::new();
    for r in rows {
        grouped
            .entry((r.subject.to_lowercase(), r.subject_id))
            .or_insert_with(Vec::new)
            .push(r);
    }
    if !rows.is_empty() {
        s.push_str(&radar(&grouped));
    } else {
        s.push_str(r#"<section class="analytics-empty" aria-labelledby="marks-empty"><h2 id="marks-empty">No marks to display</h2>"#);
        if a.marks.is_some() {
            s.push_str(&note("No saved assessments."));
            s.push_str("<p>Refresh from CUIMS to review assessments when they’re available.</p>");
        } else {
            s.push_str(&note("Marks unavailable on this device."));
            s.push_str("<p>Subject information may still be available below.</p>");
        }
        s.push_str("</section>");
    }
    if let Some(cards) = a.local.marks_syllabus.as_ref().filter(|v| !v.is_empty()) {
        s.push_str(r#"<section class="marks-syllabus"><h2>Syllabus</h2><p class="analytics-hint">Saved syllabus entries on this device.</p>"#);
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
        s.push_str(r#"<section class="assessment-list" aria-labelledby="assessment-details"><h2 id="assessment-details">Assessment details</h2>"#);
        for (key, (name, code)) in &roster {
            let group = grouped.get(key).map(Vec::as_slice).unwrap_or_default();
            if group.is_empty() {
                let _ = write!(s, r#"<details class="assessment-entry assessment-empty" name="selected-mark"><summary>{} · 0 saved exams</summary><p>Marks unavailable.</p>"#, esc(name));
                optional(&mut s, "Course code", Some(code));
                s.push_str("</details>");
                continue;
            }
            let headline = if group.len() == 1 {
                "1 assessment".into()
            } else {
                format!("{} assessments", group.len())
            };
            let _ = write!(
                s,
                r#"<details class="assessment-entry" name="selected-mark"><summary><span class="assessment-label"><span>{} · {headline}</span>"#,
                esc(name)
            );
            if !code.trim().is_empty() {
                let _ = write!(s, "<small>{}</small>", esc(code));
            }
            s.push_str("</span>");
            let valid_total = group
                .iter()
                .try_fold((0.0, 0.0), |(e, m), r| {
                    score(r).map(|(v, max)| (e + v, m + max))
                })
                .filter(|(e, m)| e.is_finite() && m.is_finite() && *m > 0.0);
            if let Some((e, m)) = valid_total {
                let _ = write!(s, r#"<strong class="assessment-percent">{:.1}%</strong>"#, (e / m) * 100.0);
            }
            s.push_str(r#"</summary><div class="assessment-breakdown">"#);
            {
                optional(&mut s, "Course code", Some(&group[0].code));
                if let Some((e, m)) = valid_total {
                    let _ = write!(s, "<p>{:.1}% overall</p>", (e / m) * 100.0);
                }
                for r in group {
                    let _ = write!(s, r#"<div class="assessment-record"><div><h3>{}</h3>"#, esc(&r.exam));
                    optional(&mut s, "Date", Some(&r.date));
                    s.push_str("</div>");
                    if let Some((v, m)) = score(r) {
                        let _ = write!(s, r#"<p class="assessment-score">{v} / {m}</p>"#);
                    } else {
                        s.push_str(&note("Score unavailable."));
                    }
                    s.push_str("</div>");
                }
            }
            s.push_str("</div></details>");
        }
        s.push_str("</section>");
    }
    s.push_str("</div>");
    s
}

fn results(a: &AccountScreens) -> String {
    let mut s = String::from(
        r#"<div class="results-screen analytics-screen"><div class="analytics-toolbar">"#,
    );
    link(&mut s, "sync", "Refresh results from CUIMS", false);
    s.push_str("</div>");
    let Some(rows) = &a.results else {
        s.push_str(r#"<section class="analytics-empty"><h2>Results unavailable</h2><p>Results unavailable on this device.</p></section></div>"#);
        return s;
    };
    if rows.is_empty() {
        s.push_str(r#"<section class="analytics-empty"><h2>No semester results yet</h2><p>No saved result rows.</p><p>Results appear here after CUIMS publishes them and you review the import.</p></section></div>"#);
        return s;
    }
    let known_score = if a.cgpa_hidden {
        None
    } else {
        a.cgpa.filter(|v| v.is_finite() && (0.0..=10.0).contains(v))
    };
    let (cgpa, state, is_missing) = if a.cgpa_hidden {
        (
            "Hidden".into(),
            "Hidden by your privacy settings.",
            " result-overview-muted",
        )
    } else if let Some(v) = known_score {
        (
            format!("{v:.2}"),
            "University-reported value from saved records.",
            "",
        )
    } else {
        (
            "Unavailable".into(),
            "No cumulative GPA was reported in the saved records.",
            " result-overview-muted",
        )
    };
    let _ = write!(
        s,
        r#"<section class="result-overview{is_missing}" aria-label="Cumulative result"><p class="analytics-eyebrow">ACADEMIC RECORD</p><p class="cumulative">Reported CGPA: <strong>{cgpa}</strong></p>"#
    );
    if let Some(value) = known_score {
        let _ = write!(
            s,
            r#"<div class="result-scale"><meter min="0" max="10" value="{value}" aria-label="Reported CGPA on a ten-point scale"></meter><span aria-hidden="true">/ 10</span></div>"#
        );
    }
    let _ = write!(s, r#"<p class="analytics-hint">{state}</p></section>"#);
    let mut semesters = BTreeMap::new();
    for r in rows {
        semesters
            .entry(r.semester.filter(|n| (1..=20).contains(n)))
            .or_insert_with(Vec::new)
            .push(r);
    }
    let mut progress = String::new();
    if !a.cgpa_hidden && semesters.keys().filter(|n| n.is_some()).count() > 1 {
        progress.push_str(r#"<details class="result-progress"><summary>Progress across saved semesters</summary><p>Credit-weighted cumulative trend from saved grades, not the university’s reported CGPA.</p><ul>"#);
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
            let _ = write!(progress, "<li><p>Through semester {sem}: <strong>{n}</strong></p>");
            if let Some(value) = weighted {
                let _ = write!(progress, r#"<meter min="0" max="10" value="{value}" aria-label="Weighted grades through semester {sem}"></meter>"#);
            }
            progress.push_str("</li>");
        }
        progress.push_str("</ul></details>");
    }
    s.push_str(r#"<section class="semester-list" aria-labelledby="saved-semesters"><h2 id="saved-semesters">Semester results</h2><fieldset class="semester-picker"><legend>Choose a semester</legend>"#);
    let mut panels = String::new();
    let mut selectors = String::new();
    for (idx, (term, mut rows)) in semesters.into_iter().rev().enumerate() {
        rows.sort_by_cached_key(|r| (r.subject.to_lowercase(), r.code.to_lowercase()));
        let (key, heading) = term.map_or_else(
            || ("unreported".into(), "Semester not reported".into()),
            |n| (n.to_string(), format!("Semester {n}")),
        );
        let checked = if idx == 0 { " checked" } else { "" };
        let count = rows.len();
        let unit = if count == 1 { "course" } else { "courses" };
        let _ = write!(
            s,
            r#"<input type="radio" class="semester-radio" name="semester-selector" id="semester-choice-{key}" aria-controls="semester-result-{key}" aria-label="{heading}"{checked}><label class="semester-tab" for="semester-choice-{key}"><span role="heading" aria-level="3" id="semester-label-{key}">{heading}</span><small>{count} {unit}</small></label>"#
        );
        // Only validated semester numbers or the closed "unreported" key reach this selector.
        // Native radios retain keyboard/assistive semantics; this does not navigate the WebView.
        let _ = write!(
            selectors,
            "#semester-choice-{key}:checked ~ .semester-panels > #semester-result-{key} {{ display: block; }}"
        );
        let _ = write!(
            panels,
            r#"<section id="semester-result-{key}" class="semester-panel" aria-labelledby="semester-label-{key}">"#
        );
        if term.is_some() {
            let weighted = crate::academics::weighted_grade(
                rows.iter().map(|r| (r.points, r.credits.map(u32::from))),
            );
            let n = weighted.map_or_else(|| "Unavailable".into(), |v| format!("{v:.2}"));
            let _ = write!(panels, r#"<p class="semester-gpa">SGPA from saved grade points and credits: <strong>{n}</strong></p>"#);
        }
        panels.push_str(r#"<div class="grade-ledger-heading" aria-hidden="true"><span>COURSE</span><span>GRADE</span></div>"#);
        for r in rows {
            let badge = if r.grade.trim().is_empty() {
                "Unavailable"
            } else {
                r.grade.trim()
            };
            let grade_style = if r.grade.trim().is_empty() {
                " grade-unknown"
            } else {
                ""
            };
            let _ = write!(
                panels,
                r#"<article class="grade-card"><div><h4>{}</h4><div class="grade-meta">"#,
                esc(&r.subject)
            );
            optional(&mut panels, "Course code", Some(&r.code));
            let _ = write!(
                panels,
                r#"<p>Credits: {}</p></div></div><div class="grade-value"><span class="grade-pill{grade_style}" aria-label="Grade: {}">{}</span>"#,
                r.credits
                    .map_or_else(|| "Unavailable".into(), |n| n.to_string()),
                esc(badge),
                esc(badge)
            );
            let text = r
                .points
                .filter(|v| (0.0..=10.0).contains(v))
                .map(|v| v.to_string())
                .unwrap_or_else(|| "Unavailable".into());
            let _ = write!(panels, "<p>Grade points: {text}</p></div></article>");
        }
        panels.push_str("</section>");
    }
    let _ = write!(
        s,
        r#"<div class="semester-panels">{panels}</div></fieldset></section><style>{selectors}</style>{progress}</div>"#
    );
    s
}
fn money(paise: u64) -> String {
    format!("₹{}.{:02}", paise / 100, paise % 100)
}

fn money_display(paise: u64) -> String {
    let digits = (paise / 100).to_string();
    let mut out = String::from("₹");
    for (n, digit) in digits.bytes().enumerate() {
        let remaining = digits.len() - n;
        if n > 0 && remaining >= 3 && (remaining - 3) % 2 == 0 {
            out.push(',');
        }
        out.push(char::from(digit));
    }
    let _ = write!(out, ".{:02}", paise % 100);
    out
}

// Locally drawn, monochrome line icons. Only closed route keys reach this helper.
fn tool_icon(id: &str) -> &'static str {
    match id {
        "sync" => r#"<path d="M19 8a8 8 0 0 0-13-2L3 9m0 0V4m0 5h5m-3 7a8 8 0 0 0 13 2l3-3m0 0v5m0-5h-5"/>"#,
        "prediction" => r#"<path d="m3 17 6-6 4 4 7-8m-5 0h5v5"/>"#,
        "subjects" => r#"<path d="M4 5h6l2 2 2-2h6v13h-6l-2 2-2-2H4zm8 2v13"/>"#,
        "messages" => r#"<rect x="3" y="5" width="18" height="14" rx="3"/><path d="m4 7 8 6 8-6"/>"#,
        "datesheet" => r#"<rect x="4" y="5" width="16" height="15" rx="3"/><path d="M8 3v4m8-4v4M4 10h16m-12 4h2m4 0h2m-8 3h2"/>"#,
        "leaves" => r#"<path d="M20 4C10 4 5 8 5 14a5 5 0 0 0 5 5c6 0 10-5 10-15Zm-16 16 9-9"/>"#,
        "notices" => r#"<path d="M4 10v5h5l9 4V6l-9 4Zm5 5 2 5m9-9 2-1m-2 4 2 1"/>"#,
        "fees" => r#"<rect x="3" y="5" width="18" height="14" rx="3"/><path d="M3 10h18m-14 5h5"/>"#,
        "hostel" => r#"<path d="M4 20V8l8-5 8 5v12zm5 0v-5h6v5M8 10h1m6 0h1"/>"#,
        "idcard" => r#"<rect x="3" y="5" width="18" height="14" rx="3"/><circle cx="8.5" cy="10" r="1.5"/><path d="M6 16c0-3 5-3 5 0m3-6h4m-4 4h4"/>"#,
        _ => r#"<path d="M4 7h16M4 12h16M4 17h16M9 5v4m6 1v4m-7 1v4"/>"#,
    }
}
fn tool_mark(id: &str) -> String {
    format!(
        r#"<span class="cu-tool-mark" data-tool="{id}" aria-hidden="true"><svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" focusable="false">{}</svg></span>"#,
        tool_icon(id)
    )
}

fn module_intro(m: Module) -> (&'static str, &'static str, &'static str, &'static str) {
    match m {
        Module::Messages => (
            "Inbox",
            "Read the university messages saved here.",
            "Saved messages",
            "No saved messages",
        ),
        Module::DateSheet => (
            "Exams",
            "Saved exam dates, rooms, and seats.",
            "Exam schedule",
            "No saved exams",
        ),
        Module::Leaves => (
            "Applications",
            "Review recorded leave decisions and requests.",
            "Saved applications",
            "No saved leave applications",
        ),
        Module::Notices => (
            "Bulletin",
            "Keep saved announcements close at hand.",
            "Notice board",
            "No saved notices",
        ),
        Module::Fees => (
            "Finances",
            "Review your saved balances and receipts.",
            "Fee entries",
            "No saved fee entries",
        ),
        Module::Hostel => (
            "Campus life",
            "Saved residence, mess, and request details.",
            "Campus records",
            "No saved hostel or mess entries",
        ),
    }
}

fn module_back(out: &mut String) {
    out.push_str(r#"<a class="cu-tool-back" href="/screen/more"><span aria-hidden="true">‹</span> All tools</a>"#);
}

fn module_status(out: &mut String, m: Module, value: &str) {
    let tone = match (m, value.trim()) {
        (Module::Leaves, "Approved") | (Module::Fees, "Paid" | "Paid receipt") => "positive",
        (Module::Leaves, "Rejected") | (Module::Fees, "Due") => "attention",
        (Module::Leaves, "Pending") | (Module::Fees, "Partial") => "pending",
        _ => "neutral",
    };
    let _ = write!(
        out,
        r#"<p class="cu-tool-chip cu-tool-status cu-tool-{tone}">Status: {}</p>"#,
        esc(value)
    );
}

fn module_date(out: &mut String, r: &ModuleEntry) {
    if r.date.trim().is_empty() {
        return;
    }
    let date = esc(&r.date);
    if crate::civil_day::epoch_day(&r.date).is_some() {
        let _ = write!(
            out,
            r#"<p class="cu-tool-chip cu-tool-date">Date: <time datetime="{date}">{date}</time></p>"#
        );
    } else {
        let _ = write!(out, r#"<p class="cu-tool-chip cu-tool-date">Date: {date}</p>"#);
    }
}

// A calendar tile is decoration; the exact saved date remains readable beside it.
// Invalid/missing dates never acquire a day, month or countdown.
fn exam_calendar(out: &mut String, date: &str) {
    if crate::civil_day::epoch_day(date).is_none() {
        return;
    }
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let Some(month) = date.get(5..7).and_then(|n| n.parse::<usize>().ok()) else { return };
    let Some(month) = month.checked_sub(1).and_then(|n| months.get(n)) else { return };
    let Some(day) = date.get(8..10) else { return };
    let _ = write!(
        out,
        r#"<div class="cu-exam-date" aria-hidden="true"><span>{month}</span><b>{day}</b></div>"#
    );
}

fn module_record(out: &mut String, a: &AccountScreens, m: Module, r: &ModuleEntry) {
    out.push_str(r#"<article class="cu-tool-entry">"#);
    if m == Module::DateSheet {
        exam_calendar(out, &r.date);
    }
    out.push_str(r#"<div class="cu-tool-entry-core">"#);
    let title = if r.title.trim().is_empty() {
        "Title unavailable".to_owned()
    } else {
        esc(&r.title)
    };
    let _ = write!(out, "<h3>{title}</h3>");
    let countdown = (m == Module::DateSheet)
        .then(|| a.local.today_epoch_day.and_then(|today| crate::civil_day::countdown(today, &r.date)))
        .flatten();
    if !r.date.trim().is_empty() || !r.status.trim().is_empty() || countdown.is_some() {
        out.push_str(r#"<div class="cu-tool-meta">"#);
        if m == Module::Leaves && !r.status.trim().is_empty() {
            module_status(out, m, &r.status);
        }
        module_date(out, r);
        if let Some(label) = countdown {
            let _ = write!(
                out,
                r#"<p class="cu-tool-chip cu-tool-countdown"><strong>{}</strong></p>"#,
                esc(&label)
            );
        }
        if m != Module::Leaves && !r.status.trim().is_empty() {
            module_status(out, m, &r.status);
        }
        out.push_str("</div>");
    }
    if !r.body.trim().is_empty() {
        let _ = write!(out, r#"<p class="cu-tool-copy">{}</p>"#, esc(&r.body));
    }
    if m == Module::Fees {
        out.push_str(r#"<div class="cu-fee-record">"#);
        if let Some(v) = r.recorded_due_paise {
            let _ = write!(out, "<p>Recorded balance due: {}</p>", money(v));
        }
        if let Some(v) = r.amount_paise {
            let _ = write!(out, "<p>Recorded amount: {}</p>", money(v));
        }
        if let Some(v) = r.paid_paise {
            let _ = write!(out, "<p>Paid: {}</p>", money(v));
        }
        out.push_str("</div>");
    }
    out.push_str("</div></article>");
}

fn fee_summary(s: &mut String, rows: &[&ModuleEntry]) {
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
        let (total, paid, due) = (money(a), money(p), money(a - p));
        let _ = write!(
            s,
            r#"<section class="cu-fee-totals"><h2>Saved fee snapshot</h2><div class="cu-fee-grid" role="img" aria-label="Total: {total} · Paid: {paid} · Due: {due}"><div class="cu-fee-balance {}"><span>Balance due</span><strong>{}</strong></div><div class="cu-fee-split"><span>Total<strong>{}</strong></span><span class="cu-fee-paid">Paid<strong>{}</strong></span></div></div><p>Listed items from one saved fee snapshot.</p></section>"#,
            if a == p { "cu-fee-paid" } else { "cu-fee-due" },
            money_display(a - p),
            money_display(a),
            money_display(p)
        );
    } else {
        s.push_str(r#"<section class="cu-tool-caution"><h2>Individual entries only</h2><p>Full fee totals unavailable. Individual entries follow.</p></section>"#);
    }
}

fn module_page(a: &AccountScreens, m: Module) -> String {
    let id = m.id();
    let (eyebrow, description, list_title, empty) = module_intro(m);
    let mut s = String::new();
    module_back(&mut s);
    let _ = write!(
        s,
        r#"<div class="cu-tool-page" data-tool="{id}"><header class="cu-tool-intro">{}<div class="cu-tool-intro-copy"><span class="cu-tool-eyebrow">{eyebrow}</span><p>{description}</p></div>"#,
        tool_mark(id)
    );
    if a.local.native.editors {
        let _ = write!(
            s,
            r#"<a class="cu-tool-add" href="/screen/new-module-{id}"><span aria-hidden="true">+</span> Add local entry</a>"#
        );
    }
    s.push_str("</header>");
    let rows: Vec<&ModuleEntry> = a
        .modules
        .iter()
        .flatten()
        .filter(|r| r.module == m)
        .collect();
    if a.modules.is_none() {
        s.push_str(r#"<section class="cu-tool-empty"><div class="cu-tool-empty-line" aria-hidden="true"></div><h2>Section unavailable</h2><p>This section is unavailable on this device.</p></section>"#);
    } else if rows.is_empty() {
        let _ = write!(
            s,
            r#"<section class="cu-tool-empty"><div class="cu-tool-empty-line" aria-hidden="true"></div><h2>{empty}</h2><p>No saved entries in this section.</p></section>"#
        );
    }
    if m == Module::Fees && !rows.is_empty() {
        fee_summary(&mut s, &rows);
    }
    if !rows.is_empty() {
        let count = rows.len();
        let noun = if count == 1 { "entry" } else { "entries" };
        let _ = write!(
            s,
            r#"<section class="cu-tool-entries" aria-labelledby="saved-entry-list"><header class="cu-tool-list-header"><h2 id="saved-entry-list">{list_title}</h2><span>{count} {noun}</span></header><div class="cu-tool-entry-list">"#
        );
        for r in rows {
            module_record(&mut s, a, m, r);
        }
        s.push_str("</div></section>");
    }
    if a.local.native.editors {
        let mut actions = String::new();
        for (kind, n, title) in &a.local.manual_ids {
            if kind == id && *n > 0 {
                link(&mut actions, &format!("edit-module-{n}"), &format!("Edit {title}"), false);
            }
        }
        if !actions.is_empty() {
            let _ = write!(s, r#"<section class="cu-tool-edits"><h2>Edit local entries</h2>{actions}</section>"#);
        }
    }
    s.push_str("</div>");
    s
}

fn id_card(a: &AccountScreens) -> String {
    let mut body = String::new();
    module_back(&mut body);
    body.push_str(r#"<div class="cu-tool-page" data-tool="idcard"><section class="cu-id-surface" aria-label="Saved student profile"><header class="cu-id-banner">"#);
    body.push_str(&tool_mark("idcard"));
    body.push_str(r#"<div><span class="cu-tool-eyebrow">Personal reference</span><p>Not an official university ID.</p></div></header><div class="cu-id-identity">"#);
    body.push_str(&photo(a));
    body.push_str("<div>");
    if let Some(name) = a.display_name.as_deref().filter(|n| !n.trim().is_empty()) {
        let _ = write!(body, "<h2>{}</h2>", esc(name));
    } else {
        body.push_str("<h2>Student name unavailable</h2>");
    }
    optional(&mut body, "Course", a.course.as_deref());
    optional(&mut body, "Section", a.local.section.as_deref());
    body.push_str(r#"</div></div><div class="cu-id-uid">"#);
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
    body.push_str("</div></section>");
    if a.local.native.photo {
        link(&mut body, "select-photo", "Choose profile photo", false);
    }
    body.push_str("</div>");
    body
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
        "idcard" => ("ID Card", id_card(a)),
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
        Some(cu_ui_model::Route::Result) => manual_actions(&mut s, a, "result", None),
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
    let mut out = String::from(r#"<div class="forecast-observed">"#);
    home_attendance_gauge(&mut out, observed.attended(), observed.total(), target);
    let _ = write!(
        out,
        r#"<span class="forecast-baseline"><strong>{}/{} attended</strong>"#,
        observed.attended(),
        observed.total()
    );
    if let Some(t) = target {
        let _ = write!(out, "<small>{t}% target</small>");
    }
    out.push_str("</span></div>");
    if let Some(t) = target {
        if let Ok(f) = observed.forecast(t) {
            let (tone, msg) = match f.must_attend {
                Required::Classes(0) => {
                    ("on-track", format!("Safe to miss up to {} classes at {t}%.", f.can_miss))
                }
                Required::Classes(n) => {
                    ("low", format!("Attend the next {n} classes to reach {t}%."))
                }
                Required::Unreachable => {
                    ("low", format!("The target of {t}% cannot be reached from these counts."))
                }
            };
            let _ = write!(out, r#"<p class="forecast-guidance {tone}">{msg}</p>"#);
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
                let _ = write!(
                    out,
                    r#"<p class="forecast-scheduled">{n} scheduled {unit} in {days} days.</p><dl class="forecast-outcomes"><div><dt>Miss all</dt><dd>{miss:.1}%</dd></div><div><dt>Attend all</dt><dd>{attend:.1}%</dd></div></dl>"#
                );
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
    let mut out = format!(
        r#"<div class="prediction-page"><section class="prediction-period" aria-label="Forecast controls"><p class="prediction-caption">Attendance forecast</p><h2>Next {days} days</h2><p>Based on your saved classes. This does not change your CUIMS attendance.</p><nav class="days prediction-presets" aria-label="Forecast period">"#
    );
    let mut presets = vec![7, 30, 60, 90, days];
    presets.sort_unstable();
    presets.dedup();
    for d in presets {
        link(
            &mut out,
            &format!("prediction-{d}"),
            &format!("{d} days"),
            d == days,
        );
    }
    out.push_str(r#"</nav><nav class="prediction-adjust" aria-label="Adjust forecast period">"#);
    if days > 7 {
        link(&mut out, &format!("prediction-{}", days - 1), "One day shorter", false);
    }
    if days < 90 {
        link(&mut out, &format!("prediction-{}", days + 1), "One day longer", false);
    }
    out.push_str("</nav>");
    if a.local.native.horizon_picker {
        link(
            &mut out,
            &format!("choose-horizon-{days}"),
            "Choose any forecast window (slider)",
            false,
        );
    }
    out.push_str("</section>");
    match &a.subjects {
        None => out.push_str(&note("Subjects unavailable.")),
        Some(v) if v.is_empty() => out.push_str(&note("No saved subjects.")),
        Some(rows) => {
            for r in rows {
                let _ = write!(out, r#"<article class="prediction-card"><h2>{}</h2>"#, esc(&r.name));
                out.push_str(&forecast_subject(a, r, days));
                out.push_str("</article>");
            }
        }
    }
    link(
        &mut out,
        "forecast",
        "Lock saved academics and open the separate what-if calculator",
        false,
    );
    out.push_str("</div>");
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
    let mut s = format!(
        r#"<div class="subject-detail"><header class="subject-detail-heading"><h2>{}</h2>"#,
        esc(&r.name)
    );
    optional(&mut s, "Course code", Some(&r.code));
    s.push_str(r#"</header><section class="subject-detail-panel subject-detail-schedule"><h3>Timetable</h3>"#);
    match &a.timetable {
        None => s.push_str(&note("Subject timetable unavailable.")),
        Some(v) if v.is_empty() => s.push_str(&note("No saved classes.")),
        Some(_) => {
            // Use only class rows that the scoped loader explicitly attached to this subject.
            match a.local.subject_slots.get(&id).filter(|rows| !rows.is_empty()) {
                Some(rows) => {
                    s.push_str(r#"<ul class="subject-times">"#);
                    for (d, start, end, room) in rows {
                        let _ = write!(
                            s,
                            r#"<li><span>{}: {} – {}</span>"#,
                            d.label(),
                            time(*start),
                            time(*end)
                        );
                        if !room.trim().is_empty() {
                            let _ = write!(s, r#"<span class="subject-room">{}</span>"#, esc(room));
                        }
                        s.push_str("</li>");
                    }
                    s.push_str("</ul>");
                }
                None => s.push_str(&note("No linked class times available.")),
            }
        }
    }
    s.push_str(r#"</section><div class="pair subject-detail-pair"><section class="subject-detail-panel"><h3>Prediction</h3>"#);
    s.push_str(&forecast_subject(a, r, 30));
    s.push_str(r#"</section><section class="subject-detail-panel subject-course-plan"><h3>Course plan</h3>"#);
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
    s.push_str(r#"</section></div><section class="subject-detail-panel subject-local-notes"><h3>Local attendance notes</h3><p>Manually recorded on this device, not official CUIMS history.</p>"#);
    match &a.local.recent_attendance {
        Some(v) if !v.is_empty() => {
            s.push_str(r#"<ul class="home-attendance-history">"#);
            for (date, status) in v.iter().take(10) {
                let _ = write!(
                    s,
                    r#"<li class="{}">{}</li>"#,
                    local_attendance_tone(status),
                    esc(&format!("{date} · {status}"))
                );
            }
            s.push_str("</ul>");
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
    s.push_str("</section>");
    link(&mut s, "subjects", "All subjects", false);
    s.push_str("</div>");
    s
}
fn more() -> String {
    use cu_ui_model::Route;
    let mut s = String::from(r#"<nav class="cu-tool-index" aria-label="More options">"#);
    let mut group_open = false;
    for r in cu_ui_model::MORE_ACTIONS {
        let Some(id) = cu_ui_model::path_for_route(r) else {
            continue;
        };
        let section = match r {
            Route::Sync => Some("Academics"),
            Route::Module(Module::Messages) => Some("Campus tools"),
            Route::IdCard => Some("Your workspace"),
            _ => None,
        };
        if let Some(section) = section {
            if group_open {
                s.push_str("</div></section>");
            }
            let _ = write!(
                s,
                r#"<section class="cu-tool-index-group"><h2 class="cu-tool-group">{section}</h2><div class="cu-tool-group-rows">"#
            );
            group_open = true;
        }
        let description = match r {
            Route::Sync => "Review imports from the official portal",
            Route::Prediction => "Plan around your current attendance",
            Route::Subjects => "Attendance, classes, and course plans",
            Route::Module(Module::Messages) => "Saved university messages",
            Route::Module(Module::DateSheet) => "Exam schedule and countdowns",
            Route::Module(Module::Leaves) => "Saved leave applications",
            Route::Module(Module::Notices) => "Saved university announcements",
            Route::Module(Module::Fees) => "Balances and receipts",
            Route::Module(Module::Hostel) => "Residence details and mess notices",
            Route::IdCard => "Your private student profile",
            Route::Settings => "Display, backups, and privacy",
            _ => "",
        };
        let label = esc(r.label());
        let _ = write!(
            s,
            r#"<a class="cu-tool-row" href="/screen/{id}" aria-label="{label}">{}<span class="cu-tool-row-copy"><strong>{label}</strong><small>{description}</small></span><span class="cu-tool-chevron" aria-hidden="true">›</span></a>"#,
            tool_mark(&id)
        );
    }
    if group_open {
        s.push_str("</div></section>");
    }
    s.push_str("</nav>");
    s
}

fn setting_link(out: &mut String, route: &str, label: &str, detail: Option<&str>) {
    let label = esc(label);
    let description = if detail.is_some() {
        format!(r#" aria-describedby="setting-hint-{route}""#)
    } else {
        String::new()
    };
    let _ = write!(
        out,
        r#"<a class="cu-setting-row" href="/screen/{route}" aria-label="{label}"{description}><span class="cu-setting-row-label"><strong>{label}</strong>"#
    );
    if let Some(hint) = detail {
        let _ = write!(out, r#"<small id="setting-hint-{route}">{}</small>"#, esc(hint));
    }
    out.push_str(r#"</span><span class="cu-tool-chevron" aria-hidden="true">›</span></a>"#);
}

fn settings(a: &AccountScreens) -> String {
    let n = &a.local.native;
    let mut s = String::new();
    module_back(&mut s);
    s.push_str(r#"<div class="cu-tool-page cu-tool-settings" data-tool="settings"><section class="cu-setting-card"><header><p>On this device</p><h2>Local profile</h2></header><div class="cu-profile-facts">"#);
    for (label, v) in [
        ("Student", &a.display_name),
        ("Course", &a.course),
        ("Section", &a.local.section),
        ("Mentor", &a.mentor),
    ] {
        optional(&mut s, label, v.as_deref());
    }
    s.push_str("</div>");
    if n.profile {
        setting_link(&mut s, "edit-profile", "Edit local profile", None);
    }
    if n.photo {
        setting_link(&mut s, "select-photo", "Choose profile photo", None);
    }
    s.push_str(r#"</section><section class="cu-setting-card"><header><p>Preferences</p><h2>Display and attendance</h2></header>"#);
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
        setting_link(&mut s, "edit-preferences", "Change display or attendance target", None);
        setting_link(
            &mut s,
            "interface-sounds",
            "Interface sounds",
            Some("Optional feedback for app controls."),
        );
    }
    s.push_str(r#"</section><section class="cu-setting-card"><header><p>Import review</p><h2>University records</h2></header><p>Review what you import. Local changes do not modify university records.</p>"#);
    setting_link(&mut s, "sync", "Open CUIMS", None);
    s.push_str("</section>");
    if n.backup {
        s.push_str(r#"<section class="cu-setting-card"><header><p>Portability</p><h2>Backups</h2></header><p>Export an encrypted copy, or review a backup before importing it.</p>"#);
        setting_link(&mut s, "export-backup", "Export encrypted backup", None);
        setting_link(&mut s, "import-backup", "Review an encrypted backup for import", None);
        setting_link(&mut s, "import-legacy-backup", "Review legacy academic JSON as local data", None);
        s.push_str("</section>");
    }
    if n.privacy || n.logout {
        s.push_str(r#"<section class="cu-setting-card cu-setting-privacy"><header><p>Account controls</p><h2>Privacy and access</h2></header>"#);
        if n.privacy {
            setting_link(&mut s, "manage-privacy", "Lock and privacy settings", None);
            setting_link(&mut s, "clear-academic-records", "Review clearing local academic records", None);
        }
        if n.logout {
            setting_link(&mut s, "logout-review", "Review sign-out", None);
        }
        s.push_str("</section>");
    }
    s.push_str(r#"<section class="cu-setting-card"><header><p>App information</p><h2>About</h2></header><p>CU Student Portal · Rust rewrite.</p></section></div>"#);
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
