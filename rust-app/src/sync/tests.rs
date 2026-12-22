use super::*;

fn scope(n: u8) -> StudentScope {
    StudentScope::from_local_binding([n; 16]).unwrap()
}

const UIMS: &str = "https://uims.cuchd.in";
const STUDENTS: &str = "https://students.cuchd.in";

fn context(id: u64) -> Context {
    Context::new(UIMS, UIMS, scope(1), id).unwrap()
}
fn subject() -> Subject {
    Subject {
        code: None,
        title: "Synthetic Course".into(),
    }
}

fn fixture(section: Section) -> VisibleRow {
    let subject = subject();
    let record = match section {
        Section::Profile => Record::Profile(Profile {
            name: Some("Synthetic Student".into()),
            course: Some("Synthetic Course".into()),
            section: Some("Sample Group".into()),
            mentor: Some("Synthetic Mentor".into()),
        }),
        Section::Attendance => Record::Attendance {
            subject,
            attended: 6,
            held: 10,
            reported_percent: Some(60.0),
            estimated: false,
        },
        Section::Timetable => Record::Timetable {
            subject,
            day: 5,
            starts_at: 540,
            ends_at: 590,
            teacher: None,
            teacher_code: None,
            group: None,
            class_type: Some("Lab".into()),
            room: None,
        },
        Section::Marks => Record::Mark {
            subject,
            exam: "Fixture Exam".into(),
            assessment_id: None,
            earned: 0.0,
            maximum: 8.0,
            semester: None,
        },
        Section::Result => Record::Result {
            subject,
            semester: "Term 2".into(),
            grade: Some("B".into()),
            points: None,
            credits: None,
        },
        section => Record::Module {
            module: match section {
                Section::Syllabus => Module::Syllabus,
                Section::DateSheet => Module::DateSheet,
                Section::Notices => Module::Notices,
                Section::Messages => Module::Messages,
                Section::Fees => Module::Fees,
                Section::Leaves => Module::Leaves,
                Section::HostelMess => Module::HostelMess,
                _ => unreachable!(),
            },
            title: "Synthetic Title".into(),
            date: None,
            details: None,
            amount: None,
            paid: None,
            due_amount: None,
            status: None,
        },
    };
    VisibleRow {
        key: format!("fixture-{}", section.label()),
        record,
    }
}

fn capture(rows: Vec<VisibleRow>) -> Capture {
    Capture::Rows {
        rows,
        rejected_rows: 0,
        limited: false,
    }
}

#[derive(Default)]
struct FakeStore {
    checked_keys: Vec<(Section, String)>,
    one_only: bool,
    bogus_ack: bool,
    fail: bool,
}
impl OfficialStore for FakeStore {
    type Error = ();
    fn commit_visible(
        &mut self,
        account: StudentScope,
        area: Section,
        rows: &[VisibleRow],
    ) -> Result<BTreeSet<String>, ()> {
        if self.fail || account != scope(1) {
            return Err(());
        }
        if self.bogus_ack {
            return Ok(BTreeSet::from(["not-in-the-batch".to_owned()]));
        }
        let count = if self.one_only { 1 } else { rows.len() };
        let mut actual = BTreeSet::new();
        for row in rows.iter().take(count) {
            self.checked_keys.push((area, row.key.clone()));
            actual.insert(row.key.clone());
        }
        Ok(actual)
    }
}

fn receive_review(section: Section, input: Capture) -> Coordinator {
    let mut sync = Coordinator::new(scope(1), Mode::ReviewCurrentPage(section));
    let page = context(1);
    let request = sync.request(page).unwrap();
    assert_eq!(sync.receive(request, page, input), Ok(Advance::ReadyToSave));
    sync
}

#[test]
fn accepts_only_explicit_official_https_origins_and_same_origin_frames() {
    for origin in [UIMS, STUDENTS] {
        assert!(Context::new(origin, origin, scope(1), 1).is_some());
    }
    for origin in [
        "http://uims.cuchd.in",
        "https://uims.cuchd.in.example",
        "https://uims.cuchd.in:444",
        "https://uims.cuchd.in/",
        "https://example.com",
        "null",
        "",
    ] {
        assert!(
            Context::new(origin, origin, scope(1), 1).is_none(),
            "{origin}"
        );
        assert!(
            Context::new(UIMS, origin, scope(1), 1).is_none(),
            "{origin}"
        );
    }
    assert!(Context::new(UIMS, STUDENTS, scope(1), 1).is_none());
    assert!(Context::new(UIMS, UIMS, scope(1), 0).is_none());
    assert!(StudentScope::from_local_binding([0; 16]).is_none());
}

#[test]
fn auto_collects_all_twelve_sections_before_any_receipt() {
    let mut sync = Coordinator::new(scope(1), Mode::AutoSync);
    let mut store = FakeStore::default();
    for (i, section) in Section::ALL.into_iter().enumerate() {
        let page = context(i as u64 + 1);
        let req = sync.request(page).unwrap();
        assert_eq!(req.section(), section);
        let advance = if i + 1 == Section::ALL.len() {
            Advance::ReadyToSave
        } else {
            Advance::NextSection
        };
        assert_eq!(
            sync.receive(req, page, capture(vec![fixture(section)])),
            Ok(advance)
        );
        assert_eq!(sync.review(section).map(<[VisibleRow]>::len), None);
        assert_eq!(
            sync.outcome(section),
            Some(Outcome::WaitingForSave {
                rows: 1,
                partial: false
            })
        );
        assert!(!sync.copyable_status().contains("Saved"));
        if advance == Advance::NextSection {
            assert_eq!(sync.commit(page, &mut store), Err(SyncError::NotReady));
        }
    }
    assert!(store.checked_keys.is_empty());
    assert_eq!(sync.commit(context(12), &mut store), Ok(()));
    assert_eq!(store.checked_keys.len(), 12);
    assert!(Section::ALL
        .into_iter()
        .all(|section| sync.outcome(section) == Some(Outcome::Saved { rows: 1 })));
    assert_eq!(
        sync.commit(context(12), &mut store),
        Err(SyncError::NotReady)
    );
    let report = sync.copyable_status();
    for private in ["Synthetic", "fixture-", UIMS, STUDENTS] {
        assert!(!report.contains(private));
    }
}

#[test]
fn manual_review_requires_explicit_commit_on_the_reviewed_document() {
    let mut review = receive_review(Section::Marks, capture(vec![fixture(Section::Marks)]));
    let mut store = FakeStore::default();
    assert_eq!(review.review(Section::Marks).unwrap().len(), 1);
    assert!(store.checked_keys.is_empty());
    assert!(!review.copyable_status().contains("Fixture Exam"));
    assert_eq!(
        review.commit(context(2), &mut store),
        Err(SyncError::StaleResponse)
    );
    assert_eq!(review.outcome(Section::Marks), Some(Outcome::Cancelled));
    assert!(store.checked_keys.is_empty());
    assert!(review.review(Section::Marks).is_none());
}

#[test]
fn valid_manual_review_commits_after_confirmation() {
    let mut review = receive_review(Section::Marks, capture(vec![fixture(Section::Marks)]));
    let mut store = FakeStore::default();
    assert_eq!(review.commit(context(1), &mut store), Ok(()));
    assert_eq!(
        review.outcome(Section::Marks),
        Some(Outcome::Saved { rows: 1 })
    );
}

#[test]
fn ignores_outdated_callbacks_and_new_requests_have_new_ids() {
    let page = context(1);
    let mut sync = Coordinator::new(scope(1), Mode::AutoSync);
    let old_request = sync.request(page).unwrap();
    assert_eq!(sync.request(page).err(), Some(SyncError::Busy));
    assert_eq!(
        sync.receive(
            old_request,
            context(2),
            capture(vec![fixture(Section::Profile)])
        ),
        Err(SyncError::StaleResponse)
    );
    let fresh = sync.request(context(2)).unwrap();
    let irrelevant_scope = Context::new(UIMS, UIMS, scope(2), 2).unwrap();
    assert_eq!(
        sync.receive(old_request, irrelevant_scope, Capture::SessionEnded),
        Err(SyncError::StaleResponse)
    );
    assert_eq!(
        sync.receive(fresh, context(2), Capture::MissingLink),
        Ok(Advance::NextSection)
    );
    assert_eq!(
        sync.receive(fresh, context(2), Capture::MissingLink),
        Err(SyncError::StaleResponse)
    );
}

#[test]
fn refuses_callback_from_a_previous_coordinator() {
    let page = context(1);
    let mut original = Coordinator::new(scope(1), Mode::AutoSync);
    let stale = original.request(page).unwrap();
    let mut next = Coordinator::new(scope(1), Mode::AutoSync);
    let active = next.request(page).unwrap();
    assert_eq!(
        next.receive(stale, page, Capture::SessionEnded),
        Err(SyncError::StaleResponse)
    );
    assert_eq!(
        next.receive(active, page, Capture::MissingLink),
        Ok(Advance::NextSection)
    );
}

#[test]
fn session_expiry_discards_staged_rows_without_writes() {
    let page = context(1);
    let mut sync = Coordinator::new(scope(1), Mode::AutoSync);
    let req = sync.request(page).unwrap();
    assert_eq!(
        sync.receive(req, page, capture(vec![fixture(Section::Profile)])),
        Ok(Advance::NextSection)
    );
    let req = sync.request(page).unwrap();
    assert_eq!(
        sync.receive(req, page, Capture::SessionEnded),
        Ok(Advance::Stopped)
    );
    assert_eq!(sync.outcome(Section::Profile), Some(Outcome::SignInAgain));
    assert_eq!(
        sync.outcome(Section::HostelMess),
        Some(Outcome::SignInAgain)
    );
    let mut store = FakeStore::default();
    assert_eq!(sync.commit(page, &mut store), Err(SyncError::Invalidated));
    assert!(store.checked_keys.is_empty());
}

#[test]
fn account_switch_and_lifecycle_cancel_do_not_write_records() {
    let page = context(1);
    let mut review = receive_review(Section::Profile, capture(vec![fixture(Section::Profile)]));
    let other = Context::new(UIMS, UIMS, scope(2), 1).unwrap();
    let mut store = FakeStore::default();
    assert_eq!(
        review.commit(other, &mut store),
        Err(SyncError::WrongAccount)
    );
    assert_eq!(
        review.outcome(Section::Profile),
        Some(Outcome::AccountChanged)
    );
    assert_eq!(review.request(page).err(), Some(SyncError::Invalidated));
    let mut replay = receive_review(Section::Profile, capture(vec![fixture(Section::Profile)]));
    replay.cancel();
    assert_eq!(replay.commit(page, &mut store), Err(SyncError::Invalidated));
    assert_eq!(replay.outcome(Section::Profile), Some(Outcome::Cancelled));
    assert!(store.checked_keys.is_empty());
}

#[test]
fn transient_reads_are_bounded_and_not_mislabeled_as_missing() {
    let page = context(3);
    let mut sync = Coordinator::new(scope(1), Mode::ReviewCurrentPage(Section::Attendance));
    for round in 1..=MAX_ATTEMPTS_PER_SECTION {
        let req = sync.request(page).unwrap();
        let outcome = sync.receive(
            req,
            page,
            if round % 2 == 0 {
                Capture::Loading
            } else {
                Capture::NoResponse
            },
        );
        assert_eq!(
            outcome,
            Ok(if round == MAX_ATTEMPTS_PER_SECTION {
                Advance::ReadyToSave
            } else {
                Advance::RetrySameSection
            })
        );
    }
    assert_eq!(
        sync.outcome(Section::Attendance),
        Some(Outcome::ReadTimedOut)
    );
    let mut store = FakeStore::default();
    assert_eq!(sync.commit(page, &mut store), Ok(()));
    assert!(store.checked_keys.is_empty());
}

#[test]
fn wrong_section_and_estimated_attendance_are_never_persisted() {
    let mut estimated = fixture(Section::Attendance);
    if let Record::Attendance { estimated, .. } = &mut estimated.record {
        *estimated = true;
    }
    let mut sync = receive_review(
        Section::Attendance,
        capture(vec![estimated, fixture(Section::Fees)]),
    );
    let mut store = FakeStore::default();
    assert_eq!(
        sync.outcome(Section::Attendance),
        Some(Outcome::NoValidRows)
    );
    assert_eq!(sync.commit(context(1), &mut store), Ok(()));
    assert!(store.checked_keys.is_empty());
}

#[test]
fn duplicate_identical_rows_do_not_count_twice() {
    let row = fixture(Section::Marks);
    let mut sync = receive_review(Section::Marks, capture(vec![row.clone(), row]));
    let mut store = FakeStore::default();
    assert_eq!(sync.commit(context(1), &mut store), Ok(()));
    assert_eq!(
        sync.outcome(Section::Marks),
        Some(Outcome::Saved { rows: 1 })
    );
}

#[test]
fn conflicting_mark_rows_are_neither_overwritten_nor_imported() {
    let a = fixture(Section::Marks);
    let mut conflict = a.clone();
    if let Record::Mark { earned, .. } = &mut conflict.record {
        *earned = 7.0;
    }
    let mut surviving = a.clone();
    surviving.key = "other-semester".into();
    let mut sync = receive_review(
        Section::Marks,
        capture(vec![a.clone(), conflict, a, surviving]),
    );
    let mut store = FakeStore::default();
    assert_eq!(sync.commit(context(1), &mut store), Ok(()));
    assert_eq!(
        store.checked_keys,
        [(Section::Marks, "other-semester".into())]
    );
    assert_eq!(
        sync.outcome(Section::Marks),
        Some(Outcome::Partial {
            saved: 1,
            offered: 1
        })
    );
}

#[test]
fn a_mentor_only_profile_remains_incomplete_even_when_committed() {
    let mut row = fixture(Section::Profile);
    if let Record::Profile(profile) = &mut row.record {
        profile.name = None;
        profile.course = None;
        profile.section = None;
    }
    let mut sync = receive_review(Section::Profile, capture(vec![row]));
    let mut store = FakeStore::default();
    assert_eq!(sync.commit(context(1), &mut store), Ok(()));
    assert_eq!(
        sync.outcome(Section::Profile),
        Some(Outcome::Partial {
            saved: 1,
            offered: 1
        })
    );
}

#[test]
fn receipts_are_verified_per_section_partial_or_failed_not_reported_as_full() {
    let row1 = fixture(Section::Marks);
    let mut row2 = row1.clone();
    row2.key = "second-mark".into();
    for (mut store, expected) in [
        (
            FakeStore {
                one_only: true,
                ..FakeStore::default()
            },
            Outcome::Partial {
                saved: 1,
                offered: 2,
            },
        ),
        (
            FakeStore {
                bogus_ack: true,
                ..FakeStore::default()
            },
            Outcome::UnconfirmedSave,
        ),
        (
            FakeStore {
                fail: true,
                ..FakeStore::default()
            },
            Outcome::UnconfirmedSave,
        ),
    ] {
        let mut sync = receive_review(Section::Marks, capture(vec![row1.clone(), row2.clone()]));
        assert_eq!(sync.commit(context(1), &mut store), Ok(()));
        assert_eq!(sync.outcome(Section::Marks), Some(expected));
    }
}

#[test]
fn no_visible_result_grade_points_remains_missing_and_nonfinite_marks_are_rejected() {
    let mut result = fixture(Section::Result);
    if let Record::Result {
        ref mut points,
        ref mut credits,
        ..
    } = result.record
    {
        assert_eq!(*points, None);
        assert_eq!(*credits, None);
    }
    let review = receive_review(Section::Result, capture(vec![result]));
    assert_eq!(review.review(Section::Result).unwrap().len(), 1);
    let mut mark = fixture(Section::Marks);
    if let Record::Mark { earned, .. } = &mut mark.record {
        *earned = f64::NAN;
    }
    let review = receive_review(Section::Marks, capture(vec![mark]));
    assert_eq!(review.outcome(Section::Marks), Some(Outcome::NoValidRows));
}

/// Synthetic table fixtures reproducing labeled, reordered baseline shapes.
fn parsed_rows(
    section: Section,
    selected: Option<&str>,
    headers: &[&str],
    rows: &[&[&str]],
) -> (Vec<VisibleRow>, usize, bool) {
    let Capture::Rows {
        rows,
        rejected_rows,
        limited,
    } = parse_structured_table(section, Some(section), selected, headers, rows)
    else {
        panic!("expected recognized table");
    };
    (rows, rejected_rows, limited)
}

#[test]
fn parsed_marks_include_zero_and_distinct_exams_without_guessed_scores() {
    let (rows, invalid, _) = parsed_rows(
        Section::Marks,
        Some("Semester 2"),
        &["Max Marks", "Course Title", "Exam Name", "Marks Obtained"],
        &[
            &["20", "Synthetic Algorithms", "Quiz 1", "16.5"],
            &["10", "Synthetic Algorithms", "Quiz 2", "0"],
            &["10", "Synthetic Algorithms", "Missing Score", ""],
            &["10", "Synthetic Algorithms", "Out of Range", "11"],
        ],
    );
    assert_eq!(invalid, 2);
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].key, rows[1].key);
    assert!(
        matches!(&rows[1].record, Record::Mark { earned, maximum, semester, .. }
        if *earned == 0.0 && *maximum == 10.0 && semester.as_deref() == Some("2"))
    );
}

#[test]
fn parsed_results_keep_missing_explicit_score_and_never_guess_semester_or_credits() {
    let header = &["Subject", "Grade", "Credits"];
    let rows: &[&[&str]] = &[
        &["CS101 - Synthetic Algorithms", "A", "3"],
        &["Synthetic Data Structures", "A", ""],
        &["Synthetic Design", "Unpublished", "2"],
    ];
    assert_eq!(parsed_rows(Section::Result, None, header, rows).1, 3);
    let (valid, invalid, _) = parsed_rows(Section::Result, Some("Semester: 4"), header, rows);
    assert_eq!(invalid, 1);
    assert_eq!(valid.len(), 2);
    assert!(
        matches!(&valid[0].record, Record::Result { subject, semester, points, credits, .. }
        if subject.code.as_deref() == Some("CS101") && subject.title == "Synthetic Algorithms" &&
            semester == "4" && points.is_none() && *credits == Some(3.0))
    );
    assert!(matches!(&valid[1].record, Record::Result { grade: Some(grade), points: None, credits: None, .. }
        if grade == "A"));
    let header = &["Semester", "Subject", "Grade", "Grade Point", "Credits"];
    let (valid, invalid, _) = parsed_rows(
        Section::Result,
        Some("4"),
        header,
        &[
            &["4", "Synthetic Algorithms", "F", "0", "3"],
            &["5", "Synthetic Algorithms", "A", "8", "3"],
            &["", "Synthetic Algorithms", "A", "8", "3"],
        ],
    );
    assert_eq!(invalid, 2);
    assert!(matches!(&valid[0].record, Record::Result { points, .. } if *points == Some(0.0)));
}

#[test]
fn typed_parser_refuses_wrong_page_ambiguous_header_and_unrecognized_nav() {
    assert!(matches!(
        parse_structured_table(
            Section::Marks,
            Some(Section::Result),
            None,
            &["Subject", "Marks", "Max"],
            &[]
        ),
        Capture::UncertainPage
    ));
    assert!(matches!(
        parse_structured_table(
            Section::Marks,
            Some(Section::Marks),
            None,
            &["Subject", "Marks", "Marks Obtained", "Max"],
            &[]
        ),
        Capture::UncertainPage
    ));
    let (rows, rejected, _) = parsed_rows(
        Section::Messages,
        None,
        &["Subject"],
        &[
            &["Dashboard"],
            &["No records found"],
            &["Important Links"],
            &["Subject"],
        ],
    );
    assert!(rows.is_empty());
    assert_eq!(rejected, 0);
}

#[test]
fn typed_modules_keep_reported_money_without_creating_paid_values() {
    let (rows, invalid, _) = parsed_rows(
        Section::Fees,
        None,
        &[
            "Fee Type",
            "Total Amount",
            "Paid Amount",
            "Due Amount",
            "Due Date",
        ],
        &[
            &["Fixture tuition", "₹1,200.00", "700", "500", "28/12/2026"],
            &["Fixture partial", "1200", "", "", ""],
            &["Fixture due receipt", "", "", "500", ""],
            &["Fixture contradictory", "1200", "700", "700", ""],
            &["Fixture malformed decimals", "1.2,3", "", "", ""],
        ],
    );
    assert_eq!(invalid, 2);
    assert_eq!(rows.len(), 3);
    assert!(
        matches!(&rows[0].record, Record::Module { amount, paid, due_amount, date, .. }
        if *amount == Some(1200.0) && *paid == Some(700.0) && *due_amount == Some(500.0) &&
            date.as_deref() == Some("2026-12-28"))
    );
    assert!(
        matches!(&rows[1].record, Record::Module { amount, paid, due_amount, .. }
        if *amount == Some(1200.0) && paid.is_none() && due_amount.is_none())
    );
    assert!(
        matches!(&rows[2].record, Record::Module { amount, paid, due_amount, .. }
        if amount.is_none() && paid.is_none() && *due_amount == Some(500.0))
    );
}

#[test]
fn date_sheet_keeps_explicit_room_seat_and_time_and_rejects_invalid_calendar_dates() {
    let (rows, invalid, _) = parsed_rows(
        Section::DateSheet,
        None,
        &[
            "Subject",
            "Course Code",
            "Exam Date",
            "Room",
            "Seat No",
            "Exam Time",
        ],
        &[
            &[
                "Synthetic Lab",
                "LAB01",
                "29 February 2028",
                "Q-101",
                "24",
                "10:15 AM",
            ],
            &[
                "Synthetic Lab",
                "LAB01",
                "2026-02-29",
                "Q-101",
                "24",
                "10:15 AM",
            ],
            &["Synthetic Lab", "LAB01", "", "Q-101", "24", "10:15 AM"],
        ],
    );
    assert_eq!(invalid, 2);
    assert!(
        matches!(&rows[0].record, Record::Module { title, date, details, .. }
        if title == "Synthetic Lab (LAB01)" && date.as_deref() == Some("2028-02-29") &&
            details.as_deref() == Some("Q-101 · 10:15 AM · Seat 24"))
    );
}

#[test]
fn parsed_partial_batch_never_persists_invalid_rows_as_valid() {
    let capture = parse_structured_table(
        Section::Marks,
        Some(Section::Marks),
        None,
        &["Course Name", "Exam", "Marks", "Max"],
        &[
            &["Synthetic Calc", "Quiz A", "0", "10"],
            &["Synthetic Calc", "Quiz B", "missing", "10"],
        ],
    );
    let mut sync = receive_review(Section::Marks, capture);
    let mut store = FakeStore::default();
    assert_eq!(sync.review(Section::Marks).unwrap().len(), 1);
    assert_eq!(sync.commit(context(1), &mut store), Ok(()));
    assert_eq!(store.checked_keys.len(), 1);
    assert_eq!(
        sync.outcome(Section::Marks),
        Some(Outcome::Partial {
            saved: 1,
            offered: 1
        })
    );
}

#[test]
fn valid_timetable_preserves_group_room_and_teacher_and_does_not_guess_periods() {
    let (rows, invalid, _) = parsed_rows(
        Section::Timetable,
        None,
        &[
            "Weekday",
            "Time Slot",
            "Course Name",
            "Course Code",
            "Group",
            "Class Type",
            "Room",
            "Teacher",
            "E-Code",
        ],
        &[
            &[
                "Monday",
                "9:30 AM – 10:20 AM",
                "Synthetic Algorithms",
                "SYN-1",
                "GP-A",
                "Lab",
                "FR-1",
                "Mentor Sample",
                "E-10",
            ],
            &[
                "Tuesday",
                "15:00-15:50",
                "Synthetic Art",
                "",
                "GP-B",
                "Lecture",
                "FR-2",
                "",
                "",
            ],
            &["Wed", "02:00-2:45 PM", "Synthetic Kit", "", "GP-A", "Lab"],
            &["Thu", "09:80-10:10", "Synthetic Kit", "", "GP-A", "Lab"],
            &["Fri", "10:30-10:10", "Synthetic Kit", "", "GP-A", "Lab"],
        ],
    );
    assert_eq!(invalid, 3);
    assert_eq!(rows.len(), 2);
    assert!(
        matches!(&rows[0].record, Record::Timetable { subject, day, starts_at, ends_at, group, room, teacher, teacher_code, .. }
        if subject.code.as_deref() == Some("SYN-1") && *day == 1 && *starts_at == 570 && *ends_at == 620 &&
            group.as_deref() == Some("GP-A") && room.as_deref() == Some("FR-1") &&
            teacher.as_deref() == Some("Mentor Sample") && teacher_code.as_deref() == Some("E-10"))
    );
    assert!(
        matches!(&rows[1].record, Record::Timetable { subject, starts_at, .. } if subject.code.is_none() && *starts_at == 900)
    );
}

#[test]
fn explicit_profile_labels_never_turn_generic_name_or_mentor_into_student() {
    let capture = parse_profile_labels(
        Some(Section::Profile),
        &[
            ("Name", "Synthetic Faculty"),
            ("Mentor Name", "Synthetic Mentor"),
            ("Class Section", "Sample A"),
        ],
    );
    let sync = receive_review(Section::Profile, capture);
    assert_eq!(
        sync.outcome(Section::Profile),
        Some(Outcome::WaitingForSave {
            rows: 1,
            partial: true
        })
    );
    assert!(
        matches!(&sync.review(Section::Profile).unwrap()[0].record, Record::Profile(profile)
        if profile.name.is_none() && profile.mentor.as_deref() == Some("Synthetic Mentor"))
    );
    assert!(matches!(
        parse_profile_labels(
            Some(Section::Profile),
            &[
                ("Student Name", "Sample 1"),
                ("Name of Student", "Sample 2")
            ]
        ),
        Capture::UncertainPage
    ));
    assert!(matches!(
        parse_profile_labels(Some(Section::Marks), &[("Student Name", "Sample 1")]),
        Capture::UncertainPage
    ));
}

#[test]
fn syllabus_messages_notices_leaves_hostel_remain_distinct_from_nav() {
    let examples: &[(Section, Module, &[&str], &[&str])] = &[
        (
            Section::Syllabus,
            Module::Syllabus,
            &["Unit", "Details"],
            &["Fixture Unit", "Vectors"],
        ),
        (
            Section::Messages,
            Module::Messages,
            &["Subject", "Message", "Received Date"],
            &["Fixture Subject", "Synthetic message.", "2026-12-22"],
        ),
        (
            Section::Notices,
            Module::Notices,
            &["Notice Title", "Posted Date"],
            &["Fixture Notice", "2026-12-22"],
        ),
        (
            Section::Leaves,
            Module::Leaves,
            &["Leave Type", "From Date", "To Date", "Status"],
            &["Fixture Leave", "2026-12-22", "2026-12-24", "Pending"],
        ),
        (
            Section::HostelMess,
            Module::HostelMess,
            &["Hostel", "Details"],
            &["Fixture Hostel", "Synthetic schedule."],
        ),
    ];
    for (section, expected_module, headers, row) in examples {
        let (rows, invalid, _) = parsed_rows(*section, None, headers, &[*row]);
        assert_eq!(invalid, 0);
        assert_eq!(rows.len(), 1);
        assert!(
            matches!(&rows[0].record, Record::Module { module, .. } if module == expected_module)
        );
        assert!(matches!(
            parse_structured_table(*section, Some(Section::Result), None, headers, &[*row]),
            Capture::UncertainPage
        ));
    }
}

#[test]
fn bd6_frozen_weekday_rowspan_preserves_both_visible_periods() {
    let headers = &[
        "Day",
        "Course Name",
        "Course Code",
        "Start Time",
        "End Time",
        "Room",
        "Faculty Name",
        "Group",
        "Type",
    ];
    let first = [
        VisibleCell {
            text: "Sun",
            rows: 2,
            columns: 1,
        },
        VisibleCell::plain("Physics Lab"),
        VisibleCell::plain("PH102"),
        VisibleCell::plain("12:05 PM"),
        VisibleCell::plain("1:00 PM"),
        VisibleCell::plain("A-2"),
        VisibleCell::plain("Sample Teacher"),
        VisibleCell::plain("B"),
        VisibleCell::plain("Lab"),
    ];
    let second = [
        VisibleCell::plain("Applied Optics"),
        VisibleCell::plain("PH103"),
        VisibleCell::plain("1:10 PM"),
        VisibleCell::plain("2:00 PM"),
        VisibleCell::plain("A-3"),
        VisibleCell::plain("Other Sample Teacher"),
        VisibleCell::plain("A"),
        VisibleCell::plain("Tutorial"),
    ];
    let capture = parse_spanned_structured_table(
        Section::Timetable,
        Some(Section::Timetable),
        None,
        headers,
        &[&first, &second],
    );
    let sync = receive_review(Section::Timetable, capture);
    let rows = sync.review(Section::Timetable).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows
        .iter()
        .all(|row| matches!(row.record, Record::Timetable { day: 7, .. })));
    assert!(rows
        .iter()
        .any(|row| matches!(&row.record, Record::Timetable {
        subject, starts_at, ends_at, teacher, group, room, class_type, ..
    } if subject.code.as_deref() == Some("PH102") && *starts_at == 725 && *ends_at == 780
        && teacher.as_deref() == Some("Sample Teacher") && group.as_deref() == Some("B")
        && room.as_deref() == Some("A-2") && class_type.as_deref() == Some("Lab"))));
}

#[test]
fn bd6_visible_grid_colspan_alignment_and_unknown_ranges_are_not_guessed() {
    let normal = expand_visible_grid(&[
        &[
            VisibleCell {
                text: "combined",
                rows: 2,
                columns: 2,
            },
            VisibleCell::plain("A"),
        ],
        &[VisibleCell::plain("B")],
    ])
    .unwrap();
    assert_eq!(
        normal.values,
        [["combined", "combined", "A"], ["combined", "combined", "B"]]
    );
    assert!(!normal.incomplete);
    assert_eq!(
        expand_visible_grid(&[
            &[
                VisibleCell::plain("prefix"),
                VisibleCell {
                    text: "carried",
                    rows: 2,
                    columns: 1
                }
            ],
            &[VisibleCell {
                text: "overlap",
                rows: 1,
                columns: 2
            }],
        ]),
        Err(GridError::OccupiedColumn)
    );
    assert_eq!(
        expand_visible_grid(&[&[VisibleCell {
            text: "invalid",
            rows: 1,
            columns: 33
        }]]),
        Err(GridError::InvalidSpan)
    );
    assert!(
        expand_visible_grid(&[&[VisibleCell {
            text: "cut",
            rows: 2,
            columns: 1
        }]])
        .unwrap()
        .incomplete
    );
}

#[test]
fn bd6_wide_profile_generic_name_is_bound_only_by_same_group_student_id() {
    let mentor = &["Mentor Name", "Dr Example"];
    let headers = &["Student UID", "Name", "Programme Name", "Section"];
    let visible = &["TEST001", "Sample Student", "BSc", "A"];
    let expected = receive_review(
        Section::Profile,
        parse_profile_grid(
            Some(Section::Profile),
            Some("test001"),
            &[mentor, headers, visible],
        ),
    );
    let student = &expected.review(Section::Profile).unwrap()[0];
    assert!(matches!(&student.record, Record::Profile(profile)
        if profile.name.as_deref() == Some("Sample Student") && profile.course.as_deref() == Some("BSc")
            && profile.section.as_deref() == Some("A") && profile.mentor.as_deref() == Some("Dr Example")));
    assert!(!expected.copyable_status().contains("TEST001"));
    let missing = receive_review(
        Section::Profile,
        parse_profile_grid(Some(Section::Profile), None, &[mentor, headers, visible]),
    );
    assert!(
        matches!(&missing.review(Section::Profile).unwrap()[0].record, Record::Profile(profile)
        if profile.name.is_none() && profile.mentor.as_deref() == Some("Dr Example"))
    );
    assert!(matches!(
        parse_profile_grid(Some(Section::Profile), Some("TEST001"),
            &[&["Student UID", "TEST001"], &["Mentor Details"], &["Name", "Dr Example"]]),
        Capture::Rows { rows, .. } if rows.is_empty()
    ));
}

#[test]
fn bd6_profile_grid_account_conflict_stops_entire_run_and_any_save() {
    let mut sync = Coordinator::new(scope(1), Mode::AutoSync);
    let page = context(1);
    let req = sync.request(page).unwrap();
    let capture = parse_profile_grid(
        Some(Section::Profile),
        Some("TEST002"),
        &[
            &["Student UID", "Name", "Programme Name"],
            &["TEST001", "Sample Student", "BSc"],
        ],
    );
    assert_eq!(sync.receive(req, page, capture), Ok(Advance::Stopped));
    assert_eq!(
        sync.outcome(Section::Profile),
        Some(Outcome::AccountChanged)
    );
    assert_eq!(
        sync.outcome(Section::HostelMess),
        Some(Outcome::AccountChanged)
    );
    assert!(!sync.copyable_status().contains("TEST001"));
    let mut store = FakeStore::default();
    assert_eq!(sync.commit(page, &mut store), Err(SyncError::Invalidated));
    assert!(store.checked_keys.is_empty());
}

#[test]
fn official_assessments_need_a_visible_name_and_preserve_zero() {
    assert!(matches!(
        parse_structured_table(
            Section::Marks,
            Some(Section::Marks),
            None,
            &["Subject", "Marks Obtained", "Max Marks"],
            &[&["Synthetic Physics", "0", "10"]],
        ),
        Capture::NoRecognizedRows
    ));
    let (rows, invalid, _) = parsed_rows(
        Section::Marks,
        None,
        &["Subject", "Marks Obtained", "Max Marks", "Exam Name"],
        &[
            &["Synthetic Physics", "0", "10", ""],
            &["Synthetic Physics", "0", "10", "Synthetic Quiz"],
        ],
    );
    assert_eq!(invalid, 1);
    assert!(matches!(
        &rows[0].record,
        Record::Mark { exam, earned, maximum, .. }
        if exam == "Synthetic Quiz" && *earned == 0. && *maximum == 10.
    ));
}

#[test]
fn official_timetable_never_selects_one_of_contradictory_visible_times_or_codes() {
    let (rows, invalid, _) = parsed_rows(
        Section::Timetable,
        None,
        &["Course Name", "Course Code", "Day", "Time Slot", "Start Time", "End Time"],
        &[
            &["PH101: Synthetic Physics", "PH102", "Monday", "", "09:00", "10:00"],
            &["Synthetic Physics", "PH101", "Monday", "09:00–10:00", "09:10", "10:00"],
            &["Synthetic Physics", "PH101", "Monday", "09:00–10:00", "09:00", ""],
            &["Synthetic Physics", "PH101", "Monday", "09:00–10:00", "", ""],
            &["Synthetic Chemistry", "CH101", "Tuesday", "1:00 PM–2:00 PM", "13:00", "14:00"],
        ],
    );
    assert_eq!((rows.len(), invalid), (2, 3));
    assert!(matches!(&rows[0].record, Record::Timetable {
        starts_at: 540, ends_at: 600, day: 1, ..
    }));
    assert!(matches!(&rows[1].record, Record::Timetable {
        starts_at: 780, ends_at: 840, day: 2, ..
    }));
}

#[test]
fn official_result_fields_keep_absence_and_zero_without_inferred_points() {
    let (rows, invalid, _) = parsed_rows(
        Section::Result,
        Some("2"),
        &["Subject", "Grade", "Grade Point", "Credits"],
        &[
            &["Synthetic Grade Only", "A", "", ""],
            &["Synthetic Point Only", "", "0", "0"],
            &["Synthetic No Grade Or Points", "", "", "3"],
        ],
    );
    assert_eq!((rows.len(), invalid), (2, 1));
    assert!(matches!(&rows[0].record, Record::Result { grade: Some(grade), points: None, credits: None, .. }
        if grade == "A"));
    assert!(matches!(&rows[1].record, Record::Result { grade: None, points: Some(0.), credits: Some(0.), .. }));
}

#[test]
fn official_fee_status_is_only_the_observed_field_and_amount_precision_is_bounded() {
    let (rows, invalid, _) = parsed_rows(
        Section::Fees,
        None,
        &["Fee Type", "Paid Amount", "Due Amount", "Due Date", "Payment Date", "Status"],
        &[
            &["Synthetic payment", "₹1,23,456.50", "", "", "2027-04-24", "Pending review"],
            &["Synthetic due", "", "0", "2027-05-24", "", ""],
            &["Synthetic bogus grouping", "₹1,2,345", "", "", "", ""],
            &["Synthetic too precise", "1.001", "", "", "", ""],
            &["Synthetic missing fractional digits", "1.", "", "", "", ""],
        ],
    );
    assert_eq!((rows.len(), invalid), (2, 3));
    assert!(matches!(&rows[0].record, Record::Module {
        paid: Some(123456.5), status: Some(status), details: Some(details), ..
    } if status == "Pending review" && details == "Payment date: 2027-04-24"));
    assert!(matches!(&rows[1].record, Record::Module {
        due_amount: Some(0.), status: None, details: Some(details), ..
    } if details == "Due date: 2027-05-24"));
}

#[test]
fn official_dates_withhold_ambiguous_forms_and_leaves_keep_distinct_date_roles() {
    let (date_rows, invalid, _) = parsed_rows(
        Section::DateSheet,
        None,
        &["Subject", "Exam Date"],
        &[
            &["Synthetic uncertain order", "04/05/2027"],
            &["Synthetic uncertain century", "24/05/27"],
            &["Synthetic date named", "04 May 2027"],
            &["Synthetic date ISO", "2027-05-04"],
        ],
    );
    assert_eq!((date_rows.len(), invalid), (2, 2));
    assert!(date_rows.iter().all(|row| matches!(&row.record, Record::Module { date: Some(date), .. } if date == "2027-05-04")));

    let (leave_rows, invalid, _) = parsed_rows(
        Section::Leaves,
        None,
        &["Leave Type", "From Date", "To Date", "Applied Date", "Status"],
        &[
            &["Synthetic valid leave", "2027-04-24", "2027-04-26", "2027-04-22", "Pending"],
            &["Synthetic invalid leave", "2027-04-26", "2027-04-24", "2027-04-22", "Pending"],
        ],
    );
    assert_eq!((leave_rows.len(), invalid), (1, 1));
    assert!(matches!(&leave_rows[0].record, Record::Module { details: Some(details), .. }
        if details == "From date: 2027-04-24 · Applied date: 2027-04-22 · To date: 2027-04-26"));
}

#[test]
fn official_messages_keep_sender_and_body_distinct_without_guessing_subject() {
    let (rows, invalid, _) = parsed_rows(
        Section::Messages,
        None,
        &["Subject", "Sender", "Message"],
        &[
            &["Synthetic new notice", "Fixture Faculty", "Fixture message."],
            &["Synthetic second notice", "Fixture Registrar", ""],
        ],
    );
    assert_eq!((rows.len(), invalid), (2, 0));
    assert!(matches!(&rows[0].record, Record::Module { details: Some(details), .. }
        if details == "Sender: Fixture Faculty · Fixture message."));
    assert!(matches!(&rows[1].record, Record::Module { details: Some(details), .. }
        if details == "Sender: Fixture Registrar"));
    assert!(matches!(
        parse_structured_table(
            Section::Messages,
            Some(Section::Messages),
            None,
            &["Sender", "Message"],
            &[&["Fixture Faculty","Fixture message."]],
        ),
        Capture::NoRecognizedRows
    ));
}
