//! Synthetic-only renderer contract for native confirmation and receipt screens.
#[path = "../android/attendance_panel.rs"]
mod panel;
use panel::*;

fn row(title: &str, code: &str, attended: u32, held: u32) -> (String, String, u32, u32) {
    (title.into(), code.into(), attended, held)
}
fn closed_document(html: &str) {
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.ends_with("</html>"));
    for required in [
        "<html lang=\"en\">",
        "Content-Security-Policy",
        "default-src 'none'",
        "script-src 'none'",
        "form-action 'none'",
        "connect-src 'none'",
        "<main>",
        "<h1>",
        "role=\"status\"",
    ] {
        assert!(html.contains(required), "{required}");
    }
    for absent in [
        "<form", "<button", "<input", "<a ", "<script", "<iframe", "<img", "href=", "src=",
    ] {
        assert!(!html.contains(absent), "{absent}");
    }
}
#[test]
fn pending_withheld_and_real_zero_are_distinct() {
    let html = review_html(
        &[
            row("Geometry", "EX-1", 0, 0),
            row("History", "", 0, 2),
            row("Economics", "EX-3", 2, 3),
        ],
        1,
    );
    closed_document(&html);
    for s in [
        "Preview only",
        "3 rows are available",
        "1 row was withheld",
        "No classes held; percentage unavailable.",
        "Attendance: </span>0.0%",
        "Attendance: </span>66.7%",
        "Attended: 2. Classes held: 3.",
    ] {
        assert!(html.contains(s), "{s}");
    }
    assert_eq!(html.matches("Course code:").count(), 2);
    assert!(!html.contains("Confirmed local save:"));
}
#[test]
fn course_text_is_text_not_markup_or_an_attribute() {
    let html = review_html(
        &[row("Math <Lab> & Science", "Quoted \"paper\" 'A'", 1, 1)],
        0,
    );
    closed_document(&html);
    assert!(html.contains("Math &lt;Lab&gt; &amp; Science"));
    assert!(html.contains("Quoted &quot;paper&quot; &#39;A&#39;"));
    assert!(!html.contains("<Lab>"));
}
#[test]
fn unusable_input_withholds_whole_sheet_and_does_not_leak_labels() {
    for invalid in [
        row("   ", "", 0, 1),
        row("Bad counts", "EX-2", 2, 1),
        row("Student UID: SyntheticIdentifier", "", 0, 1),
        row("Nonprintable", "EX\n2", 1, 2),
        row("Contaminated\u{202e}text", "", 0, 1),
        row(&"a".repeat(161), "", 0, 1),
    ] {
        let input = [row("Do not render me", "EX-1", 0, 1), invalid];
        assert!(!reviewable_rows(&input));
        let html = review_html(&input, 0);
        assert!(html.contains("review unavailable"));
        assert!(!html.contains("Do not render me"));
        assert!(!html.contains("SyntheticIdentifier"));
        assert!(!html.contains("<li>"));
    }
    assert!(!reviewable_capture(
        &[row("Geometry", "", 1, 1)],
        usize::MAX
    ));
    assert!(!reviewable_capture(
        &vec![row("Geometry", "", 1, 1); 4097],
        0
    ));
}
#[test]
fn no_verified_rows_offers_no_confirmation_instruction() {
    let page = review_html(&[], 2);
    closed_document(&page);
    assert!(page.contains("0 rows are available"));
    assert!(page.contains("2 rows were withheld"));
    assert!(page.contains("no verified class counts to save"));
    assert!(!page.contains("confirm a local save"));
}
#[test]
fn full_save_requires_confirmed_nonempty_row_count_without_withheld() {
    let page = outcome_html("saved", 2, 2, 0);
    closed_document(&page);
    assert!(page.contains("Attendance saved"));
    assert!(page.contains("Confirmed local save: 2 of 2 reviewed rows."));
    assert!(page.contains("class=\"receipt-count\" aria-hidden=\"true\""));
    for (kind, s, o, w) in [
        ("saved", 0, 0, 0),
        ("saved", 1, 2, 0),
        ("saved", 2, 2, 1),
        ("partial", 2, 2, 0),
        ("partial", 3, 2, 0),
        ("cancelled", 1, 2, 0),
        ("stale", 1, 1, 0),
        ("saved", 1, usize::MAX, 2),
    ] {
        let page = outcome_html(kind, s, o, w);
        assert!(page.contains("Save not confirmed"));
        assert!(!page.contains("Confirmed local save:"));
    }
}
#[test]
fn partial_separates_unconfirmed_offers_from_withheld_candidates() {
    let p = outcome_html("partial", 1, 3, 4);
    closed_document(&p);
    assert!(p.contains("1 of 3 reviewed rows"));
    assert!(p.contains("2 reviewed rows were not confirmed saved."));
    assert!(p.contains("4 rows were withheld"));
    assert!(outcome_html("partial", 0, 2, 0).contains("0 of 2 reviewed rows"));
    let all_offered_saved = outcome_html("partial", 1, 1, 2);
    assert!(all_offered_saved.contains("Attendance import incomplete"));
    assert!(!all_offered_saved.contains("not confirmed saved."));
    assert!(all_offered_saved.contains("2 rows were withheld"));
}
#[test]
fn failure_and_cancellation_never_become_save_receipts() {
    for (kind, text) in [
        ("cancelled", "cancelled before saving"),
        ("unavailable", "No reliable save receipt"),
        ("stale", "no longer current"),
    ] {
        let p = outcome_html(kind, 0, 1, 0);
        closed_document(&p);
        assert!(p.contains(text));
        assert!(!p.contains("Confirmed local save:"));
    }
    assert!(!outcome_html("SyntheticPersonalLabel", 0, 0, 0).contains("SyntheticPersonalLabel"));
}

#[test]
fn first_save_explains_device_account_binding_before_confirmation() {
    let page = review_html(&[row("Geometry", "EX-1", 1, 2)], 0);
    assert!(page.contains("Preview only. Nothing has been saved from this review."));
    assert!(!page.contains("class=\"receipt-count\""));
    assert!(page.contains("The first time you save, this preview becomes linked to the student currently shown in CUIMS on this device."));
    assert!(page.contains("Records from other student accounts are never merged."));
}
