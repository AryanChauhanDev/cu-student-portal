//! Offline, synthetic-only document fixture for browser verification (not packaged).
#[path = "../android/attendance_panel.rs"]
mod panel;
fn main() {
    let mut args = std::env::args().skip(1);
    let fixture = args.next().unwrap_or_default();
    if args.next().is_some() {
        std::process::exit(2)
    }
    let page = match fixture.as_str() {
        "review" => panel::review_html(
            &[
                (
                    "Synthetic Math <Lab> & Systems".into(),
                    "EX-101".into(),
                    2,
                    3,
                ),
                ("Synthetic Seminar".into(), String::new(), 0, 0),
            ],
            1,
        ),
        "empty" => panel::review_html(&[], 3),
        "saved" => panel::outcome_html("saved", 2, 2, 0),
        "partial" => panel::outcome_html("partial", 1, 2, 1),
        "stale" | "cancelled" | "unavailable" => panel::outcome_html(&fixture, 0, 2, 1),
        _ => std::process::exit(2),
    };
    print!("{page}");
}
