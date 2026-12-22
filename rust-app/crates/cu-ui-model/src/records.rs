//! Scoped, read-only data for the local presentation. A snapshot is not proof of
//! identity: the platform must separately attest Ready *before* passing it to a renderer.
use crate::{Module, SubjectRow, Weekday};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StoreStatus {
    #[default]
    Unchecked,
    NoLocalProfile,
    Locked,
    Unavailable,
    Ready,
}
#[derive(Clone, Copy, Debug)]
pub struct DayClock {
    pub day: Weekday,
    /// Exactly 0..=1439 local time, absent if the clock is unknown.
    pub minute: Option<u16>,
}
#[derive(Debug, Clone)]
pub struct ScheduleEntry {
    pub day: Weekday,
    pub start: u16,
    pub end: u16,
    pub subject: String,
    pub code: String,
    pub room: String,
    pub teacher: String,
    pub teacher_code: String,
    pub group: String,
    pub kind: String,
}
#[derive(Debug, Clone)]
pub struct AssessmentEntry {
    pub subject_id: i64,
    pub subject: String,
    pub code: String,
    pub exam: String,
    pub date: String,
    pub earned: Option<f64>,
    pub maximum: Option<f64>,
}
#[derive(Debug, Clone)]
pub struct GradeEntry {
    pub semester: Option<u8>,
    pub subject: String,
    pub code: String,
    pub grade: String,
    pub points: Option<f64>,
    pub credits: Option<u16>,
}
#[derive(Debug, Clone)]
pub struct ModuleEntry {
    pub module: Module,
    pub title: String,
    pub body: String,
    pub date: String,
    pub status: String,
    /// Amounts in INR paise, supplied only when actually read. No marker or None means no sum.
    pub amount_paise: Option<u64>,
    pub paid_paise: Option<u64>,
    pub recorded_due_paise: Option<u64>,
    /// None for grouped historical rows, imports, missing receipts, or old data.
    pub current_fee_snapshot: Option<i64>,
}
#[derive(Debug, Default)]
pub struct AccountScreens {
    pub local: LocalDetails,
    pub display_name: Option<String>,
    pub course: Option<String>,
    pub mentor: Option<String>,
    pub cgpa: Option<f64>,
    pub cgpa_hidden: bool,
    pub clock: Option<DayClock>,
    pub subjects: Option<Vec<SubjectRow>>,
    pub timetable: Option<Vec<ScheduleEntry>>,
    pub marks: Option<Vec<AssessmentEntry>>,
    pub results: Option<Vec<GradeEntry>>,
    /// None = unread; Some(empty) = read and no entries for this account.
    pub modules: Option<Vec<ModuleEntry>>,
}

/// Optional, scoped display evidence loaded for one route only.
#[derive(Debug, Default)]
pub struct LocalDetails {
    pub section: Option<String>,
    /// Device-local Gregorian days since 1970-01-01; no date derived from a weekday or network.
    pub today_epoch_day: Option<i64>,
    pub revealed_uid: Option<String>,
    pub photo: Option<crate::LocalPhoto>,
    pub target: Option<u8>,
    pub dark_theme: Option<bool>,
    /// Join by durable subject ID; never attach by a coincident course title.
    pub subject_slots: std::collections::BTreeMap<i64, Vec<(Weekday, u16, u16, String)>>,
    pub weekdays: std::collections::BTreeMap<i64, Vec<Weekday>>,
    pub attendance_targets: std::collections::BTreeMap<i64, u8>,
    pub course_plan: Option<Vec<(String, String)>>,
    pub marks_roster: Option<Vec<(i64, String, String)>>,
    pub saved_assessments: Option<usize>,
    pub marks_syllabus: Option<Vec<(String, String)>>,
    /// Per-subject local annotations only, never inferred from total counts.
    pub latest_local: std::collections::BTreeMap<i64, Vec<(String, String)>>,
    pub recent_attendance: Option<Vec<(String, String)>>,
    /// Host sets only hooks it actually supports; dead write or picker links
    /// must not be advertised by a read-only APK.
    pub native: NativeActions,
    pub manual_ids: Vec<(String, i64, String)>,
}
#[derive(Debug, Default)]
pub struct NativeActions {
    pub editors: bool,
    pub attendance_note: bool,
    pub horizon_picker: bool,
    pub profile: bool,
    pub photo: bool,
    pub uid: bool,
    pub preferences: bool,
    pub backup: bool,
    pub sync_tools: bool,
    pub privacy: bool,
    pub logout: bool,
}


impl NativeActions {
    /// Capabilities advertised by the actual CUIMS-only Android host. Legacy
    /// editor fields stay false, including when a stale route is requested.
    pub fn cuims_device(route: crate::Route) -> Self {
        use crate::Route;
        let settings = route == Route::Settings;
        Self {
            uid: route == Route::IdCard,
            preferences: settings,
            backup: settings,
            sync_tools: matches!(route, Route::Settings | Route::Sync | Route::AutoSync),
            privacy: settings,
            logout: settings,
            ..Self::default()
        }
    }
}
