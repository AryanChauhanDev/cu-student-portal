/// ISO weekday; validated without an implicit default. Clock and locale come
/// from Android, which should tick the UI across local dates and DST changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Weekday(u8);
impl Weekday {
    pub const DAYS: [Self; 7] = [
        Self(1),
        Self(2),
        Self(3),
        Self(4),
        Self(5),
        Self(6),
        Self(7),
    ];
    pub fn new(n: u8) -> Option<Self> {
        (1..=7).contains(&n).then_some(Self(n))
    }
    pub const fn iso(self) -> u8 {
        self.0
    }
    pub fn label(self) -> &'static str {
        ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][usize::from(self.0) - 1]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDay {
    pub ordinal: i32,
    pub weekday: Weekday,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimetableState {
    today: LocalDay,
    selected: Weekday,
}
impl TimetableState {
    pub fn new(today: LocalDay) -> Self {
        Self {
            today,
            selected: today.weekday,
        }
    }
    pub fn choose(&mut self, day: Weekday) {
        self.selected = day;
    }
    pub fn update_day(&mut self, today: LocalDay) {
        if today != self.today {
            *self = Self::new(today);
        }
    }
    pub fn selected(self) -> Weekday {
        self.selected
    }
    pub fn is_today(self) -> bool {
        self.selected == self.today.weekday
    }
    pub fn highlighted(self, start: u16, end: u16, now: u16) -> bool {
        self.is_today() && start < end && end <= 1440 && (start..end).contains(&now)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarksState {
    pub expanded: Option<i64>,
    pub point: Option<i64>,
}
impl MarksState {
    pub fn toggle(&mut self, subject: i64) {
        if subject > 0 {
            self.expanded = if self.expanded == Some(subject) {
                None
            } else {
                Some(subject)
            };
        }
    }
    pub fn select_point(&mut self, subject: i64, available: &[i64]) -> bool {
        if available.len() >= 3 && subject > 0 && available.contains(&subject) {
            self.point = Some(subject);
            true
        } else {
            self.point = None;
            false
        }
    }
    pub fn refresh(&mut self, subjects: &[i64], with_marks: &[i64]) {
        self.expanded = self.expanded.filter(|x| subjects.contains(x));
        self.point = self
            .point
            .filter(|x| with_marks.len() >= 3 && with_marks.contains(x));
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PredictionDays(u8);
impl Default for PredictionDays {
    fn default() -> Self {
        Self(30)
    }
}
impl PredictionDays {
    pub fn change(&mut self, v: u8) -> bool {
        if (7..=90).contains(&v) {
            self.0 = v;
            true
        } else {
            false
        }
    }
    pub fn get(self) -> u8 {
        self.0
    }
}
