//! Rust-authored prototype markup. No JavaScript, no live student records, and
//! no claim that entering or leaving the official pane changed login status.

use crate::academics::{Attendance, Required};
use cu_ui_model::{AccountScreens, Route, StoreStatus};
#[path = "academic_pages.rs"]
mod academic_pages;

const LOGIN_HERO: &str = r#"<div class="login-intro">
    <span class="monogram" aria-hidden="true">CU</span>
    <div class="login-lockup">
    <p class="entry-label">Academic workspace</p>
    <p class="login-brand">CU Student Portal</p>
    </div>
    </div>"#;
const OFFLINE_TOOLS: &str = r#"<nav class="entry-tools" aria-label="Offline tools">
    <h2 class="entry-label">Without signing in</h2>
    <a href="/screen/forecast">Offline attendance forecast</a>
    <a href="/screen/offline-sections">About offline sections</a>
    <a href="/screen/preview-status">Build status</a>
    </nav>"#;

fn forecast_form(input: Option<[u32; 3]>) -> String {
    let value = |i: usize| input.map(|n| n[i].to_string()).unwrap_or_default();
    let attended = value(0);
    let total = value(1);
    let target = if input.is_some() {
        value(2)
    } else {
        "75".to_owned()
    };
    format!(r#"<p class="quiet">Enter your totals for a one-time estimate. Nothing is saved or changed in CUIMS.</p>
    <form class="estimate-form" method="get" action="/screen/forecast">
    <fieldset><legend><span class="estimate-step" aria-hidden="true">01</span> Attendance totals</legend><div class="estimate-grid">
    <div><label for="attended">Classes attended</label><input id="attended" name="attended" inputmode="numeric" type="number" min="0" max="999999" step="1" value="{attended}" required></div>
    <div><label for="total">Classes held</label><input id="total" name="total" inputmode="numeric" type="number" min="1" max="999999" step="1" value="{total}" required></div>
    </div></fieldset>
    <fieldset><legend><span class="estimate-step" aria-hidden="true">02</span> Your target</legend>
    <div class="estimate-target"><label for="target">Attendance target (%)</label><input id="target" name="target" inputmode="numeric" type="number" min="1" max="100" step="1" value="{target}" required></div></fieldset>
    <button type="submit">Calculate</button></form>
    <nav class="tool-links" aria-label="Attendance tools"><a href="/screen/scenario">Try an attendance what-if</a>
    <a href="/screen/login">Back to CUIMS login</a></nav>"#)
}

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
    let heading;
    let mut body: String;
    match route {
        "startup" => {
            heading = "Opening CU Student Portal";
            body = r#"<p class="state-note" role="status">Checking this device’s private workspace. No student records have been opened.</p>"#.into();
        }
        "returning" => {
            heading = "Welcome back";
            body = r#"<section class="entry-card" aria-label="Saved academics">
                <p>Unlock the records saved on this device without signing in again.</p>
                <a class="primary" href="/offline/unlock">Unlock saved academics</a>
                </section><section class="entry-card entry-secondary" aria-label="Official CUIMS sign-in">
                <h2 class="entry-label">Go to the university portal</h2><p>Official CUIMS sign-in is separate from your local workspace.</p>
                <a href="/portal/students">Open official CUIMS Students</a><a href="/portal/uims">Open official CUIMS UIMS</a>
                </section><nav class="entry-tools" aria-label="Offline tools"><a href="/screen/forecast">Use the offline attendance calculator</a></nav>"#.into();
        }
        "startup-unavailable" => {
            heading = "Workspace unavailable";
            body = r#"<section class="entry-card" aria-label="Device check">
                <p>The app couldn’t verify this device or its saved registration. No account has been opened or reset.</p>
                <a class="primary" href="/screen/retry-startup">Retry device check</a>
                </section><nav class="entry-tools" aria-label="Offline tools"><a href="/screen/forecast">Use the offline attendance calculator</a></nav>"#.into();
        }
        "login" => {
            heading = Route::Login.label();
            body = r#"<section class="entry-card portal-choices" aria-label="Official CUIMS sign-in">
                <p>Complete the CAPTCHA and submit manually on the official university page. This app doesn’t collect your sign-in details.</p>
                <a class="primary" href="/portal/students">Open CUIMS Students</a>
                <a href="/portal/uims">Open CUIMS UIMS</a>
                </section>"#.to_owned();
        }
        "offline-sections" => {
            heading = "Offline sections";
            body = String::from(
                r#"<p>Home, timetable, marks, results, messages, date sheet, leaves, notices, fees and hostel records are available only when a verified local account is open and its records have been loaded. Opening CUIMS alone does not unlock them.</p><a class="primary" href="/offline/unlock">Unlock saved academics on this device</a><a href="/screen/forecast">Try the offline attendance forecast</a><a href="/screen/scenario">Try an attendance what-if</a><a href="/screen/login">Back to login</a>"#,
            );
        }
        "preview-status" => {
            heading = "Build status";
            body = r#"<p>This isolated preview does not yet verify a live CUIMS session. A local record is not proof of a current session. It does not replace the installed app.</p>
                <a class="primary" href="/screen/login">Back to CUIMS login</a>"#.to_owned();
        }
        "portal-blocked" => {
            heading = "Portal page blocked";
            body = r#"<p>This page was not an approved secure CUIMS page. Nothing was imported from it.</p><a href="/screen/login">Choose an official CUIMS portal</a>"#.to_owned();
        }
        "portal-unavailable" => {
            heading = "Portal unavailable";
            body = r#"<p>The portal could not be displayed. No successful login or import was confirmed.</p><a href="/screen/login">Return to login and retry</a>"#.to_owned();
        }
        request if request == "scenario" || request.starts_with("scenario?") => {
            heading = "Attendance what-if";
            body = crate::scenario::fragment(request)?;
        }
        "forecast" => {
            heading = "Offline attendance forecast";
            body = forecast_form(None);
        }
        request if request.starts_with("forecast?") => {
            heading = "Offline attendance forecast";
            let input = forecast_fields(&request["forecast?".len()..]);
            let outcome = input.and_then(forecast_result);
            let caption = if outcome.is_some() { "Your estimate" } else { "Check your totals" };
            let outcome = outcome.unwrap_or_else(|| {
                "Enter whole-number totals and a target from 1 to 100%. Classes attended can’t exceed classes held.".to_owned()
            });
            let form = forecast_form(input);
            body = format!(r#"<output class="estimate-result" role="status"><span class="entry-label">{caption}</span>{outcome}</output>{form}"#);
        }
        _ => {
            (heading, body) = academic_pages::content(route, authorized?)?;
        }
    }
    if route == "login" {
        if authorized.is_some() {
            body.insert_str(0, r#"<section class="entry-card saved-choice" aria-label="Saved academics">
                <p>Your local workspace is unlocked.</p><a class="primary" href="/screen/home">Open saved academics</a></section>"#);
        }
        body.push_str(OFFLINE_TOOLS);
    }
    if route == "preview-status" {
        let message = match status {
            StoreStatus::Unchecked => "Local account not checked.",
            StoreStatus::NoLocalProfile => "No local profile is available.",
            StoreStatus::Locked => "The local account is locked.",
            StoreStatus::Unavailable => "Local storage could not be read.",
            StoreStatus::Ready if authorized.is_some() => {
                "Scoped offline records loaded; this is not proof of a current CUIMS session."
            }
            StoreStatus::Ready => "Local account data has not been loaded.",
        };
        body.push_str("<p role=\"status\">");
        body.push_str(message);
        body.push_str("</p>");
    }
    let theme = if authorized.is_some_and(|a| a.local.dark_theme == Some(false)) {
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
    let entry = matches!(
        route,
        "login" | "startup" | "returning" | "startup-unavailable"
            | "offline-sections" | "preview-status" | "portal-blocked" | "portal-unavailable"
    );
    let tools = matches!(route.split('?').next(), Some("forecast" | "scenario"));
    let surface = if entry {
        "entry-page"
    } else if tools {
        "tool-page"
    } else {
        ""
    };
    let header = if route == "login" {
        format!(r#"<header class="page-heading">{LOGIN_HERO}<h1>{heading}</h1></header>"#)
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
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; font-src https://cu-preview.invalid/assets/inter.ttf; style-src 'unsafe-inline'; base-uri 'none'; form-action https://cu-preview.invalid; object-src 'none'">
        <title>{heading}</title><style>{ui_css}{screen_css}</style></head><body>
        <main class="{motion} {frame} {surface}">{start}{header}{body}{end}{nav}</main></body></html>"#
    ))
}

fn forecast_fields(query: &str) -> Option<[u32; 3]> {
    if query.len() > 64 {
        return None;
    }
    let (mut attended, mut total, mut target) = (None, None, None);
    for part in query.split('&') {
        let (key, digits) = part.split_once('=')?;
        if !(1..=6).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let value: u32 = digits.parse().ok()?;
        let slot = match key {
            "attended" => &mut attended,
            "total" => &mut total,
            "target" => &mut target,
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    Some([attended?, total?, target?])
}

fn forecast_result([attended, total, target]: [u32; 3]) -> Option<String> {
    if total == 0 {
        return None;
    }
    let result = Attendance::new(attended, total)
        .ok()?
        .forecast(target.try_into().ok()?)
        .ok()?;
    let needed = match result.must_attend {
        Required::Classes(n) => {
            let noun = if n == 1 { "class" } else { "classes" };
            format!("Must attend {n} consecutive {noun} to reach this target.")
        }
        Required::Unreachable => "This target cannot be reached from these totals.".to_owned(),
    };
    let noun = if result.can_miss == 1 { "class" } else { "classes" };
    Some(format!("You can miss up to {} {noun}. {needed}", result.can_miss))
}

#[cfg(test)]
mod tests {
    use super::document;

    #[test]
    fn cold_start_shell_does_not_disclose_private_records_or_open_a_portal_implicitly() {
        let loading=document("startup").unwrap();
        let failed=document("startup-unavailable").unwrap();
        let returning=document("returning").unwrap();
        assert!(!loading.contains("href=\"/portal/"));assert!(!loading.contains("href=\"/offline/unlock"));
        assert!(!failed.contains("href=\"/portal/"));assert!(failed.contains("Retry device check"));
        assert!(returning.contains("href=\"/offline/unlock"));assert!(!returning.contains("href=\"/screen/home"));
        for doc in [loading,failed,returning] {assert!(!doc.contains("name=\"password"));assert!(!doc.contains("<script"));}
    }
    #[test]
    fn local_document_contains_only_explicit_portal_links() {
        let html = document("login").unwrap();
        assert!(html.contains("default-src 'none'"));
        assert!(html.contains("<h1>Login with CUIMS</h1>"));
        assert!(html.contains("CAPTCHA and submit manually"));
        assert!(html.contains(r#"href="/portal/students""#));
        assert!(html.contains(r#"href="/portal/uims""#));
        assert!(!html.contains("<script"));
        assert!(!html.contains("<form"));
    }

    #[test]
    fn real_forecast_form_uses_bounded_inputs_and_domain_calculation() {
        let html = document("forecast").unwrap();
        assert!(html.contains(r#"method="get" action="/screen/forecast""#));
        assert!(html.contains("Nothing is saved or changed in CUIMS."));
        let valid = document("forecast?attended=27&total=34&target=75").unwrap();
        assert!(valid.contains("miss up to 2 classes"));
        let deficit = document("forecast?attended=25&total=35&target=75").unwrap();
        assert!(deficit.contains("Must attend 5 consecutive"));
        let impossible = document("forecast?attended=25&total=35&target=100").unwrap();
        assert!(impossible.contains("cannot be reached"));
        for invalid in [
            "attended=1&attended=27&total=34&target=75",
            "attended=27&total=0&target=75",
            "attended=35&total=34&target=75",
            "attended=27&total=34&target=999999",
            "attended=%31&total=34&target=75",
            "attended=27&total=34&target=75&uid=7",
        ] {
            let invalid = document(&format!("forecast?{invalid}")).unwrap();
            assert!(invalid.contains("Enter whole-number totals"));
            assert!(!invalid.contains("You can miss"));
        }
    }

    #[test]
    fn unknown_and_unauthenticated_data_routes_fail_closed() {
        for route in ["", "home", "marks", "https://students.cuchd.in/", "<svg>"] {
            assert!(document(route).is_none(), "{route:?}");
        }
        assert!(document("preview-status")
            .unwrap()
            .contains("does not yet verify"));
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
                "preview-status",
                "offline-sections",
                "forecast",
                "portal-blocked",
                "portal-unavailable",
            ] {
                let page = document_with_store_status(path, Some(&a), status).unwrap();
                assert!(!page.contains("Never disclose"));
                assert!(!page.contains("/screen/home"));
            }
        }
        assert!(document_with_store_status("home", None, StoreStatus::Ready).is_none());
        assert!(!document("login").unwrap().contains("Open saved academics"));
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
    fn trusted_status_only_links_home_with_a_snapshot_and_routes_have_generic_errors() {
        let a = AccountScreens::default();
        assert!(document_with_account("login", Some(&a))
            .unwrap()
            .contains("Open saved academics"));
        let blocked = document("portal-blocked").unwrap();
        assert!(blocked.contains("Nothing was imported"));
        assert!(blocked.contains("Choose an official"));
        assert!(document("portal-unavailable")
            .unwrap()
            .contains("No successful login or import was confirmed"));
    }
}
