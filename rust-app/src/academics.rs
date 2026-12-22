//! Core academic calculations. No data is synthesized when a record is missing.

/// Validated official/local attendance totals. Predictions do not modify them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attendance {
    pub(crate) attended: u32,
    pub(crate) total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcademicError {
    AttendedExceedsTotal,
    InvalidTarget,
    InvalidDay,
    Overflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Required {
    Classes(u64),
    Unreachable,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forecast {
    pub can_miss: u64,
    pub must_attend: Required,
}

impl Attendance {
    pub fn new(attended: u32, total: u32) -> Result<Self, AcademicError> {
        if attended > total {
            Err(AcademicError::AttendedExceedsTotal)
        } else {
            Ok(Self { attended, total })
        }
    }
    pub fn attended(self) -> u32 {
        self.attended
    }
    pub fn total(self) -> u32 {
        self.total
    }
    /// No measured attendance exists if the denominator is zero.
    pub fn percentage(self) -> Option<f64> {
        (self.total != 0).then(|| 100.0 * f64::from(self.attended) / f64::from(self.total))
    }
    /// The same integer thresholds as the bd6bf45 forecast; no float rounding.
    pub fn forecast(self, target: u8) -> Result<Forecast, AcademicError> {
        if !(1..=100).contains(&target) {
            return Err(AcademicError::InvalidTarget);
        }
        let a = u64::from(self.attended) * 100;
        let n = u64::from(self.total);
        let t = u64::from(target);
        let deficit = (n * t).saturating_sub(a);
        let must_attend = match (deficit, t) {
            (0, _) => Required::Classes(0),
            (_, 100) => Required::Unreachable,
            _ => Required::Classes((deficit + 99 - t) / (100 - t)),
        };
        Ok(Forecast {
            can_miss: (a / t).saturating_sub(n),
            must_attend,
        })
    }
    pub fn after(self, miss: u32, attend: u32) -> Result<Self, AcademicError> {
        let new_total = self
            .total
            .checked_add(miss)
            .and_then(|v| v.checked_add(attend))
            .ok_or(AcademicError::Overflow)?;
        Self::new(
            self.attended
                .checked_add(attend)
                .ok_or(AcademicError::Overflow)?,
            new_total,
        )
    }
}

/// Day 1=Mon; count tomorrow through horizon inclusive. Two slots on one weekday
/// are two classes, not two ways to describe one event.
pub fn scheduled_classes(today: u8, days: u32, weekdays: &[u8]) -> Result<u64, AcademicError> {
    if !(1..=7).contains(&today) {
        return Err(AcademicError::InvalidDay);
    }
    Ok(weekdays
        .iter()
        .copied()
        .filter(|d| (1..=7).contains(d))
        .map(|d| {
            let first = u32::from((d + 13 - today) % 7 + 1);
            if first > days {
                0
            } else {
                1 + u64::from((days - first) / 7)
            }
        })
        .sum())
}

/// Result grade point and credit weight must both be observed, not inferred.
/// A zero-credit course contributes no weight. Valid zero grade points count.
pub fn weighted_grade(rows: impl IntoIterator<Item = (Option<f64>, Option<u32>)>) -> Option<f64> {
    let mut sum = 0.0;
    let mut credits = 0_u64;
    for (value, count) in rows {
        let count = count?;
        if count == 0 {
            continue;
        }
        let value = value?;
        if !value.is_finite() || !(0.0..=10.0).contains(&value) {
            return None;
        }
        sum += value * f64::from(count);
        credits = credits.checked_add(u64::from(count))?;
    }
    (credits > 0 && sum.is_finite()).then(|| sum / credits as f64)
}

/// Timetable display in a 12-hour clock. Invalid dates/times do not roll over.
pub fn clock_label(minutes: u16) -> Option<String> {
    if minutes >= 24 * 60 {
        return None;
    }
    let (h, m) = (minutes / 60, minutes % 60);
    Some(format!(
        "{}:{:02} {}",
        (h + 11) % 12 + 1,
        m,
        if h < 12 { "AM" } else { "PM" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_forecast_examples() {
        for (a, n, t, spare, need) in [
            (19, 25, 75, 0, 0),
            (27, 34, 75, 2, 0),
            (160, 196, 75, 17, 0),
            (25, 35, 75, 0, 5),
        ] {
            assert_eq!(
                Attendance::new(a, n).unwrap().forecast(t).unwrap(),
                Forecast {
                    can_miss: spare,
                    must_attend: Required::Classes(need)
                }
            );
        }
    }
    #[test]
    fn integer_thresholds_are_maximal_and_minimal() {
        for n in 1..=55_u32 {
            for a in 0..=n {
                for t in 1..100_u8 {
                    let p = Attendance::new(a, n).unwrap().forecast(t).unwrap();
                    let a = u64::from(a);
                    let n = u64::from(n);
                    let t = u64::from(t);
                    if a * 100 >= n * t {
                        assert!(100 * a >= (n + p.can_miss) * t);
                    }
                    assert!(100 * a < (n + p.can_miss + 1) * t);
                    let Required::Classes(need) = p.must_attend else {
                        panic!("unreachable target <100")
                    };
                    assert!((a + need) * 100 >= (n + need) * t);
                    if need > 0 {
                        assert!((a + need - 1) * 100 < (n + need - 1) * t);
                    }
                }
            }
        }
    }
    #[test]
    fn invalid_unknown_true_zero_and_overflow_are_distinct() {
        assert!(Attendance::new(3, 2).is_err());
        assert_eq!(Attendance::new(0, 0).unwrap().percentage(), None);
        assert_eq!(Attendance::new(0, 8).unwrap().percentage(), Some(0.0));
        let a = Attendance::new(7, 8).unwrap();
        assert_eq!(a.forecast(100).unwrap().must_attend, Required::Unreachable);
        assert!(a.forecast(0).is_err());
        assert_eq!(a.after(1, 0).unwrap(), Attendance::new(7, 9).unwrap());
        assert_eq!(a, Attendance::new(7, 8).unwrap());
        assert!(Attendance::new(u32::MAX, u32::MAX)
            .unwrap()
            .after(1, 0)
            .is_err());
    }
    #[test]
    fn weekday_slots_match_calendar_enumeration() {
        let slots = [1, 1, 3, 6, 7, 8];
        for today in 1..=7 {
            for days in 0..=30 {
                let brute = (1..=days)
                    .map(|delta| ((u32::from(today) - 1 + delta) % 7 + 1) as u8)
                    .map(|day| slots.iter().filter(|&&slot| slot == day).count() as u64)
                    .sum::<u64>();
                assert_eq!(scheduled_classes(today, days, &slots), Ok(brute));
            }
        }
    }
    #[test]
    fn grades_never_guess_unknown_credits_or_scores() {
        assert_eq!(
            weighted_grade([(Some(8.), Some(3)), (Some(0.), Some(1))]),
            Some(6.)
        );
        assert_eq!(weighted_grade([(None, Some(1))]), None);
        assert_eq!(weighted_grade([(Some(7.), None)]), None);
        assert_eq!(weighted_grade([]), None);
        assert_eq!(weighted_grade([(Some(f64::NAN), Some(3))]), None);
    }
    #[test]
    fn noon_midnight_and_out_of_range() {
        assert_eq!(clock_label(0).as_deref(), Some("12:00 AM"));
        assert_eq!(clock_label(720).as_deref(), Some("12:00 PM"));
        assert_eq!(clock_label(1439).as_deref(), Some("11:59 PM"));
        assert_eq!(clock_label(1440), None);
    }
}
