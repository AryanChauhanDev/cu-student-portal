//! Rust-authored prototype markup. No JavaScript, no live student records, and
//! no claim that entering or leaving the official pane changed login status.

use crate::academics::{Attendance, Required};
use cu_ui_model::{AccountScreens, Route, StoreStatus};
#[path = "academic_pages.rs"]
mod academic_pages;

const FORECAST_FORM: &str = r#"<p>Enter your own totals for a one-time estimate. Nothing is saved or changed in CUIMS.</p>
    <form method="get" action="/screen/forecast">
    <label for="attended">Classes attended</label><input id="attended" name="attended" type="number" min="0" max="999999" step="1" required>
    <label for="total">Classes held</label><input id="total" name="total" type="number" min="1" max="999999" step="1" required>
    <label for="target">Attendance target (%)</label><input id="target" name="target" type="number" min="1" max="100" step="1" required>
    <button type="submit">Calculate</button></form>
    <a href="/screen/scenario">Try an attendance what-if</a>
    <a href="/screen/login">Back to CUIMS login</a>"#;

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
            heading="Opening CU Student Portal";
            body=r#"<p role="status" aria-live="polite">Checking this device’s private workspace. No student records have been opened.</p>"#.into();
        }
        "returning" => {
            heading="Welcome back";
            body=r#"<p>Unlock this device’s saved workspace to see your academics. Your CUIMS session is separate; the university may ask you to sign in again.</p><a class="primary" href="/offline/unlock">Unlock saved academics</a><a href="/portal/students">Open official CUIMS Students</a><a href="/portal/uims">Open official CUIMS UIMS</a><a href="/screen/forecast">Use the offline attendance calculator</a>"#.into();
        }
        "startup-unavailable" => {
            heading="Workspace unavailable";
            body=r#"<p>The app couldn’t verify this device or its saved registration. No account has been opened or reset.</p><a class="primary" href="/screen/retry-startup">Retry device check</a><a href="/screen/forecast">Use the offline attendance calculator</a>"#.into();
        }
        "login" => {
            heading = Route::Login.label();
            body = r#"<section class="login-intro"><span class="monogram" aria-hidden="true">CU</span><h2>CU Student Portal</h2><p>Attendance, timetable, marks and results on this device.</p></section><p>Open the official site to sign in. Complete CAPTCHA and submit manually there.</p>
                <a class="primary" href="/portal/students">Open CUIMS Students</a>
                <a href="/portal/uims">Open CUIMS UIMS</a>
                <a href="/screen/forecast">Offline attendance forecast</a>
                <a href="/screen/offline-sections">About offline sections</a>
                <a href="/screen/preview-status">Build status</a>"#.to_owned();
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
            body=r#"<p>This page was not an approved secure CUIMS page. Nothing was imported from it.</p><a href="/screen/login">Choose an official CUIMS portal</a>"#.to_owned();
        }
        "portal-unavailable" => {
            heading = "Portal unavailable";
            body=r#"<p>The portal could not be displayed. No successful login or import was confirmed.</p><a href="/screen/login">Return to login and retry</a>"#.to_owned();
        }
        request if request == "scenario" || request.starts_with("scenario?") => {
            heading = "Attendance what-if";
            body = crate::scenario::fragment(request)?;
        }
        "forecast" => {
            heading = "Offline attendance forecast";
            body = FORECAST_FORM.to_owned();
        }
        request if request.starts_with("forecast?") => {
            heading = "Offline attendance forecast";
            let outcome = forecast_result(&request["forecast?".len()..]).unwrap_or_else(|| {
                "Enter whole-number totals and a target from 1 to 100%.".to_owned()
            });
            body = format!(r#"<output role="status">{outcome}</output>{FORECAST_FORM}"#);
        }
        _ => {
            (heading, body) = academic_pages::content(route, authorized?)?;
        }
    }
    if route == "login" && authorized.is_some() {
        body.push_str(r#"<a class="primary" href="/screen/home">Open saved academics</a>"#);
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
    Some(format!(
        r#"<!doctype html><html lang="en" data-theme="{theme}"><head><meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; font-src https://cu-preview.invalid/assets/inter.ttf; style-src 'unsafe-inline'; base-uri 'none'; form-action https://cu-preview.invalid; object-src 'none'">
        <title>{heading}</title><style>
        @font-face {{font-family:Inter;src:url('https://cu-preview.invalid/assets/inter.ttf') format('truetype');font-display:swap}}
        :root {{ color-scheme:dark; font: 1rem/1.48 Inter,system-ui,sans-serif; background:#000; color:#f4f4f4 }}
        main {{ box-sizing:border-box; max-width:40rem; margin:auto; padding:1.4rem }}
        .avatar {{ display:inline-grid;place-items:center;width:3.5rem;height:3.5rem;border-radius:50%;background:#a1001b;color:white;font-size:1.4rem;object-fit:cover }}
        nav[aria-label="Quick access"] {{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:.25rem}}
        nav[aria-label="Quick access"] a {{font-size:.77rem;text-align:center;padding:.6rem .15rem;overflow-wrap:anywhere}}
        nav[aria-label="Academic pages"] {{ display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:.25rem }}
        nav[aria-label="Academic pages"] a {{text-align:center;padding:.55rem .1rem}}
        .pair {{display:grid;grid-template-columns:repeat(auto-fit,minmax(9rem,1fr));gap:.75rem}}
        h1 {{ font-size:1.7rem; line-height:1.2 }}
        .kicker {{ color:#d4d4d4; font-size:.83rem; letter-spacing:.08em }}
        p {{ max-width:48ch; overflow-wrap:anywhere }}
        article,details {{ border:1px solid #444; border-radius:.8rem; padding:.8rem 1rem; margin:.75rem 0; overflow-wrap:anywhere }}
        summary {{ cursor:pointer; font-weight:650; min-height:2rem }}
        .days {{ display:flex; flex-wrap:wrap; gap:.3rem }} .days a {{ margin:.15rem 0 }}
        nav a[aria-current="page"] {{ border-width:2px; border-color:#b7ddd5 }}
        /* Unsupported WebViews keep the native disclosure without any clipped content.
           Animate only the contents, never the always-focusable summary. */
        @supports selector(details::details-content) and (interpolate-size:allow-keywords) and (transition-behavior:allow-discrete) {{
            @media (prefers-reduced-motion:no-preference) {{
                .assessment-entry {{ interpolate-size:allow-keywords }}
                .assessment-entry::details-content {{ block-size:0;overflow:clip;transition:block-size 180ms ease-in-out,content-visibility 180ms allow-discrete }}
                .assessment-entry[open]::details-content {{ block-size:auto }}
            }}
        }}
        @media(prefers-reduced-motion:reduce) {{ * {{ scroll-behavior:auto }} }}
        a {{ display:block; margin:.7rem 0; min-height:1.6rem; color:#fafafa; background:#222;
             border:1px solid #444; border-radius:.65rem; padding:.7rem .9rem; text-decoration:none }}
        a.primary {{ background:#235651; border-color:#55817d }}
        label {{ display:block; margin-top:.75rem }}
        input,button {{ display:block; width:100%; box-sizing:border-box; min-height:2.7rem; padding:.5rem .6rem;
                        margin:.15rem 0 .7rem; color:#fafafa; background:#222; border:1px solid #666; border-radius:.4rem; font:inherit }}
        button {{ background:#235651; cursor:pointer }}
        output {{ display:block; padding:.8rem; border:1px solid #55817d; border-radius:.4rem }}
        a:focus-visible,input:focus-visible,button:focus-visible {{ outline:3px solid #cce6f1; outline-offset:2px }}
        :root[data-theme="light"] {{color-scheme:light;background:#f6f1e7;color:#1c2228}}
        :root[data-theme="light"] .kicker {{color:#505b54}}
        :root[data-theme="light"] nav:not([aria-label="Quick access"]) a {{background:#fffcf4;color:#1c2228}}
        .marks-strip {{padding-left:1.25rem}} .marks-strip li::marker {{color:#aaa}}
        .marks-strip .present::marker {{color:#43aa69}} .marks-strip .absent::marker {{color:#ed586b}} .marks-strip .cancelled::marker {{color:#e9b443}}
        nav[aria-label="Quick access"] a:nth-child(1) {{background:#152e5c}}
        nav[aria-label="Quick access"] a:nth-child(2) {{background:#594600}}
        nav[aria-label="Quick access"] a:nth-child(3) {{background:#691e28}}
        nav[aria-label="Quick access"] a:nth-child(4) {{background:#482353}}
        nav[aria-label="Quick access"] a:nth-child(5) {{background:#345c76}}
        nav[aria-label="Quick access"] a:nth-child(6) {{background:#154337}}
        nav[aria-label="Quick access"] a:nth-child(7) {{background:#172b43}}
        nav[aria-label="Quick access"] a:nth-child(8) {{background:#78411b}}
        nav[aria-label="Home options"] {{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:.25rem}}
        nav[aria-label="Home options"] a {{padding:.45rem .15rem;margin:.18rem 0;text-align:center;font-size:.85rem}}
        nav[aria-label="Choose weekday"] {{display:flex;flex-wrap:nowrap;overflow-x:auto;gap:.2rem}}
        nav[aria-label="Choose weekday"] a {{min-width:2.8rem;flex:1 0 auto;padding:.5rem .14rem;font-size:.8rem;text-align:center}}
        .schedule-card p {{display:inline-block;margin:.12rem .65rem .12rem 0;font-size:.83rem}}
        .axis-label {{fill:#e9e9e9;font:6px Inter,system-ui,sans-serif;pointer-events:none}}
        .radar {{width:min(100%,18.5rem);background:#151515;border-radius:.8rem}}
        .radar-control {{display:grid;grid-template-columns:minmax(0,1fr);width:min(100%,18.5rem);margin:auto}}
        .radar-control svg.radar {{grid-area:1/1;width:100%;height:auto;display:block}}
        input.radar-pick {{grid-area:1/1;align-self:start;justify-self:start;position:relative;z-index:1;
            width:1.5rem;min-height:0;height:1.5rem;margin:calc(var(--y) - .75rem) 0 0 calc(var(--x) - .75rem);
            padding:0;appearance:none;border:0;background:transparent;border-radius:50%;cursor:pointer}}
        input.radar-pick:checked {{box-shadow:inset 0 0 0 2px #df6977}}
        output.radar-selection {{grid-area:2/1;display:none;overflow-wrap:anywhere;max-width:100%;color:inherit}}
        input.radar-pick:checked + .radar-selection {{display:block}}
        @keyframes cu-enter {{from {{transform:translateY(4px);opacity:.85}} to {{transform:none;opacity:1}}}}
        @keyframes cu-radar-enter {{from {{transform:scale(.96);opacity:.7}} to {{transform:scale(1);opacity:1}}}}
        @media(prefers-reduced-motion:no-preference) {{
            .primary-screen h1,.primary-screen .identity-header,.primary-screen .schedule-card,.primary-screen .term,.primary-screen .assessment-entry {{animation:cu-enter 160ms ease-out}}
            .primary-screen .radar-control {{animation:cu-radar-enter 200ms ease-out}}
        }}
        .radar-index {{font-size:.87rem}} .grade-head {{display:flex;align-items:center;justify-content:space-between;gap:1rem}}
        .grade-pill {{padding:.05rem .38rem;background:#722437;border-radius:.35rem;color:white}} .grade-card p {{display:inline-block;margin:.05rem .65rem .05rem 0;font-size:.85rem}}
        .login-intro {{text-align:center;margin:1rem auto}} .login-intro p {{margin-inline:auto}}
        .monogram {{display:inline-grid;place-items:center;width:3.3rem;height:3.3rem;background:#ac1032;color:#fff;border-radius:1rem;font-weight:800;font-size:1.35rem}}
        main {{max-width:42rem}} h1,h2,h3,p {{margin-block:.38rem}} h2 {{font-size:1.13rem}}
        .identity-header {{display:flex;align-items:center;gap:.7rem}} .identity-header p {{font-size:.82rem}}
        .identity-strip,.cumulative {{padding:.65rem .85rem;margin:.4rem 0 .7rem;background:#151515;border-radius:.85rem}}
        .identity-strip p {{display:inline-block;font-size:.85rem;margin-right:.95rem}}
        .subject-card,.term,article {{background:#151515;border:1px solid #303030;border-radius:.88rem}}
        .subject-card>summary {{display:flex;align-items:center;gap:.65rem;min-height:3.5rem}} .subject-text {{flex:1}}
        .subject-text small {{display:block;font-size:.75rem;color:#cfcece}}
        .subject-text .forecast-badge {{display:table;background:#18362d;color:#a4d8bf;padding:.05rem .35rem;border-radius:.4rem}}
        .ring {{--tone:#3a9c75;flex:0 0 2.85rem;height:2.85rem;background:conic-gradient(var(--tone) var(--fill),#303030 0);display:grid;place-items:center;border-radius:50%;}}
        .ring.low {{--tone:#c48032}} .ring.unknown {{--tone:#888}} .ring b {{background:#151515;color:#fcfcfc;border-radius:50%;width:2.35rem;height:2.35rem;display:grid;place-items:center;font-size:.82rem}}
        .evidence-dots {{display:grid;gap:3px}} .evidence-dots i {{width:5px;height:5px;border-radius:50%;background:#777}}
        .evidence-dots .present {{background:#42a36e}} .evidence-dots .absent {{background:#d64f62}} .evidence-dots .cancelled {{background:#dfb539}}
        .term>summary h2 {{display:inline-block}} .radar {{max-width:100%;height:auto;display:block;margin:auto}}
        nav[aria-label="Academic pages"] {{position:sticky;bottom:0;background:#101010;padding:.15rem .15rem env(safe-area-inset-bottom,0);z-index:1}}
        main.academic-frame {{height:100vh;height:100dvh;display:flex;flex-direction:column;padding-top:0;padding-bottom:0}}
        .academic-scroll {{min-height:0;overflow-y:auto;flex:1 1 auto;padding:.8rem .08rem;overscroll-behavior:contain}}
        .academic-frame>nav[aria-label="Academic pages"] {{position:static;flex:0 0 auto}}
        @media(max-height:350px) {{nav[aria-label="Academic pages"] {{position:static}}}}
        :root[data-theme="light"] .identity-strip,:root[data-theme="light"] .cumulative,:root[data-theme="light"] .term,:root[data-theme="light"] .subject-card,:root[data-theme="light"] article {{background:#fffcf4;color:#1c2228}}
        :root[data-theme="light"] .subject-text small {{color:#48544e}} :root[data-theme="light"] .subject-text .forecast-badge {{background:#d8eee0;color:#133f26}}
        </style></head><body><main class="{motion} {frame}">{start}<p class="kicker">CU PORTAL · RUST PREVIEW</p>
        <h1>{heading}</h1>{body}{end}{nav}</main></body></html>"#
    ))
}

fn forecast_result(query: &str) -> Option<String> {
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
    let total = total?;
    if total == 0 {
        return None;
    }
    let result = Attendance::new(attended?, total)
        .ok()?
        .forecast(target?.try_into().ok()?)
        .ok()?;
    let needed = match result.must_attend {
        Required::Classes(n) => {
            format!("Must attend {n} consecutive classes to reach this target.")
        }
        Required::Unreachable => "This target cannot be reached from these totals.".to_owned(),
    };
    Some(format!(
        "You can miss up to {} classes. {needed}",
        result.can_miss
    ))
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
