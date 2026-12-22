//! Script-free local projection of one's attendance. Only unsigned counts and a
//! target enter this view; it never touches a personal database or CUIMS.
use crate::academics::{Attendance, Required};

fn form(input: Option<[u32; 5]>) -> String {
    let value = |i: usize, default: &str| input.map(|row| row[i].to_string())
        .unwrap_or_else(|| default.to_owned());
    let attended = value(0, "");
    let total = value(1, "");
    let miss = value(2, "0");
    let attend = value(3, "0");
    let target = value(4, "75");
    format!(r#"<p class="quiet">Compare your current attendance with a hypothetical plan. This does not change attendance or save these totals.</p>
    <form class="estimate-form" method="get" action="/screen/scenario">
    <fieldset><legend><span class="estimate-step" aria-hidden="true">01</span> Current attendance</legend><div class="estimate-grid">
    <div><label for="a">Current classes attended</label><input id="a" name="attended" inputmode="numeric" type="number" min="0" max="999999" step="1" value="{attended}" required></div>
    <div><label for="n">Current classes held</label><input id="n" name="total" inputmode="numeric" type="number" min="0" max="999999" step="1" value="{total}" required></div>
    </div></fieldset>
    <fieldset><legend><span class="estimate-step" aria-hidden="true">02</span> Your plan</legend><div class="estimate-grid">
    <div><label for="miss">Future classes to miss</label><input id="miss" name="miss" inputmode="numeric" type="number" min="0" max="999999" step="1" value="{miss}" required></div>
    <div><label for="attend">Future classes to attend</label><input id="attend" name="attend" inputmode="numeric" type="number" min="0" max="999999" step="1" value="{attend}" required></div>
    </div></fieldset>
    <fieldset><legend><span class="estimate-step" aria-hidden="true">03</span> Your target</legend>
    <div class="estimate-target"><label for="t">Target attendance (%)</label><input id="t" name="target" inputmode="numeric" type="number" min="1" max="100" step="1" value="{target}" required></div></fieldset>
    <button type="submit">Compare plan</button></form>
    <nav class="tool-links" aria-label="Attendance tools"><a href="/screen/forecast">Back to attendance forecast</a></nav>"#)
}

fn fields(s: &str) -> Option<[u32; 5]> {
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
    Some([f[0]?, f[1]?, f[2]?, f[3]?, f[4]?])
}

fn projection([attended, total, miss, attend, target]: [u32; 5]) -> Option<String> {
    let current = Attendance::new(attended, total).ok()?;
    let next = current.after(miss, attend).ok()?;
    let target: u8 = target.try_into().ok()?;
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
        return Some(form(None));
    }
    let query = route.strip_prefix("scenario?")?;
    // Repopulate only the bounded integer fields, never raw URL content.
    let input = fields(query);
    let result = input.and_then(projection);
    let caption = if result.is_some() { "Your projection" } else { "Check your plan" };
    let result = result.unwrap_or_else(|| {
        "Invalid plan. Enter five whole numbers, a target from 1 to 100, and no more attended than held.".into()
    });
    let form = form(input);
    Some(format!(r#"<output class="estimate-result" role="status"><span class="entry-label">{caption}</span>{result}</output>{form}"#))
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
        assert!(projection([1, 2, 0, 2, 75])
            .unwrap()
            .contains("meet 75%"));
        assert!(projection([0, 0, 0, 0, 75])
            .unwrap()
            .contains("not assessed"));
        assert!(projection([0, 1, 0, 0, 100])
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
