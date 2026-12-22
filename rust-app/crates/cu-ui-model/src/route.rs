#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Module {
    Messages,
    DateSheet,
    Leaves,
    Notices,
    Fees,
    Hostel,
}
impl Module {
    pub const ALL: [Self; 6] = [
        Self::Messages,
        Self::DateSheet,
        Self::Leaves,
        Self::Notices,
        Self::Fees,
        Self::Hostel,
    ];
    pub const fn id(self) -> &'static str {
        match self {
            Self::Messages => "messages",
            Self::DateSheet => "datesheet",
            Self::Leaves => "leaves",
            Self::Notices => "notices",
            Self::Fees => "fees",
            Self::Hostel => "hostel",
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Messages => "Messages",
            Self::DateSheet => "Date Sheet",
            Self::Leaves => "Leaves",
            Self::Notices => "Notices",
            Self::Fees => "Fees",
            Self::Hostel => "Hostel & Mess",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Login,
    Home,
    Timetable,
    Marks,
    Result,
    Sync,
    AutoSync,
    Prediction,
    Subjects,
    Subject(i64),
    Module(Module),
    IdCard,
    Settings,
    More,
}
impl Route {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Login => "Login with CUIMS",
            Self::Home => "Home",
            Self::Timetable => "TimeTable",
            Self::Marks => "Marks",
            Self::Result => "Result",
            Self::Sync => "CUIMS Sync",
            Self::AutoSync => "Auto Sync",
            Self::Prediction => "Prediction",
            Self::Subjects => "Subjects",
            Self::Subject(_) => "Subject details",
            Self::Module(m) => m.label(),
            Self::IdCard => "ID Card",
            Self::Settings => "Settings",
            Self::More => "More",
        }
    }
    pub const fn is_tab(self) -> bool {
        matches!(
            self,
            Self::Marks | Self::Home | Self::Timetable | Self::Result
        )
    }
    pub const fn is_portal(self) -> bool {
        matches!(self, Self::Sync | Self::AutoSync)
    }
    pub fn id(self) -> String {
        match self {
            Self::Module(m) => format!("module:{}", m.id()),
            Self::Subject(id) => format!("subject:{id}"),
            r => String::from(match r {
                Self::Login => "login",
                Self::Home => "home",
                Self::Timetable => "timetable",
                Self::Marks => "marks",
                Self::Result => "result",
                Self::Sync => "sync",
                Self::AutoSync => "autosync",
                Self::Prediction => "prediction",
                Self::Subjects => "subjects",
                Self::IdCard => "idcard",
                Self::Settings => "settings",
                Self::More => "more",
                _ => unreachable!(),
            }),
        }
    }
    /// Ordinary internal destinations only. Invalid saved identifiers never silently
    /// open an unrelated student's subject or invent a generic module.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "login" => Self::Login,
            "home" => Self::Home,
            "timetable" => Self::Timetable,
            "marks" => Self::Marks,
            "result" => Self::Result,
            "sync" => Self::Sync,
            "autosync" => Self::AutoSync,
            "prediction" => Self::Prediction,
            "subjects" => Self::Subjects,
            "idcard" => Self::IdCard,
            "settings" => Self::Settings,
            "more" => Self::More,
            _ => {
                if let Some(id) = s.strip_prefix("subject:") {
                    if id.is_empty()
                        || id.starts_with('0')
                        || !id.bytes().all(|b| b.is_ascii_digit())
                    {
                        return None;
                    }
                    Self::Subject(id.parse().ok()?)
                } else if let Some(id) = s.strip_prefix("module:") {
                    Self::Module(Module::ALL.into_iter().find(|m| m.id() == id)?)
                } else {
                    return None;
                }
            }
        })
    }
}
pub const TABS: [Route; 4] = [Route::Marks, Route::Home, Route::Timetable, Route::Result];
pub const QUICK_ACTIONS: [Route; 8] = [
    Route::Module(Module::Messages),
    Route::Prediction,
    Route::Module(Module::DateSheet),
    Route::Module(Module::Leaves),
    Route::Module(Module::Notices),
    Route::Module(Module::Fees),
    Route::Module(Module::Hostel),
    Route::IdCard,
];
pub const MORE_ACTIONS: [Route; 11] = [
    Route::Sync,
    Route::Prediction,
    Route::Subjects,
    Route::Module(Module::Messages),
    Route::Module(Module::DateSheet),
    Route::Module(Module::Leaves),
    Route::Module(Module::Notices),
    Route::Module(Module::Fees),
    Route::Module(Module::Hostel),
    Route::IdCard,
    Route::Settings,
];
