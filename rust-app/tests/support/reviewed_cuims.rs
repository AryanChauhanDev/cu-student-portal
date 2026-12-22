//! Test-only encoding of explicitly identified, synthetic visible table rows.
//! This is not a live portal response or a substitute for native origin checks.
use cu_portal::sync::Section;
use serde_json::json;

pub const ORIGIN: &str = "https://students.cuchd.in";
pub const STUDENT: &str = "TEST001";

pub fn visible_fixture(
    section: Section,
    headers: &[&str],
    rows: &[&[&str]],
    semester: Option<&str>,
) -> String {
    assert_ne!(section, Section::Profile);
    json!({
        "ok": true,
        "origin": ORIGIN,
        "studentUid": STUDENT,
        "section": section.capture_key(),
        "selectedSemester": semester,
        "officialCgpa": null,
        "profile": [],
        "tables": [{"headers": headers, "rows": rows}],
        "truncated": false,
        "rejectedRows": 0
    })
    .to_string()
}
