//! Course-specific attendance thresholds published by the pinned bd6 build.
//! Calculated targets describe a plan; they never write CUIMS attendance.

/// Subject title + code are inspected, matching bd6 training-course aliases.
/// Whitespace matching permits both "Communication Skills" and "SoftSkills".
pub fn is_professional_development(title: &str, code: &str) -> bool {
    let text = format!("{title} {code}").to_lowercase();
    let parts: Vec<_> = text
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .collect();
    if parts.contains(&"dcpd") {
        return true;
    }
    if text.contains("aptitude") {
        return true;
    }
    [
        ("soft", "skill"),
        ("personality", "development"),
        ("communication", "skill"),
        ("career", "skill"),
        ("career", "development"),
    ]
    .iter()
    .any(|(a, b)| {
        text.match_indices(a)
            .any(|(i, x)| text[i + x.len()..].trim_start().starts_with(b))
    })
}
/// Explicitly distinguish invalid saved preferences from a percentage target.
pub fn target_for(title: &str, code: &str, basic: u8, override_value: Option<u8>) -> Option<u8> {
    let value = override_value.unwrap_or_else(|| {
        if is_professional_development(title, code) {
            90
        } else {
            basic
        }
    });
    (1..=100).contains(&value).then_some(value)
}
/// Equal weight per subject (radar), not a pooled class count. Missing inputs
/// don't masquerade as zero; an observed 0 among nonempty records still counts.
pub fn observed_radar_percent(percents: &[Option<f64>]) -> Option<f64> {
    if percents.is_empty() {
        return None;
    }
    let mut sum = 0.0;
    for &value in percents {
        let v = value?;
        if !v.is_finite() || !(0.0..=100.0).contains(&v) {
            return None;
        }
        sum += v
    }
    Some(sum / percents.len() as f64)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aliases_match_reference_and_course_codes_do_not_cause_unrelated_matches() {
        for (s, c) in [
            ("Career Development", ""),
            ("SOFTSKILL", ""),
            ("Design", "DCPD-231"),
            ("Self aptitude", ""),
            ("Communication Skills", ""),
            ("Personality development", ""),
            ("Career Skills", ""),
        ] {
            assert_eq!(target_for(s, c, 75, None), Some(90))
        }
        for (s, c) in [
            ("Algorithms", "ADCPDX"),
            ("Design", "DCPD_27"),
            ("Pure math", ""),
            ("Aptit ude", ""),
            ("so ft skills", ""),
        ] {
            assert_eq!(target_for(s, c, 80, None), Some(80))
        }
        assert_eq!(target_for("DCPD", "", 75, Some(82)), Some(82));
        assert_eq!(target_for("Math", "", 75, Some(0)), None);
    }
    #[test]
    fn radar_never_confuses_missing_and_zero() {
        assert_eq!(observed_radar_percent(&[]), None);
        assert_eq!(observed_radar_percent(&[Some(90.), Some(0.)]), Some(45.));
        assert_eq!(observed_radar_percent(&[Some(50.), None]), None);
        assert_eq!(observed_radar_percent(&[Some(f64::INFINITY)]), None);
    }
}
