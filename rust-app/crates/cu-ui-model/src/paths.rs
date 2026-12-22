//! The closed local route table. Paths carry only validated numeric selectors;
//! source UIDs, subject names and editor field values are never put in URLs.
use crate::{Module, Route, Weekday};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    Screen(Route),
    Day(Weekday),
    Horizon(u8),
}
impl Destination {
    pub fn route(self) -> Route {
        match self {
            Self::Screen(r) => r,
            Self::Day(_) => Route::Timetable,
            Self::Horizon(_) => Route::Prediction,
        }
    }
}
pub fn path_for_route(r: Route) -> Option<String> {
    Some(match r {
        Route::Subject(n) if n > 0 => format!("subject-{n}"),
        Route::Subject(_) => return None,
        Route::Module(m) => m.id().into(),
        Route::Result => "results".into(),
        r => r.id(),
    })
}
fn canonical_int(s: &str) -> Option<i64> {
    if s.is_empty() || s.len() > 19 || s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    s.parse::<i64>().ok().filter(|n| *n > 0)
}
pub fn destination(path: &str) -> Option<Destination> {
    use Destination::*;
    if let Some(n) = path.strip_prefix("subject-") {
        return Some(Screen(Route::Subject(canonical_int(n)?)));
    }
    if let Some(d) = path.strip_prefix("timetable-") {
        return Some(Day(Weekday::new(canonical_int(d)?.try_into().ok()?)?));
    }
    if let Some(n) = path.strip_prefix("prediction-") {
        let n = u8::try_from(canonical_int(n)?).ok()?;
        return (7..=90).contains(&n).then_some(Horizon(n));
    }
    if let Some(m) = Module::ALL.into_iter().find(|m| m.id() == path) {
        return Some(Screen(Route::Module(m)));
    }
    if path == "results" {
        return Some(Screen(Route::Result));
    }
    let r = Route::parse(path)?;
    (path_for_route(r)?.as_str() == path).then_some(Screen(r))
}
