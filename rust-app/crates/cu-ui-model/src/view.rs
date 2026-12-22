use crate::{Route, Shell, Surface, MORE_ACTIONS, QUICK_ACTIONS, TABS};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub background: u32,
    pub surface: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub outline: u32,
}
impl Theme {
    pub fn colors(self) -> Colors {
        match self {
            Self::Dark => Colors {
                background: 0xff050505,
                surface: 0xff141414,
                text: 0xfff5f5f5,
                muted: 0xffb8b8b8,
                accent: 0xffb3001b,
                outline: 0xff2a2a2a,
            },
            Self::Light => Colors {
                background: 0xfff6f1e7,
                surface: 0xfffffcf4,
                text: 0xff1c2228,
                muted: 0xff5c665f,
                accent: 0xffb3001b,
                outline: 0xffe3d9c6,
            },
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Heading,
    Text,
    Nav,
    Tab,
}
/// One semantic node. Android host must preserve selected state, role and label
/// for assistive technology. No hidden statement duplicates a private value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub role: Role,
    pub text: String,
    pub route: Option<Route>,
    pub selected: bool,
}
impl Node {
    fn line(role: Role, text: impl Into<String>) -> Self {
        Self {
            role,
            text: text.into(),
            route: None,
            selected: false,
        }
    }
    fn link(role: Role, route: Route, selected: bool) -> Self {
        Self {
            role,
            text: route.label().into(),
            route: Some(route),
            selected,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopicRow {
    pub id: i64,
    pub title: String,
    pub detail: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubjectRow {
    pub id: i64,
    pub name: String,
    pub code: String,
    pub attendance: Option<(u32, u32)>,
    pub credits: Option<u16>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SubjectSort {
    #[default]
    Name,
    LowestAttendance,
    Credits,
}
fn cmp_ratio(a: Option<(u32, u32)>, b: Option<(u32, u32)>) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    let valid = |p: Option<(u32, u32)>| p.filter(|&(a, t)| a <= t && t > 0);
    match (valid(a), valid(b)) {
        (Some((a, t)), Some((b, u))) => {
            (u64::from(a) * u64::from(u)).cmp(&(u64::from(b) * u64::from(t)))
        }
        (Some(_), None) => Less,
        (None, Some(_)) => Greater,
        (None, None) => Equal,
    }
}
pub fn sorted_subjects(rows: &[SubjectRow], order: SubjectSort) -> Vec<&SubjectRow> {
    let mut r: Vec<_> = rows.iter().collect();
    r.sort_by(|a, b| {
        match order {
            SubjectSort::Name => std::cmp::Ordering::Equal,
            SubjectSort::LowestAttendance => cmp_ratio(a.attendance, b.attendance),
            SubjectSort::Credits => b.credits.cmp(&a.credits),
        }
        .then_with(|| a.name.cmp(&b.name))
        .then(a.id.cmp(&b.id))
    });
    r
}
/// The enclosing data layer supplies only rows filtered to this route/account.
/// Explicit None means unread/unavailable; Some(empty) means observed no records.
/// This model never persists personal strings or treats a default as an observed 0.
#[derive(Default)]
pub struct Snapshot {
    pub display_name: Option<String>,
    pub course: Option<String>,
    pub mentor: Option<String>,
    pub cgpa: Option<f64>,
    pub cgpa_hidden: bool,
    pub uid: Option<String>,
    pub uid_revealed: bool,
    pub subjects: Option<Vec<SubjectRow>>,
    pub sort: SubjectSort,
    pub topic: Option<(Route, Vec<TopicRow>)>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub surface: Surface,
    pub private_window: bool,
    pub nodes: Vec<Node>,
}
fn label_num(value: Option<f64>) -> String {
    value
        .filter(|v| v.is_finite() && (0.0..=10.0).contains(v))
        .map_or_else(|| "Unavailable".into(), |v| format!("{v:.2}"))
}
fn subject_line(s: &SubjectRow) -> String {
    let a = s.attendance.filter(|&(a, t)| t > 0 && a <= t).map_or_else(
        || "Attendance unavailable".into(),
        |(a, t)| format!("{a}/{t} attended"),
    );
    if s.code.is_empty() {
        format!("{} · {a}", s.name)
    } else {
        format!("{} ({}) · {a}", s.name, s.code)
    }
}
pub fn build_page(shell: &Shell, data: &Snapshot) -> Page {
    let surface = shell.surface();
    let mut nodes = Vec::new();
    let label = match surface {
        Surface::RootBlocked => "Device check",
        Surface::Loading => "Loading",
        Surface::Locked => "Unlock CU Student Portal",
        Surface::PinSetup => "Set up app lock",
        Surface::Screen(r) => r.label(),
    };
    nodes.push(Node::line(Role::Heading, label));
    if let Surface::Screen(route) = surface {
        match route {
            Route::Login => {
                nodes.push(Node::line(Role::Text,"Enter your university UID. Complete CAPTCHA and submit on the official CUIMS site."));
                nodes.push(Node::link(Role::Nav, Route::Sync, false));
            }
            Route::Sync | Route::AutoSync => {
                nodes.push(Node::line(Role::Text, "Official CUIMS portal"))
            }
            Route::Home => {
                if let Some(name) = data.display_name.as_ref().filter(|s| !s.trim().is_empty()) {
                    nodes.push(Node::line(Role::Text, name));
                }
                for (label, value) in [("Course", &data.course), ("Mentor", &data.mentor)] {
                    if let Some(v) = value.as_ref().filter(|s| !s.trim().is_empty()) {
                        nodes.push(Node::line(Role::Text, format!("{label}: {v}")));
                    }
                }
                let cgpa = if data.cgpa_hidden {
                    "Hidden".into()
                } else {
                    label_num(data.cgpa)
                };
                nodes.push(Node::line(Role::Text, format!("CGPA: {cgpa}")));
                for r in QUICK_ACTIONS {
                    nodes.push(Node::link(Role::Nav, r, false));
                }
                for r in [
                    Route::Subjects,
                    Route::AutoSync,
                    Route::Settings,
                    Route::More,
                ] {
                    nodes.push(Node::link(Role::Nav, r, false));
                }
                add_subjects(&mut nodes, data);
            }
            Route::Subjects => add_subjects(&mut nodes, data),
            Route::Subject(id) => match data
                .subjects
                .as_ref()
                .and_then(|v| v.iter().find(|s| s.id == id))
            {
                Some(s) => nodes.push(Node::line(Role::Text, subject_line(s))),
                None => nodes.push(Node::line(Role::Text, "Subject unavailable")),
            },
            Route::More => {
                for r in MORE_ACTIONS {
                    nodes.push(Node::link(Role::Nav, r, false));
                }
            }
            Route::IdCard => {
                nodes.push(Node::line(
                    Role::Text,
                    if !data.uid_revealed {
                        "University UID: hidden".into()
                    } else {
                        format!(
                            "University UID: {}",
                            data.uid
                                .as_deref()
                                .filter(|s| !s.is_empty())
                                .unwrap_or("Unavailable")
                        )
                    },
                ));
                nodes.push(Node::line(
                    Role::Text,
                    "Personal reference only; not an official university ID.",
                ));
            }
            Route::Settings => nodes.push(Node::link(Role::Nav, Route::Sync, false)),
            r => {
                match &data.topic {
                    Some((scope, rows)) if *scope == r => {
                        if rows.is_empty() {
                            nodes.push(Node::line(Role::Text, "No records"));
                        }
                        for row in rows {
                            nodes.push(Node::line(Role::Text, &row.title));
                            if let Some(v) = &row.detail {
                                nodes.push(Node::line(Role::Text, v));
                            }
                        }
                    }
                    _ => nodes.push(Node::line(Role::Text, "Records unavailable")),
                }
                if matches!(r, Route::Timetable | Route::Result) {
                    nodes.push(Node::link(Role::Nav, Route::Sync, false));
                }
                if r == Route::Marks {
                    nodes.push(Node::link(Role::Nav, Route::AutoSync, false));
                }
            }
        }
        if shell.tabs_visible() {
            for r in TABS {
                nodes.push(Node::link(Role::Tab, r, r == route));
            }
        }
    }
    Page {
        surface,
        private_window: shell.needs_secure_window(),
        nodes,
    }
}
fn add_subjects(nodes: &mut Vec<Node>, data: &Snapshot) {
    match &data.subjects {
        None => nodes.push(Node::line(Role::Text, "Subjects unavailable")),
        Some(v) if v.is_empty() => nodes.push(Node::line(Role::Text, "No subjects")),
        Some(v) => {
            for s in sorted_subjects(v, data.sort) {
                if s.id > 0 {
                    nodes.push(Node {
                        role: Role::Nav,
                        text: subject_line(s),
                        route: Some(Route::Subject(s.id)),
                        selected: false,
                    });
                }
            }
        }
    }
}
