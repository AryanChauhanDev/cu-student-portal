//! Rust-authored prototype markup. No JavaScript, no live student records, and
//! no claim that entering or leaving the official pane changed login status.

use cu_ui_model::{AccountScreens, StoreStatus};
#[path = "academic_pages.rs"]
mod academic_pages;

pub(super) fn document(route: &str) -> Option<String> {
    document_with_store_status(route, None, StoreStatus::Unchecked)
}
#[allow(dead_code)]
pub(super) fn document_with_account(
    route: &str,
    account: Option<&AccountScreens>,
) -> Option<String> {
    document_with_store_status(
        route,
        account,
        if account.is_some() {
            StoreStatus::Ready
        } else {
            StoreStatus::Unchecked
        },
    )
}
pub(super) fn document_with_store_status(
    route: &str,
    account: Option<&AccountScreens>,
    status: StoreStatus,
) -> Option<String> {
    let authorized = account.filter(|_| status == StoreStatus::Ready);
    let public_entry = matches!(
        route,
        "startup" | "returning" | "startup-unavailable" | "login" | "portal-blocked" | "portal-unavailable"
    );
    let (heading, body) = match route {
        "startup" => (
            "Opening CU Student Portal",
            r#"<p class="state-note" role="status">Checking this device’s private workspace. No student records have been opened.</p>"#.into(),
        ),
        "returning" => (
            "Welcome back",
            r#"<section class="entry-card" aria-label="Saved academics">
                <p>Unlock the CUIMS records already saved on this device.</p>
                <a class="primary" href="/offline/unlock">Unlock saved academics</a>
            </section>"#.into(),
        ),
        "startup-unavailable" => (
            "Workspace unavailable",
            r#"<section class="entry-card" aria-label="Device check">
                <p>The app couldn’t verify this device or its saved registration. No account has been opened or reset.</p>
                <a class="primary" href="/screen/retry-startup">Retry device check</a>
            </section>"#.into(),
        ),
        "login" => (
            "CU Student Portal",
            r#"<div class="entry-card"><a class="primary" href="/portal/students">Login with CUIMS</a></div>"#.into(),
        ),
        "portal-blocked" => (
            "Portal page blocked",
            r#"<section class="entry-card"><p>This page was not an approved secure CUIMS page. Nothing was imported from it.</p><a class="primary" href="/screen/login">Back to CUIMS login</a></section>"#.into(),
        ),
        "portal-unavailable" => (
            "Portal unavailable",
            r#"<section class="entry-card"><p>The portal could not be displayed. No successful login or import was confirmed.</p><a class="primary" href="/screen/login">Back to CUIMS login</a></section>"#.into(),
        ),
        _ => academic_pages::content(route, authorized?)?,
    };
    let mut body = body;
    // Public entry surfaces must not depend on any saved account fields.
    let theme = if !public_entry && authorized.is_some_and(|a| a.local.dark_theme == Some(false)) {
        "light"
    } else {
        "dark"
    };
    // Give the bottom navigation its own layout row, rather than letting it cover tappable
    // content (especially expanded marks lists at a handset-sized viewport).
    let nav = body
        .rfind("<nav aria-label=\"Academic pages\">")
        .map(|pos| body.split_off(pos))
        .unwrap_or_default();
    let (frame, start, end) = if nav.is_empty() {
        ("", "", "")
    } else {
        (
            "academic-frame",
            "<div class=\"academic-scroll\">",
            "</div>",
        )
    };
    let motion = match authorized.map(|_| route) {
        Some("home" | "marks" | "results" | "timetable") => "primary-screen",
        Some(s) if s.starts_with("timetable-") => "primary-screen",
        _ => "",
    };
    let surface = if route == "login" {
        "entry-page login-page"
    } else if public_entry {
        "entry-page"
    } else {
        ""
    };
    let header = if route == "login" {
        format!(r#"<header class="page-heading login-intro"><span class="monogram" aria-hidden="true">CU</span><h1 class="login-brand">{heading}</h1></header>"#)
    } else {
        format!(r#"<header class="page-heading"><p class="kicker">CU Student Portal</p><h1>{heading}</h1></header>"#)
    };
    let ui_css = include_str!("ui-shell.css");
    // Integrated, feature-specific styles are layered after the trusted shared sheet.
    let screen_css = match route {
        "home" | "subjects" | "prediction" => include_str!("ui-home.css"),
        p if p.starts_with("subject-") || p.starts_with("prediction-") => include_str!("ui-home.css"),
        "timetable" => include_str!("ui-timetable.css"),
        p if p.starts_with("timetable-") => include_str!("ui-timetable.css"),
        "marks" | "results" => include_str!("ui-marks-results.css"),
        "messages" | "datesheet" | "leaves" | "notices" | "fees" | "hostel" | "idcard" | "more" | "settings" => include_str!("ui-modules.css"),
        _ => "",
    };
    Some(format!(
        r#"<!doctype html><html lang="en" data-theme="{theme}"><head><meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; font-src https://cu-preview.invalid/assets/inter.ttf; style-src 'unsafe-inline'; base-uri 'none'; script-src 'none'; form-action 'none'; object-src 'none'">
        <title>{heading}</title><style>{ui_css}{screen_css}</style></head><body>
        <main class="{motion} {frame} {surface}">{start}{header}{body}{end}{nav}</main></body></html>"#
    ))
}

#[cfg(test)]
mod tests {
    use super::document;

    #[test]
    fn cold_start_shell_does_not_disclose_private_records_or_open_a_portal_implicitly() {
        let loading = document("startup").unwrap();
        assert!(!loading.contains(" href="));
        let failed = document("startup-unavailable").unwrap();
        assert_eq!(failed.matches(" href=").count(), 1);
        assert!(failed.contains(r#"href="/screen/retry-startup">Retry device check"#));
        let returning = document("returning").unwrap();
        assert_eq!(returning.matches(" href=").count(), 1);
        assert!(returning.contains(r#"href="/offline/unlock">Unlock saved academics"#));
        for doc in [loading, failed, returning] {
            assert!(!doc.contains("<input"));
            assert!(!doc.contains("<script"));
            assert!(!doc.contains("<form"));
        }
    }

    #[test]
    fn login_has_only_the_official_students_action_and_no_credential_fields() {
        let html = document("login").unwrap();
        assert!(html.contains("default-src 'none'"));
        assert!(html.contains("script-src 'none'"));
        assert!(html.contains("form-action 'none'"));
        assert!(html.contains(r#"<h1 class="login-brand">CU Student Portal</h1>"#));
        assert_eq!(html.matches(" href=").count(), 1);
        assert!(html.contains(r#"href="/portal/students">Login with CUIMS</a>"#));
        assert!(!html.contains("<script"));
        assert!(!html.contains("<form"));
        assert!(!html.contains("<input"));
    }

    #[test]
    fn retired_and_unauthenticated_routes_fail_closed() {
        for route in [
            "", "home", "marks", "https://students.cuchd.in/", "<svg>", "forecast",
            "forecast?attended=27&total=34&target=75", "scenario",
            "scenario?attended=8&total=10&miss=2&attend=1&target=75",
            "offline-sections", "preview-status", "/portal/uims",
        ] {
            assert!(document(route).is_none(), "{route:?}");
        }
    }
}

#[cfg(test)]
mod scoped_tests {
    use super::{document, document_with_account, document_with_store_status};
    use cu_ui_model::*;
    fn d(i: u8) -> Weekday {
        Weekday::new(i).unwrap()
    }
    fn slot(i: u8, start: u16, end: u16, title: &str) -> ScheduleEntry {
        ScheduleEntry {
            day: d(i),
            start,
            end,
            subject: title.into(),
            code: "".into(),
            room: "Lab".into(),
            teacher: "".into(),
            teacher_code: "".into(),
            group: "".into(),
            kind: "Lab".into(),
        }
    }
    fn row(title: &str, status: &str, amount: Option<u64>, paid: Option<u64>) -> ModuleEntry {
        ModuleEntry {
            module: Module::Fees,
            title: title.into(),
            body: "".into(),
            status: status.into(),
            date: "".into(),
            amount_paise: amount,
            paid_paise: paid,
            recorded_due_paise: None,
            current_fee_snapshot: Some(1),
        }
    }
    #[test]
    fn nonready_gates_cannot_render_even_a_supplied_account() {
        let a = AccountScreens {
            display_name: Some("Never disclose".into()),
            ..Default::default()
        };
        for status in [
            StoreStatus::Unchecked,
            StoreStatus::NoLocalProfile,
            StoreStatus::Unavailable,
            StoreStatus::Locked,
        ] {
            for path in [
                "home",
                "marks",
                "results",
                "timetable",
                "timetable-7",
                "fees",
                "idcard",
            ] {
                assert!(document_with_store_status(path, Some(&a), status).is_none());
            }
            for path in [
                "login",
                "startup",
                "returning",
                "startup-unavailable",
                "portal-blocked",
                "portal-unavailable",
            ] {
                let page = document_with_store_status(path, Some(&a), status).unwrap();
                assert!(!page.contains("Never disclose"));
                assert!(!page.contains("/screen/home"));
            }
        }
        assert!(document_with_store_status("home", None, StoreStatus::Ready).is_none());
        assert!(!document("login").unwrap().contains("/offline/unlock"));
    }
    #[test]
    fn account_text_is_escaped_and_hidden_cgpa_is_absent() {
        let a = AccountScreens {
            display_name: Some("Example < & >".into()),
            cgpa: Some(9.87),
            cgpa_hidden: true,
            ..Default::default()
        };
        let page = document_with_account("home", Some(&a)).unwrap();
        assert!(page.contains("Example &lt; &amp; &gt;"));
        assert!(!page.contains("Example < & >"));
        assert!(page.contains("CGPA: Hidden"));
        assert!(!page.contains("9.87"));
        for id in [
            "messages",
            "prediction",
            "datesheet",
            "leaves",
            "notices",
            "fees",
            "hostel",
            "idcard",
        ] {
            assert!(page.contains(&format!("href=\"/screen/{id}\"")));
        }
    }
    #[test]
    fn schedule_filters_sunday_has_one_next_and_current_interval_is_half_open() {
        let mut a = AccountScreens {
            clock: Some(DayClock {
                day: d(7),
                minute: Some(600),
            }),
            timetable: Some(vec![
                slot(7, 630, 670, "Later"),
                slot(7, 610, 625, "Earliest future"),
                slot(7, 600, 610, "Current"),
                slot(7, 550, 600, "Just finished"),
                slot(1, 400, 490, "Monday only"),
            ]),
            ..Default::default()
        };
        let page = document_with_account("timetable", Some(&a)).unwrap();
        assert!(page.contains("Sun · Today"));
        assert!(page.contains("Sun (4)"));
        assert!(!page.contains("Monday only"));
        assert_eq!(page.matches("Now ·").count(), 1);
        assert_eq!(page.matches("Up next ·").count(), 1);
        assert!(page.contains("<h3>Earliest future</h3><p>Up next ·"));
        assert!(page.contains("<h3>Current</h3><p>Now ·"));
        let mon = document_with_account("timetable-1", Some(&a)).unwrap();
        assert!(mon.contains("Monday only"));
        assert!(!mon.contains("Today"));
        assert!(!mon.contains("Up next ·"));
        a.clock = None;
        assert!(document_with_account("timetable", Some(&a))
            .unwrap()
            .contains("Choose a weekday."));
        for route in ["timetable-0", "timetable-07", "timetable-8"] {
            assert!(document_with_account(route, Some(&a)).is_none());
        }
    }
    #[test]
    fn marks_local_roster_does_not_turn_unobserved_cuims_marks_into_zero() {
        let mut a = AccountScreens::default();
        a.local.marks_roster = Some(Vec::new());
        a.local.saved_assessments = Some(0);
        let page = document_with_account("marks", Some(&a)).unwrap();
        assert!(!page.contains("0 saved subjects · 0 saved exams"));
        a.local.marks_roster = Some(vec![(1, "Verified roster course".into(), "V1".into())]);
        let page = document_with_account("marks", Some(&a)).unwrap();
        assert!(page.contains("On this device: 1 saved subject · 0 saved exams"));
        assert!(page.contains("<summary>Verified roster course · 0 saved exams</summary><p>Marks unavailable.</p>"));
        assert!(page.contains("Marks unavailable on this device."));
        assert!(!page.contains("No saved assessments."));
        assert!(!page.contains("Subject marks radar"));
    }
    #[test]
    fn unavailable_empty_zero_and_ambiguous_weights_are_not_conflated() {
        let mut a = AccountScreens::default();
        assert!(document_with_account("marks", Some(&a))
            .unwrap()
            .contains("Marks unavailable"));
        a.marks = Some(Vec::new());
        assert!(document_with_account("marks", Some(&a))
            .unwrap()
            .contains("No saved assessments"));
        a.marks = Some(vec![
            AssessmentEntry {
                subject_id: 2,
                subject: "Networks".into(),
                code: "N2".into(),
                exam: "MST".into(),
                date: "".into(),
                earned: Some(0.0),
                maximum: Some(10.0),
            },
            AssessmentEntry {
                subject_id: 2,
                subject: "Networks".into(),
                code: "N2".into(),
                exam: "Next".into(),
                date: "".into(),
                earned: None,
                maximum: Some(10.0),
            },
        ]);
        let p = document_with_account("marks", Some(&a)).unwrap();
        assert!(p.contains("0 / 10"));
        assert!(p.contains("Score unavailable"));
        assert!(!p.contains("% overall"));
        a.results = Some(vec![GradeEntry {
            semester: None,
            subject: "Example".into(),
            code: "".into(),
            grade: "F".into(),
            points: Some(0.0),
            credits: None,
        }]);
        let p = document_with_account("results", Some(&a)).unwrap();
        assert!(p.contains("Semester not reported"));
        assert!(p.contains("Grade points: 0"));
        assert!(p.contains("Credits: Unavailable"));
    }
    #[test]
    fn partial_or_invalid_fee_records_never_show_a_grand_total() {
        let mut a = AccountScreens {
            modules: Some(vec![row("Tuition", "Partial", Some(12345), Some(2345))]),
            ..Default::default()
        };
        let p = document_with_account("fees", Some(&a)).unwrap();
        assert!(p.contains("Total: ₹123.45 · Paid: ₹23.45 · Due: ₹100.00"));
        a.modules
            .as_mut()
            .unwrap()
            .push(row("Receipt", "Paid receipt", Some(100), Some(100)));
        let p = document_with_account("fees", Some(&a)).unwrap();
        assert!(p.contains("Full fee totals unavailable"));
        assert!(!p.contains("Total: ₹"));
        assert!(p.contains("Tuition"));
        assert!(!document_with_account("messages", Some(&a))
            .unwrap()
            .contains("Tuition"));
        a.modules = Some(vec![row("Unreported", "", Some(12345), None)]);
        assert!(document_with_account("fees", Some(&a))
            .unwrap()
            .contains("Full fee totals unavailable"));
    }
    #[test]
    fn fee_row_only_reports_observed_due_and_totals_require_one_current_snapshot() {
        let mut observed = row("Remaining", "Due amount only", None, None);
        observed.recorded_due_paise = Some(0);
        let mut a = AccountScreens {
            modules: Some(vec![observed]),
            ..Default::default()
        };
        let p = document_with_account("fees", Some(&a)).unwrap();
        assert!(
            p.contains("Recorded balance due: ₹0.00")
                && p.contains("Full fee totals unavailable")
                && !p.contains("Recorded amount:")
        );
        let one = row("A", "", Some(500), Some(100));
        let mut two = row("B", "", Some(700), Some(100));
        two.current_fee_snapshot = Some(2);
        a.modules = Some(vec![one, two]);
        assert!(document_with_account("fees", Some(&a))
            .unwrap()
            .contains("Full fee totals unavailable"));
    }
    #[test]
    fn login_never_uses_loaded_account_data_or_restores_a_second_action() {
        let mut ready = AccountScreens {
            display_name: Some("Never disclose".into()),
            ..Default::default()
        };
        ready.local.dark_theme = Some(false);
        assert_eq!(document_with_account("login", Some(&ready)), document("login"));
        for retired in ["forecast", "scenario", "offline-sections", "preview-status"] {
            assert!(document_with_account(retired, Some(&ready)).is_none());
        }
        for route in ["portal-blocked", "portal-unavailable"] {
            let body = document(route).unwrap();
            assert_eq!(body.matches(" href=").count(), 1);
            assert!(body.contains(r#"href="/screen/login">Back to CUIMS login"#));
        }
    }
}
