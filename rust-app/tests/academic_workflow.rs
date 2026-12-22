use cu_portal::{
    academics::{Attendance, Required},
    attendance_review::{review_pasted_tsv, AttendanceEvidence},
};
/// User-facing import review -> prediction logic. A percent-only observation must
/// not create synthetic attendance counts, even when a neighboring row is valid.
#[test]
fn paste_review_forecast_workflow_does_not_change_official_counts() {
    let review=review_pasted_tsv("Subject Name\tCourse Code\tPresent\tTotal\tAttendance %\nNetworks\tCS201\t27\t34\t79.4%\nSignals\t\t\t\t79.4%").unwrap();
    assert_eq!(review.rejected, 0);
    let AttendanceEvidence::Counts {
        observed,
        percent_mismatch,
        ..
    } = review.rows[0].evidence
    else {
        panic!("expected counts")
    };
    assert!(!percent_mismatch);
    assert_eq!(observed.forecast(75).unwrap().can_miss, 2);
    assert_eq!(
        observed
            .after(3, 0)
            .unwrap()
            .forecast(75)
            .unwrap()
            .must_attend,
        Required::Classes(3)
    );
    assert_eq!(observed, Attendance::new(27, 34).unwrap());
    assert_eq!(
        review.rows[1].evidence,
        AttendanceEvidence::PercentOnly(79.4)
    );
    assert_eq!(review.rows[1].code, None);
}
