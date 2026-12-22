//! Synthetic-only host QA. Never linked to Android, never opens a DB or network.
use cu_portal::{academics, civil_day, course_targets};
use cu_ui_model::*;
#[path = "../android/render.rs"]
mod render;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2
        || !matches!(
            args[0].as_str(),
            "--synthetic" | "--visual-fixture" | "--reference-bd6" | "--locked" | "--signed-out"
                | "--cuims-missing" | "--cuims-empty"
        )
        || args[1].len() > 256
    {
        std::process::exit(2);
    }
    let clock = DayClock {
        day: Weekday::new(7).unwrap(),
        minute: Some(631),
    };
    let schedule = |day, start, end, title: &str| ScheduleEntry {
        day: Weekday::new(day).unwrap(),
        start,
        end,
        subject: title.into(),
        code: String::new(),
        room: "Fixture room".into(),
        teacher: String::new(),
        teacher_code: String::new(),
        group: String::new(),
        kind: "Tutorial".into(),
    };
    if args[0] == "--signed-out" {
        match render::document(&args[1]) {
            Some(page) => print!("{page}"),
            None => std::process::exit(3),
        };
        return;
    }
    if matches!(args[0].as_str(), "--cuims-missing" | "--cuims-empty") {
        let mut fixture = AccountScreens {
            clock: Some(clock),
            ..Default::default()
        };
        if args[0] == "--cuims-empty" {
            fixture.subjects = Some(Vec::new());
            fixture.timetable = Some(Vec::new());
            fixture.marks = Some(Vec::new());
            fixture.results = Some(Vec::new());
            fixture.modules = Some(Vec::new());
        }
        // Pre-existing local rows and a stored portrait must not leak even when
        // an older native caller leaves its former mutation flags set.
        fixture.local.native = NativeActions {
            editors: true,
            attendance_note: true,
            horizon_picker: true,
            profile: true,
            photo: true,
            backup: true,
            sync_tools: true,
            preferences: true,
            ..Default::default()
        };
        fixture.local.manual_ids = vec![("subject".into(), 1, "LOCAL-ONLY-SENTINEL".into())];
        fixture.local.latest_local.insert(1, vec![("LOCAL-ONLY-SENTINEL".into(), "Present".into())]);
        fixture.local.photo = LocalPhoto::from_rgba(1, 1, &[7, 8, 9, 255]);
        match render::document_with_account(&args[1], Some(&fixture)) {
            Some(page) => print!("{page}"),
            None => std::process::exit(3),
        }
        return;
    }
    let mut data = AccountScreens {
        display_name: Some("Synthetic Student".into()),
        course: Some("Fixture Program".into()),
        cgpa: Some(0.0),
        clock: Some(clock),
        subjects: Some(vec![SubjectRow {
            id: 1,
            name: "Fixture Algorithms".into(),
            code: "EX101".into(),
            attendance: Some((8, 10)),
            credits: Some(3),
        }]),
        timetable: Some(vec![
            schedule(7, 600, 640, "Fixture Current"),
            schedule(7, 655, 720, "Fixture Next"),
            schedule(1, 600, 620, "Fixture Monday"),
        ]),
        marks: Some(vec![AssessmentEntry {
            subject_id: 1,
            subject: "Fixture Algorithms".into(),
            code: "EX101".into(),
            exam: "Synthetic Midterm".into(),
            date: "".into(),
            earned: Some(0.0),
            maximum: Some(20.0),
        }]),
        results: Some(vec![GradeEntry {
            semester: Some(2),
            subject: "Fixture Algorithms".into(),
            code: "EX101".into(),
            grade: "B".into(),
            points: None,
            credits: None,
        }]),
        modules: Some(vec![ModuleEntry {
            module: Module::Fees,
            title: "Synthetic Receipt".into(),
            body: String::new(),
            date: String::new(),
            status: "Paid receipt".into(),
            amount_paise: Some(4000),
            paid_paise: Some(4000),
            recorded_due_paise: None,
            current_fee_snapshot: None,
        }]),
        ..Default::default()
    };
    // Offline test driver only. Never imported by Android or a production build.
    data.local.target = Some(75);
    data.local.dark_theme = Some(true);
    data.local.section = Some("Fixture Section".into());
    data.local
        .weekdays
        .insert(1, vec![Weekday::new(1).unwrap()]);
    data.local.subject_slots.insert(
        1,
        vec![(Weekday::new(1).unwrap(), 600, 620, "Fixture room".into())],
    );
    data.local.course_plan = Some(vec![(
        "EX101 · Fixture course plan".into(),
        "Fixture unit 2".into(),
    )]);
    data.local.recent_attendance = Some(vec![("2026-01-03".into(), "Present".into())]);
    if args[0] == "--visual-fixture" {
        // Deliberately invented offline examples; not part of the Android binary, no live or historical student data.
        data.local.target = Some(75);
        data.cgpa = Some(8.25);
        let mut sr = Vec::new();
        let mut mr = Vec::new();
        let mut gr = Vec::new();
        let mut tt = Vec::new();
        for (idx, (n, att, earned)) in [
            ("Graph Theory", 18, 8),
            ("Information Design", 16, 7),
            ("Audio Programming", 17, 6),
            ("Digital Signals", 19, 8),
            ("Numerical Methods", 14, 9),
            ("Applied Ethics", 15, 7),
        ]
        .into_iter()
        .enumerate()
        {
            let id = idx as i64 + 1;
            let code = format!("QA-{id:03}");
            sr.push(SubjectRow {
                id,
                name: n.into(),
                code: code.clone(),
                attendance: Some((att, 20)),
                credits: Some(3),
            });
            for part in ["Evaluation 1", "Evaluation 2"] {
                mr.push(AssessmentEntry {
                    subject: n.into(),
                    subject_id: id,
                    code: code.clone(),
                    exam: part.into(),
                    date: String::new(),
                    earned: Some(earned as f64),
                    maximum: Some(10.),
                });
            }
            gr.push(GradeEntry {
                semester: Some(2),
                subject: n.into(),
                code: code.clone(),
                grade: "B".into(),
                points: Some(earned as f64),
                credits: Some(3),
            });
            tt.push(schedule(
                7,
                540 + (idx as u16) * 50,
                585 + (idx as u16) * 50,
                n,
            ));
            data.local.latest_local.insert(
                id,
                vec![
                    ("2026-01-03".into(), "Present".into()),
                    ("2026-01-02".into(), "Absent".into()),
                ],
            );
        }
        gr.push(GradeEntry {
            semester: Some(1),
            subject: "Fixture bridge course".into(),
            code: "QA-OLD".into(),
            grade: "P".into(),
            points: None,
            credits: None,
        });
        data.subjects = Some(sr);
        data.timetable = Some(tt);
        data.marks = Some(mr);
        data.results = Some(gr);
    }
    if args[0] == "--reference-bd6" {
        // Exact published ScreenshotTest.seedFixture inputs, not current student documents.
        data.display_name = Some("Student".into());
        data.course = Some("B.Tech (Sample)".into());
        data.mentor = Some("Sample Mentor".into());
        data.local.section = Some("CSE-A".into());
        data.local.target = Some(75);
        data.local.latest_local.clear();
        data.cgpa = None;
        data.clock = Some(DayClock {
            day: Weekday::new(1).unwrap(),
            minute: Some(18 * 60),
        });
        let cases = [
            ("Data Structures", "CSE-201", 34, 42),
            ("Operating Systems", "CSE-301", 28, 36),
            ("Database Systems Lab", "CSE-302", 19, 24),
            ("Computer Networks", "CSE-401", 31, 40),
            ("Soft Skills", "DCPD-101", 27, 30),
            ("Machine Learning", "CSE-501", 22, 30),
        ];
        let (mut subjects, mut marks, mut grades, mut slots) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (i, (name, code, a, n)) in cases.iter().copied().enumerate() {
            let id = i as i64 + 1;
            subjects.push(SubjectRow {
                id,
                name: name.into(),
                code: code.into(),
                attendance: Some((a, n)),
                credits: Some(3),
            });
            for (exam, earned, max, date) in [
                ("MST-1", 14. + i as f64, 20., "2026-09-10"),
                ("Quiz 1", 7. + (i % 3) as f64, 10., "2026-09-20"),
            ] {
                marks.push(AssessmentEntry {
                    subject_id: id,
                    subject: name.into(),
                    code: code.into(),
                    exam: exam.into(),
                    date: date.into(),
                    earned: Some(earned),
                    maximum: Some(max),
                });
            }
            grades.push(GradeEntry {
                semester: Some(1),
                subject: name.into(),
                code: code.into(),
                grade: if i % 2 == 0 { "A+" } else { "A" }.into(),
                points: Some(if i % 2 == 0 { 9. } else { 8. }),
                credits: Some(3),
            });
        }
        for (i, offset, start) in [
            (0, 0, 540),
            (1, 0, 600),
            (2, 0, 690),
            (3, 0, 840),
            (4, 1, 600),
            (5, 2, 720),
            (0, 3, 540),
            (1, 4, 660),
        ] {
            let (n, c, _, _) = cases[i];
            let mut slot = schedule(1 + offset, start, start + 50, n);
            slot.code = c.into();
            slot.room = format!("Block-A-10{i}");
            slot.teacher = "Sample Faculty".into();
            slot.teacher_code = format!("E100{i}");
            slot.group = "GP-A".into();
            slot.kind = if i == 2 { "Practical" } else { "Lecture" }.into();
            slots.push(slot);
        }
        data.subjects = Some(subjects);
        data.marks = Some(marks);
        data.results = Some(grades);
        data.timetable = Some(slots);
    }
    data.local.marks_roster = data.subjects.as_ref().map(|v| {
        v.iter()
            .map(|r| (r.id, r.name.clone(), r.code.clone()))
            .collect()
    });
    data.local.saved_assessments = data.marks.as_ref().map(Vec::len);
    if args[0] == "--visual-fixture" {
        data.local.marks_syllabus = Some(vec![(
            "QA-001: Unit 1".into(),
            "Fixture syllabus topic".into(),
        )]);
    }
    let status = if matches!(
        args[0].as_str(),
        "--synthetic" | "--visual-fixture" | "--reference-bd6"
    ) {
        StoreStatus::Ready
    } else {
        StoreStatus::Locked
    };
    let Some(page) = render::document_with_store_status(&args[1], Some(&data), status) else {
        std::process::exit(3);
    };
    print!("{page}");
}
