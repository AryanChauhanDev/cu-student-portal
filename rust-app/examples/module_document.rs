//! Synthetic-only fixture for Secondary Pages UI tests. No device, DB, or network.
use cu_portal::{academics, civil_day, course_targets, scenario};
use cu_ui_model::{AccountScreens, Module, ModuleEntry, StoreStatus};
#[path = "../android/render.rs"]
mod render;

fn fixture_row(m: Module, title: &str, body: &str, date: &str, status: &str) -> ModuleEntry {
    ModuleEntry {
        module: m,
        title: title.into(),
        body: body.into(),
        date: date.into(),
        status: status.into(),
        amount_paise: None,
        paid_paise: None,
        recorded_due_paise: None,
        current_fee_snapshot: None,
    }
}

fn main() {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() != 3
        || !matches!(
            a[0].as_str(),
            "filled" | "empty" | "unavailable" | "partial-fees" | "invalid-date" | "locked" | "read-only" | "reveal-uid"
        )
        || !matches!(a[1].as_str(), "dark" | "light")
        || !(Module::ALL.iter().any(|m| m.id() == a[2])
            || matches!(a[2].as_str(), "more" | "settings" | "idcard"))
    {
        std::process::exit(2);
    }
    let mut tuition = fixture_row(
        Module::Fees,
        "Sample tuition assessment",
        "University account example · Term 2",
        "2026-01-20",
        "Partial",
    );
    tuition.amount_paise = Some(1_285_000);
    tuition.paid_paise = Some(1_100_000);
    tuition.recorded_due_paise = Some(185_000);
    tuition.current_fee_snapshot = Some(4);
    if a[0] == "partial-fees" {
        tuition.amount_paise = None;
        tuition.paid_paise = None;
        tuition.status = "Due amount only".into();
        tuition.current_fee_snapshot = None;
    }
    let mut fees: Vec<_> = vec![tuition];
    if a[0] != "partial-fees" {
        let mut activity_fee = fixture_row(
            Module::Fees,
            "Sample activity fee",
            "Illustrative completed payment",
            "2026-01-16",
            "Paid",
        );
        activity_fee.amount_paise = Some(72_000);
        activity_fee.paid_paise = Some(72_000);
        activity_fee.recorded_due_paise = Some(0);
        activity_fee.current_fee_snapshot = Some(4);
        fees.push(activity_fee);
    }
    let mut modules = vec![
        fixture_row(
            Module::Messages, "Lab group briefing",
            "The sample lab group meets in Room 3 after the first lecture.",
            "2026-01-24", "",
        ),
        fixture_row(
            Module::Messages, "Project sign-up",
            "Fixture note: choose a topic before joining a lab group.",
            "2026-01-22", "",
        ),
        fixture_row(
            Module::DateSheet, "Information design",
            "Room L-12 · Seat 14\nReport 15 minutes early.",
            "2026-01-25", "",
        ),
        fixture_row(
            Module::DateSheet, "Applied mathematics",
            "Room L-08 · Seat 26",
            "2026-01-27", "",
        ),
        fixture_row(
            Module::Leaves, "Local travel request",
            "Application from the sample workspace.",
            "2026-01-24", "Pending",
        ),
        fixture_row(
            Module::Leaves, "Prior leave request",
            "An approved example for comparison.",
            "2026-01-16", "Approved",
        ),
        fixture_row(
            Module::Notices, "Library desk hours",
            "Sample notice: the reading room is open 9:00 AM – 6:00 PM.",
            "2026-01-24", "",
        ),
        fixture_row(
            Module::Notices, "Workshop materials",
            "The synthetic design workshop uses paper and pencils.",
            "2026-01-21", "",
        ),
        fixture_row(
            Module::Hostel, "Mess schedule",
            "Breakfast · 7:30 AM – 9:00 AM\nDinner · 7:00 PM – 9:00 PM",
            "", "",
        ),
        fixture_row(
            Module::Hostel, "Sample residence desk",
            "The fictional residence desk is in Block C.",
            "", "",
        ),
    ];
    modules.extend(fees);
    if a[0] == "invalid-date" {
        let row = modules
            .iter_mut()
            .find(|row| row.module == Module::DateSheet)
            .expect("synthetic exam fixture");
        row.date = "Date not published".into();
    }
    let mut account = AccountScreens {
        modules: match a[0].as_str() {
            "empty" => Some(Vec::new()),
            "unavailable" => None,
            _ => Some(modules),
        },
        display_name: Some("Sample Student".into()),
        course: Some("Design & Technology".into()),
        mentor: Some("Sample Mentor".into()),
        ..Default::default()
    };
    account.local.section = Some("SECTION A".into());
    account.local.today_epoch_day = civil_day::epoch_day("2026-01-24");
    account.local.dark_theme = Some(a[1] == "dark");
    account.local.target = Some(75);
    if a[0] != "read-only" {
        let native = &mut account.local.native;
        native.editors = true;
        native.profile = true;
        native.preferences = true;
        native.photo = true;
        native.uid = true;
        native.backup = true;
        native.privacy = true;
        native.logout = true;
        native.sync_tools = true;
    }
    if matches!(a[0].as_str(), "read-only" | "reveal-uid") {
        account.local.revealed_uid = Some("SYNTHETIC-PRIVATE-UID".into());
    }
    if a[0] != "empty" {
        account
            .local
            .manual_ids
            .push(("messages".into(), 43, "Project sign-up".into()));
    }
    let status = if a[0] == "locked" {
        StoreStatus::Locked
    } else {
        StoreStatus::Ready
    };
    let Some(html) = render::document_with_store_status(&a[2], Some(&account), status) else {
        std::process::exit(3);
    };
    print!("{html}");
}
