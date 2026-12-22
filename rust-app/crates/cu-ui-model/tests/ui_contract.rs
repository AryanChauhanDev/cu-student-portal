use cu_ui_model::*;
fn ui(s: SecuritySettings, signed_in: bool) -> Shell {
    let mut m = Shell::new();
    m.set_rooted(false);
    m.hydrate(s, signed_in);
    m
}
fn open() -> Shell {
    ui(
        SecuritySettings {
            setup_prompted: true,
            ..Default::default()
        },
        true,
    )
}
fn profile() -> Snapshot {
    Snapshot {
        display_name: Some("Private fixture".into()),
        mentor: Some("Mentor fixture".into()),
        cgpa: Some(9.31),
        uid: Some("LOCAL-TEST-ID".into()),
        ..Default::default()
    }
}
fn text(page: &Page) -> String {
    page.nodes
        .iter()
        .map(|n| n.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}
#[test]
fn starting_and_root_surfaces_do_not_display_data() {
    let mut s = Shell::new();
    let data = profile();
    assert_eq!(s.surface(), Surface::Loading);
    assert!(s.needs_secure_window());
    s.hydrate(SecuritySettings::default(), true);
    assert_eq!(s.surface(), Surface::Loading);
    s.set_rooted(true);
    assert_eq!(s.surface(), Surface::RootBlocked);
    assert!(!s.go(Route::Home));
    assert!(!s.unlock_verified());
    assert!(!text(&build_page(&s, &data)).contains("fixture"));
    assert!(build_page(&s, &data)
        .nodes
        .iter()
        .all(|n| n.route.is_none()));
}
#[test]
fn first_login_enables_only_official_flow() {
    let mut s = ui(SecuritySettings::default(), false);
    assert_eq!(s.surface(), Surface::Screen(Route::Login));
    assert!(!s.go(Route::AutoSync));
    assert!(!s.go(Route::Home));
    assert!(!s.signed_in_verified());
    assert!(s.go(Route::Sync));
    assert!(s.needs_secure_window());
    assert!(s.signed_in_verified());
    assert_eq!(s.surface(), Surface::PinSetup);
    assert!(!s.go(Route::Home));
    assert!(s.skip_setup_committed());
    assert_eq!(s.surface(), Surface::Screen(Route::Home));
}
#[test]
fn tab_order_and_more_menu_match() {
    let mut s = open();
    let p = build_page(&s, &profile());
    let tabs: Vec<_> = p
        .nodes
        .iter()
        .filter(|n| n.role == Role::Tab)
        .map(|n| (n.text.as_str(), n.selected))
        .collect();
    assert_eq!(
        tabs,
        [
            ("Marks", false),
            ("Home", true),
            ("TimeTable", false),
            ("Result", false)
        ]
    );
    s.go(Route::More);
    let p = build_page(&s, &profile());
    assert_eq!(
        p.nodes
            .iter()
            .filter(|n| n.role == Role::Nav)
            .map(|n| n.route.unwrap())
            .collect::<Vec<_>>(),
        MORE_ACTIONS
    );
    assert_eq!(s.back(), BackOutcome::Consumed);
    assert_eq!(s.back(), BackOutcome::ExitToAndroid);
}
#[test]
fn all_routes_roundtrip_invalid_rejected() {
    for r in [
        vec![
            Route::Login,
            Route::Home,
            Route::Timetable,
            Route::Marks,
            Route::Result,
            Route::Sync,
            Route::AutoSync,
            Route::Prediction,
            Route::Subjects,
            Route::Subject(91),
            Route::IdCard,
            Route::Settings,
            Route::More,
        ],
        Module::ALL.into_iter().map(Route::Module).collect(),
    ]
    .concat()
    {
        assert_eq!(Route::parse(&r.id()), Some(r));
    }
    for bad in [
        "subject:0",
        "subject:01",
        "subject:+1",
        "subject:-1",
        "subject:9223372036854775808",
        "module:other",
        " subject:1",
        "",
    ] {
        assert_eq!(Route::parse(bad), None);
    }
    let mut s = open();
    assert!(!s.go(Route::Subject(-1)));
}
#[test]
fn all_tiles_navigate_and_return_home() {
    for r in QUICK_ACTIONS {
        let mut s = open();
        assert!(s.go(r));
        assert_eq!(s.surface(), Surface::Screen(r));
        assert_eq!(s.back(), BackOutcome::Consumed);
        assert_eq!(s.surface(), Surface::Screen(Route::Home));
    }
}
#[test]
fn lock_timeout_boundary_and_clock_regression() {
    let sec = SecuritySettings {
        pin_enabled: true,
        lock_timeout_ms: 1000,
        ..Default::default()
    };
    let mut s = ui(sec, true);
    assert_eq!(s.surface(), Surface::Locked);
    assert!(!s.go(Route::Marks));
    assert!(s.unlock_verified());
    assert!(s.go(Route::Marks));
    s.on_background(50);
    s.on_background(420);
    s.on_foreground(1049);
    assert_eq!(s.surface(), Surface::Screen(Route::Marks));
    s.on_background(2000);
    s.on_foreground(3000);
    assert_eq!(s.surface(), Surface::Locked);
    assert!(s.needs_secure_window());
    assert!(s.unlock_verified());
    s.on_background(4000);
    s.on_foreground(3999);
    assert_eq!(s.surface(), Surface::Locked);
}
#[test]
fn settings_refresh_does_not_unlock_pin() {
    let sec = SecuritySettings {
        pin_enabled: true,
        ..Default::default()
    };
    let mut s = ui(sec, true);
    s.hydrate(sec, true);
    assert_eq!(s.surface(), Surface::Locked);
    s.unlock_verified();
    s.go(Route::Settings);
    s.hydrate(
        SecuritySettings {
            screenshot_block_all: true,
            ..sec
        },
        true,
    );
    assert_eq!(s.surface(), Surface::Screen(Route::Settings));
    assert!(s.needs_secure_window());
}
#[test]
fn logout_does_not_restore_private_routes() {
    let mut s = open();
    s.go(Route::IdCard);
    s.signed_out();
    assert!(s.needs_secure_window());
    assert!(!s.go(Route::IdCard));
    assert!(s.go(Route::Sync));
    assert_eq!(s.back(), BackOutcome::Consumed);
    assert_eq!(s.surface(), Surface::Screen(Route::Login));
}
#[test]
fn masked_cgpa_and_id_are_absent_from_semantics() {
    let mut s = open();
    let mut d = profile();
    d.cgpa_hidden = true;
    let p = build_page(&s, &d);
    assert!(!text(&p).contains("9.31"));
    assert!(text(&p).contains("CGPA: Hidden"));
    s.go(Route::IdCard);
    assert!(!text(&build_page(&s, &d)).contains("LOCAL-TEST-ID"));
    d.uid_revealed = true;
    assert!(text(&build_page(&s, &d)).contains("LOCAL-TEST-ID"));
    s.set_rooted(true);
    assert!(!text(&build_page(&s, &d)).contains("LOCAL-TEST-ID"));
}
#[test]
fn stale_or_nonexistent_module_rows_are_not_rendered() {
    let mut s = open();
    let mut d = profile();
    d.topic = Some((
        Route::Module(Module::Fees),
        vec![TopicRow {
            id: 1,
            title: "receipt fixture".into(),
            detail: None,
        }],
    ));
    s.go(Route::Module(Module::Notices));
    let p = build_page(&s, &d);
    assert!(text(&p).contains("Records unavailable"));
    assert!(!text(&p).contains("receipt fixture"));
    s.go(Route::Module(Module::Fees));
    assert!(text(&build_page(&s, &d)).contains("receipt fixture"));
    d.topic = Some((Route::Module(Module::Fees), vec![]));
    assert!(text(&build_page(&s, &d)).contains("No records"));
}
#[test]
fn unavailable_cgpa_is_not_an_observed_zero() {
    let s = open();
    let mut d = profile();
    for v in [None, Some(f64::NAN), Some(-1.), Some(11.)] {
        d.cgpa = v;
        assert!(text(&build_page(&s, &d)).contains("CGPA: Unavailable"));
    }
    d.cgpa = Some(0.);
    assert!(text(&build_page(&s, &d)).contains("CGPA: 0.00"));
}
#[test]
fn attendance_order_handles_none_and_u32_max() {
    let row = |id, name: &str, a, c| SubjectRow {
        id,
        name: name.into(),
        code: String::new(),
        attendance: a,
        credits: c,
    };
    let rows = vec![
        row(1, "A", None, Some(0)),
        row(2, "B", Some((u32::MAX, u32::MAX)), None),
        row(3, "C", Some((0, 2)), Some(2)),
        row(4, "D", Some((3, 2)), None),
    ];
    let ids = |sort| {
        sorted_subjects(&rows, sort)
            .into_iter()
            .map(|r| r.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(SubjectSort::LowestAttendance), [3, 2, 1, 4]);
    assert_eq!(ids(SubjectSort::Credits), [3, 1, 2, 4]);
    assert_eq!(ids(SubjectSort::Name), [1, 2, 3, 4]);
}
#[test]
fn day_roll_and_class_half_open_interval() {
    let day = |o, w| LocalDay {
        ordinal: o,
        weekday: Weekday::new(w).unwrap(),
    };
    let mut t = TimetableState::new(day(22, 3));
    assert!(t.is_today());
    assert!(t.highlighted(600, 660, 600));
    assert!(!t.highlighted(600, 660, 660));
    t.choose(Weekday::new(7).unwrap());
    t.update_day(day(22, 3));
    assert_eq!(t.selected().label(), "Sun");
    assert!(!t.highlighted(600, 660, 630));
    t.update_day(day(23, 4));
    assert_eq!(t.selected().label(), "Thu");
    assert!(Weekday::new(0).is_none());
    assert!(Weekday::new(8).is_none());
}
#[test]
fn stale_marks_selection_clears_on_refresh() {
    let mut s = MarksState::default();
    s.toggle(2);
    assert_eq!(s.expanded, Some(2));
    assert!(!s.select_point(2, &[1, 2]));
    assert!(s.select_point(2, &[1, 2, 3]));
    s.refresh(&[2, 3], &[3]);
    assert_eq!(s.expanded, Some(2));
    assert_eq!(s.point, None);
    s.toggle(2);
    assert_eq!(s.expanded, None);
}
#[test]
fn forecast_days_rejects_out_of_range() {
    let mut d = PredictionDays::default();
    assert_eq!(d.get(), 30);
    assert!(d.change(7));
    assert!(d.change(90));
    assert!(!d.change(91));
    assert!(!d.change(6));
    assert_eq!(d.get(), 90);
}
