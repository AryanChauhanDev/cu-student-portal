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
:root{{color-scheme:light dark;font:1rem/1.55 system-ui,sans-serif;background:#fff;color:#181818}}
body{{margin:0}}main{{box-sizing:border-box;margin:0 auto;max-width:43rem;padding:1.25rem;overflow-wrap:anywhere}}
h1,h2,h3{{line-height:1.25}}h1{{font-size:1.65rem}} h2{{font-size:1.2rem}} h3{{font-size:1.05rem;margin:.15rem 0}}
.summary{{padding:.8rem 1rem;border:2px solid currentColor;border-radius:.65rem}}
ul{{padding-inline-start:1.3rem}} li{{margin:1rem 0;border-bottom:1px solid #888;padding:0 0 .75rem}}
.metrics{{font-variant-numeric:tabular-nums}}p{{margin:.45rem 0}}.instructions{{margin-block:1rem}}
@media(prefers-color-scheme:dark){{:root{{background:#080808;color:#f5f5f5}}}}
</style></head><body><main><h1>{title}</h1>{body}</main></body></html>"#
    )
}
fn withheld_info(out: &mut String, n: usize) {
    if n > 0 {
        let _=write!(out,"<p>{n} {} withheld from this import because the captured evidence was missing, invalid, or ambiguous.</p>",if n==1{"row was"}else{"rows were"});
    }
}
/// Only prevalidated captured course labels and counts. This is a preview,
/// not a commit receipt. A real zero held is not displayed as 0% attendance.
pub(crate) fn review_html(rows: &[(String, String, u32, u32)], withheld: usize) -> String {
    if !reviewable_capture(rows, withheld) {
        return document("Attendance review unavailable",
            "<p role=\"status\">The review could not be validated. No save is confirmed.</p><p>Cancel this review and capture attendance again.</p>");
    }
    let mut out=String::from("<div class=\"summary\" role=\"status\"><p>Preview only. Nothing has been saved from this review.</p>");
    let n = rows.len();
    let _ = write!(
        out,
        "<p>{n} {} available to review.</p>",
        if n == 1 { "row is" } else { "rows are" }
    );
    withheld_info(&mut out, withheld);
    out.push_str("</div>");
    if n == 0 {
        out.push_str("<p class=\"instructions\">There are no verified class counts to save. Return to CUIMS to select the attendance table, or cancel.</p>");
    } else {
        out.push_str("<p class=\"instructions\">Check the counts below. The first time you save, this preview becomes linked to the student currently shown in CUIMS on this device. Records from other student accounts are never merged. Use the app toolbar to confirm a local save or cancel. This does not change university attendance.</p><h2>Course attendance</h2><ul>");
        for (title, code, attended, held) in rows {
            out.push_str("<li><h3>");
            escape(&mut out, title);
            out.push_str("</h3>");
            if !code.is_empty() {
                out.push_str("<p>Course code: ");
                escape(&mut out, code);
                out.push_str("</p>");
            }
            let _ = write!(
                out,
                "<p class=\"metrics\">Attended: {attended}. Classes held: {held}.</p>"
            );
            if *held == 0 {
                out.push_str("<p>No classes held; percentage unavailable.</p>");
            } else {
                let _ = write!(
                    out,
                    "<p>Attendance: {:.1}%.</p>",
                    100.0 * f64::from(*attended) / f64::from(*held)
                );
            }
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    document("Review attendance", &out)
}
/// Receipt counts are validated together; a contradictory tuple never yields a
/// success page. 'offered' counts reviewed rows, not withheld rows. Unknown,
/// stale, and storage failures never claim that zero rows were actually written.
pub(crate) fn outcome_html(kind: &str, saved: usize, offered: usize, withheld: usize) -> String {
    let unspecified = || {
        document("Save not confirmed",
        "<p role=\"status\">No reliable save receipt is available. Check saved attendance before trying again.</p>")
    };
    if !bounded(offered, withheld) || saved > offered {
        return unspecified();
    }
    let (title,mut body)=match kind {
        "saved" if offered>0 && saved==offered && withheld==0=>("Attendance saved",format!("<p class=\"summary\" role=\"status\">Confirmed local save: {saved} of {offered} reviewed rows.</p>")),
        "partial" if offered>0 && (saved<offered || withheld>0) => ("Attendance import incomplete",format!("<p class=\"summary\" role=\"status\">Confirmed local save: {saved} of {offered} reviewed rows.</p>")),
        "cancelled" if saved==0=>("Attendance review cancelled",String::from("<p role=\"status\">The review was cancelled before saving. No changes were requested.</p>")),
        "stale" if saved==0=>("Attendance review expired",String::from("<p role=\"status\">The reviewed page or account is no longer current. No save is confirmed. Open attendance again for a fresh review.</p>")),
        "unavailable" if saved==0=>return unspecified(),
        _=>return unspecified(),
    };
    if matches!(kind, "saved" | "partial") {
        if saved < offered {
            let diff = offered - saved;
            let _ = write!(
                body,
                "<p>{diff} reviewed {} not confirmed saved.</p>",
                if diff == 1 { "row was" } else { "rows were" }
            );
        }
        withheld_info(&mut body, withheld);
        body.push_str("<p>This receipt is for the local device, not a change to CUIMS.</p>");
    }
    document(title, &body)
}
