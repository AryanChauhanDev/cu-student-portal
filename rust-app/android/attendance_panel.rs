//! Local documents for a native, two-step attendance import. No session identity,
//! URL, raw portal markup, storage I/O, or form controls belong in this module.
//! The host owns the native confirmation and rechecks account/page epoch on save.
use std::fmt::Write;

const MAX_CAPTURE_ROWS: usize = 4096;
type ReviewRow = (String, String, u32, u32); // title, optional course code, attended, held

fn valid_label(s: &str, max: usize, allow_empty: bool) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return allow_empty && s.is_empty();
    }
    if s.chars().count() > max || s.chars().any(|c|
        c.is_control() || matches!(c, '\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')) {
        return false;
    }
    // Identity labels do not belong in either course field. The adapter, which
    // holds the actual verified identity, must ALSO reject that exact UID in
    // either value before constructing a candidate. Do not pass the UID here.
    let words: Vec<_> = trimmed
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    !words.iter().any(|w| w.eq_ignore_ascii_case("uid"))
        && !words.windows(2).any(|w| {
            (w[0].eq_ignore_ascii_case("student") || w[0].eq_ignore_ascii_case("university"))
                && w[1].eq_ignore_ascii_case("id")
        })
}
/// Allows the host to reject the entire review instead of showing one set of
/// rows and allowing confirmation of another. Empty is valid but not saveable.
pub(crate) fn reviewable_rows(rows: &[ReviewRow]) -> bool {
    rows.len() <= MAX_CAPTURE_ROWS
        && rows.iter().all(|(title, code, attended, held)| {
            valid_label(title, 160, false) && valid_label(code, 64, true) && attended <= held
        })
}
/// Use the same capture validation on the native confirmation path.
pub(crate) fn reviewable_capture(rows: &[ReviewRow], withheld: usize) -> bool {
    bounded(rows.len(), withheld) && reviewable_rows(rows)
}
fn bounded(offered: usize, withheld: usize) -> bool {
    offered
        .checked_add(withheld)
        .is_some_and(|n| n <= MAX_CAPTURE_ROWS)
}
fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
}
fn document(title: &str, body: &str) -> String {
    // title and structural markup are constants in this module. The only
    // dynamic strings placed in body are escaped text nodes, never attributes.
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'none'; base-uri 'none'; form-action 'none'; object-src 'none'; connect-src 'none'">
<meta name="referrer" content="no-referrer"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title><style>
:root{{color-scheme:light dark;font:1rem/1.48 system-ui,sans-serif;background:#f6f1e7;color:#28211c;
    --surface:#fffaf1;--line:#d7cbbc;--muted:#62564d;--brand:#9e1733;--success:#176746;--warning:#795105;
    --review-fill:#fff5f0;--saved-fill:#f1f7ef;--partial-fill:#fff4dc}}
body{{margin:0}}main{{box-sizing:border-box;margin:0 auto;max-width:34rem;padding:clamp(.85rem,3.8vw,1.45rem);overflow-wrap:anywhere}}
h1,h2,h3{{line-height:1.2;margin:0}}h1{{font-size:clamp(1.7rem,6.6vw,2.4rem);letter-spacing:-.045em;margin:.15rem 0 .9rem}}
h2{{font-size:1.08rem;margin:1.3rem 0 .55rem}}h3{{font-size:1rem}}
.eyebrow,.state-label{{font-size:.7rem;letter-spacing:.11em;text-transform:uppercase;font-weight:750;color:var(--brand)}}
.summary,li{{box-sizing:border-box;border:1px solid var(--line);background:var(--surface);border-radius:.9rem}}
.summary{{padding:.8rem .95rem;border-inline-start:3px solid var(--brand)}}
.summary.review{{background:var(--review-fill);font-size:.9rem}}
.summary.saved{{border-inline-start-color:var(--success);background:var(--saved-fill)}}
.summary.partial,.summary.unknown{{border-inline-start-color:var(--warning);background:var(--partial-fill)}}
.summary.quiet{{border-inline-start-color:var(--muted)}}
.summary.saved .state-label,.summary.saved .receipt-count{{color:var(--success)}}
.summary.partial .state-label,.summary.partial .receipt-count,.withheld{{color:var(--warning)}}
.summary strong{{font-weight:720}}.summary p:first-child{{margin-top:0}}.summary p:last-child{{margin-bottom:0}}
.summary .withheld,.receipt-scope,.receipt-notes{{font-size:.84rem}}
.receipt-count{{margin:.36rem 0 .38rem;font-variant-numeric:tabular-nums;font-size:2.25rem;font-weight:760;line-height:1;letter-spacing:-.07em}}
.receipt-count small{{font-size:.97rem;letter-spacing:0;font-weight:650}}
.receipt-scope{{margin:.7rem 0 0;color:var(--muted)}}
.receipt-notes{{margin-top:.65rem;padding:0 .75rem;border-inline-start:1px solid var(--line)}}
.review-guide{{margin-top:.75rem;font-size:.875rem;line-height:1.43}}
.review-guide p{{margin:.35rem 0}}
.review-guide .privacy-note{{padding-inline-start:.65rem;border-inline-start:1px solid var(--line);font-size:.8rem;color:var(--muted)}}
ul{{display:grid;gap:.48rem;padding:0;margin:0;list-style:none}}
li{{display:grid;grid-template-columns:minmax(0,1fr) auto;align-items:center;gap:.25rem .75rem;padding:.85rem .95rem}}
.course-code,.metrics,.unavailable{{color:var(--muted);font-size:.835rem}}.metrics{{font-variant-numeric:tabular-nums}}
.percentage{{color:var(--brand);font-variant-numeric:tabular-nums;font-size:1.12rem;font-weight:750;white-space:nowrap;grid-row:1 / span 2;grid-column:2}}
li .unavailable{{grid-column:1 / -1}}
li p{{margin:.18rem 0 0}}p{{margin:.42rem 0}}
.visually-hidden{{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}}
@media(max-width:19rem){{li{{grid-template-columns:minmax(0,1fr)}}.percentage{{grid-column:1;grid-row:auto}}}}
@media(prefers-color-scheme:dark){{:root{{background:#000;color:#f8f5f6;--surface:#151315;--line:#3d363c;
    --muted:#c1b5bd;--brand:#ff99ae;--success:#83d4ac;--warning:#f7cd82;
    --review-fill:#1a1015;--saved-fill:#0e1914;--partial-fill:#1c1610}}}}
@media(prefers-reduced-motion:no-preference){{.summary{{animation:reveal 160ms cubic-bezier(.2,.7,.3,1) both}}
    @keyframes reveal{{from{{opacity:.86}}to{{opacity:1}}}}}}
@media(forced-colors:active){{.summary{{border-inline-start-width:4px}}}}
</style></head><body><main><p class="eyebrow">CUIMS · Attendance import</p><h1>{title}</h1>{body}</main></body></html>"#
    )
}
fn withheld_info(out: &mut String, n: usize) {
    if n > 0 {
        let _=write!(out,"<p class=\"withheld\">{n} {} withheld because the captured evidence was missing, invalid, or ambiguous.</p>",if n==1{"row was"}else{"rows were"});
    }
}
/// Only prevalidated captured course labels and counts. This is a preview,
/// not a commit receipt. A real zero held is not displayed as 0% attendance.
pub(crate) fn review_html(rows: &[(String, String, u32, u32)], withheld: usize) -> String {
    if !reviewable_capture(rows, withheld) {
        return document("Attendance review unavailable",
            "<p class=\"summary unknown\" role=\"status\">The review could not be validated. No save is confirmed.</p><p>Cancel this review and capture attendance again.</p>");
    }
    let mut out=String::from("<div class=\"summary review\" role=\"status\"><p><strong>Preview only. Nothing has been saved from this review.</strong></p>");
    let n = rows.len();
    let _ = write!(
        out,
        "<p>{n} {} available to review.</p>",
        if n == 1 { "row is" } else { "rows are" }
    );
    withheld_info(&mut out, withheld);
    out.push_str("</div>");
    if n == 0 {
        out.push_str("<p class=\"review-guide\">There are no verified class counts to save. Return to CUIMS to select the attendance table, or cancel.</p>");
    } else {
        out.push_str("<div class=\"review-guide\"><p><strong>Check the counts below.</strong> In the app toolbar, confirm a local save or cancel. University attendance stays unchanged.</p><p class=\"privacy-note\">The first time you save, this preview becomes linked to the student currently shown in CUIMS on this device. Records from other student accounts are never merged.</p></div><h2>Course attendance</h2><ul role=\"list\">");
        for (title, code, attended, held) in rows {
            out.push_str("<li><div><h3>");
            escape(&mut out, title);
            out.push_str("</h3>");
            if !code.is_empty() {
                out.push_str("<p class=\"course-code\">Course code: ");
                escape(&mut out, code);
                out.push_str("</p>");
            }
            let _ = write!(
                out,
                "<p class=\"metrics\">Attended: {attended}. Classes held: {held}.</p></div>"
            );
            if *held == 0 {
                out.push_str("<p class=\"unavailable\">No classes held; percentage unavailable.</p>");
            } else {
                let _ = write!(
                    out,
                    "<p class=\"percentage\"><span class=\"visually-hidden\">Attendance: </span>{:.1}%<span class=\"visually-hidden\">.</span></p>",
                    100.0 * f64::from(*attended) / f64::from(*held)
                );
            }
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    document("Review attendance", &out)
}
fn receipt_summary(state: &str, label: &str, saved: usize, offered: usize) -> String {
    format!(
        r#"<section class="summary {state}" role="status"><p class="state-label">{label}</p>
<p class="receipt-count" aria-hidden="true">{saved} <small>of {offered}</small></p>
<p>Confirmed local save: {saved} of {offered} reviewed rows.</p></section>"#
    )
}
/// Receipt counts are validated together; a contradictory tuple never yields a
/// success page. 'offered' counts reviewed rows, not withheld rows. Unknown,
/// stale, and storage failures never claim that zero rows were actually written.
pub(crate) fn outcome_html(kind: &str, saved: usize, offered: usize, withheld: usize) -> String {
    let unspecified = || {
        document("Save not confirmed",
        "<p class=\"summary unknown\" role=\"status\">No reliable save receipt is available. Check saved attendance before trying again.</p>")
    };
    if !bounded(offered, withheld) || saved > offered {
        return unspecified();
    }
    let (title,mut body)=match kind {
        "saved" if offered>0 && saved==offered && withheld==0=>("Attendance saved",receipt_summary("saved","Local receipt",saved,offered)),
        "partial" if offered>0 && (saved<offered || withheld>0) => ("Attendance import incomplete",receipt_summary("partial","Partial local receipt",saved,offered)),
        "cancelled" if saved==0=>("Attendance review cancelled",String::from("<p class=\"summary quiet\" role=\"status\">The review was cancelled before saving. No changes were requested.</p>")),
        "stale" if saved==0=>("Attendance review expired",String::from("<p class=\"summary unknown\" role=\"status\">The reviewed page or account is no longer current. No save is confirmed. Open attendance again for a fresh review.</p>")),
        "unavailable" if saved==0=>return unspecified(),
        _=>return unspecified(),
    };
    if matches!(kind, "saved" | "partial") {
        if saved < offered || withheld > 0 { body.push_str("<div class=\"receipt-notes\">"); }
        if saved < offered {
            let diff = offered - saved;
            let _ = write!(
                body,
                "<p>{diff} reviewed {} not confirmed saved.</p>",
                if diff == 1 { "row was" } else { "rows were" }
            );
        }
        withheld_info(&mut body, withheld);
        if saved < offered || withheld > 0 { body.push_str("</div>"); }
        body.push_str("<p class=\"receipt-scope\">This receipt is for the local device, not a change to CUIMS.</p>");
    }
    document(title, &body)
}
