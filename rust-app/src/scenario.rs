//! Script-free local projection of one's attendance. Only unsigned counts and a
//! target enter this view; it never touches a personal database or CUIMS.
use crate::academics::{Attendance, Required};

const FORM: &str = r#"<p>Compare your current attendance with a hypothetical plan. This does not change attendance or save these totals.</p>
<form method="get" action="/screen/scenario">
<label for="a">Current classes attended</label><input id="a" name="attended" type="number" min="0" max="999999" step="1" required>
<label for="n">Current classes held</label><input id="n" name="total" type="number" min="0" max="999999" step="1" required>
<label for="miss">Future classes to miss</label><input id="miss" name="miss" type="number" min="0" max="999999" step="1" value="0" required>
<label for="attend">Future classes to attend</label><input id="attend" name="attend" type="number" min="0" max="999999" step="1" value="0" required>
<label for="t">Target attendance (%)</label><input id="t" name="target" type="number" min="1" max="100" step="1" value="75" required>
<button type="submit">Compare plan</button></form><a href="/screen/forecast">Back to attendance forecast</a>"#;

fn projection(s: &str) -> Option<String> {
    if s.len() > 90 {
        return None;
    }
    let mut f = [None; 5];
    for part in s.split('&') {
        let (k, v) = part.split_once('=')?;
        let i = ["attended", "total", "miss", "attend", "target"]
            .iter()
            .position(|x| *x == k)?;
        if !(1..=6).contains(&v.len())
            || !v.bytes().all(|b| b.is_ascii_digit())
            || f[i].replace(v.parse::<u32>().ok()?).is_some()
        {
            return None;
        }
    }
    let current = Attendance::new(f[0]?, f[1]?).ok()?;
    let next = current.after(f[2]?, f[3]?).ok()?;
    let target: u8 = f[4]?.try_into().ok()?;
    let forecast = next.forecast(target).ok()?;
    let label = |a: Attendance| {
        a.percentage()
            .map(|v| format!("{v:.1}% ({}/{})", a.attended(), a.total()))
            .unwrap_or_else(|| "Unavailable (no classes held)".into())
    };
    let target_msg = if next.total() == 0 {
        "No projected classes; target not assessed.".into()
    } else {
        match forecast.must_attend {
        Required::Classes(0) => format!("The projected totals meet {target}%. You could miss {} more classes while meeting the target.",forecast.can_miss),
        Required::Classes(k) => format!("Projected totals are below {target}%. Attend {k} further consecutive classes to reach the target."),
        Required::Unreachable => "A 100% target is not reachable from these totals.".into(),
    }
    };
    Some(format!(
        "Current: {}. Projected: {}. {target_msg}",
        label(current),
        label(next)
    ))
}
/// Returns a trusted fragment with numeric substitutions only. Invalid values
/// are not echoed. The canonical Java policy independently restricts this route.
pub fn fragment(route: &str) -> Option<String> {
    if route == "scenario" {
        return Some(FORM.into());
    }
    let query = route.strip_prefix("scenario?")?;
    let result=projection(query).unwrap_or_else(||"Invalid plan. Enter five whole numbers, a target from 1 to 100, and no more attended than held.".into());
    Some(format!(r#"<output role="status">{result}</output>{FORM}"#))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projects_before_and_after_and_never_calls_saved_result_official() {
        let out = fragment("scenario?target=75&miss=2&attend=1&attended=8&total=10").unwrap();
        assert!(out.contains("Current: 80.0% (8/10). Projected: 69.2% (9/13)."));
        assert!(out.contains("Attend 3 further"));
        assert!(!out.contains("official result"));
    }
    #[test]
    fn exact_threshold_and_missing_are_distinct() {
        assert!(projection("attended=1&total=2&miss=0&attend=2&target=75")
            .unwrap()
            .contains("meet 75%"));
        assert!(projection("attended=0&total=0&miss=0&attend=0&target=75")
            .unwrap()
            .contains("not assessed"));
        assert!(projection("attended=0&total=1&miss=0&attend=0&target=100")
            .unwrap()
            .contains("not reachable"));
    }
    #[test]
    fn invalid_route_or_query_cannot_echo_other_data() {
        for x in [
            "attended=3&total=2&miss=0&attend=0&target=75",
            "attended=0&total=2&miss=0&attend=0&target=0",
            "attended=0&total=2&miss=0&attend=0&target=75&target=70",
            "attended=0&total=2&miss=0&attend=0",
            "attended=0&total=2&miss=0&attend=0&target=75&student=NEVER_ECHO",
        ] {
            let body = fragment(&format!("scenario?{x}")).unwrap();
            assert!(body.contains("Invalid plan"));
            assert!(!body.contains("NEVER_ECHO"));
        }
        assert!(fragment("not-scenario").is_none());
    }
}
