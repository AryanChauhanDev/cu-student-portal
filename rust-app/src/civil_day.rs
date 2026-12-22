//! Device-local civil dates, not time intervals of 24 hours. Strict yyyy-MM-dd mirrors bd6 LocalDate.parse.
const MIN: i64 = -719162;
const MAX: i64 = 2932896;
pub fn epoch_day(text: &str) -> Option<i64> {
    if !valid_date(text) {
        return None;
    }
    let year: i64 = text.get(0..4)?.parse().ok()?;
    let m: i64 = text.get(5..7)?.parse().ok()?;
    let d: i64 = text.get(8..10)?.parse().ok()?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let prev = year - 1;
    let prefix = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][(m - 1) as usize];
    Some(
        365 * prev + prev / 4 - prev / 100 + prev / 400 + prefix + i64::from(m > 2 && leap) + d
            - 1
            - 719162,
    )
}
fn valid_date(s: &str) -> bool {
    if s.len() != 10 || !s.is_ascii() {
        return false;
    }
    let p = s.as_bytes();
    if p[4] != b'-'
        || p[7] != b'-'
        || !s
            .bytes()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return false;
    }
    let y: i32 = s[..4].parse().unwrap_or(0);
    let m: u8 = s[5..7].parse().unwrap_or(0);
    let d: u8 = s[8..].parse().unwrap_or(0);
    let max = match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    y > 0 && d > 0 && d <= max
}
pub fn agrees_with_weekday(day: i64, weekday: u8) -> bool {
    (MIN..=MAX).contains(&day) && (day + 3).rem_euclid(7) + 1 == i64::from(weekday)
}
pub fn countdown(today: i64, exam: &str) -> Option<String> {
    if !(MIN..=MAX).contains(&today) {
        return None;
    }
    let days = epoch_day(exam)? - today;
    Some(match days {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 => "1 day ago".into(),
        n if n < 0 => format!("{} days ago", -n),
        n => format!("In {n} days"),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_gregorian_dates_and_weekdays() {
        assert_eq!(epoch_day("0001-01-01"), Some(MIN));
        assert_eq!(epoch_day("9999-12-31"), Some(MAX));
        assert_eq!(epoch_day("1970-01-01"), Some(0));
        assert!(agrees_with_weekday(0, 4));
        assert!(agrees_with_weekday(-1, 3));
        assert!(!agrees_with_weekday(0, 5));
        for bad in [
            "",
            "2024-2-01",
            "1900-02-29",
            "2020-04-31",
            "0000-03-03",
            "Tomorrow",
        ] {
            assert_eq!(epoch_day(bad), None);
        }
    }
    #[test]
    fn leap_midnight_and_across_year() {
        let d = epoch_day("2024-02-29").unwrap();
        assert_eq!(countdown(d, "2024-02-28").as_deref(), Some("1 day ago"));
        assert_eq!(countdown(d, "2024-02-29").as_deref(), Some("Today"));
        assert_eq!(countdown(d, "2024-03-01").as_deref(), Some("Tomorrow"));
        assert_eq!(
            countdown(epoch_day("2023-12-31").unwrap(), "2024-01-02").as_deref(),
            Some("In 2 days")
        );
        assert!(countdown(i64::MAX, "2024-02-29").is_none());
    }
}
