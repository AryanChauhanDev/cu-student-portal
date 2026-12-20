// High word = required classes, low word = safe absences. No JNI objects retained.
#[no_mangle]
pub extern "system" fn Java_com_aryan_custudentportal_domain_Forecast_compute(
    _env: *mut (), _receiver: *mut (), attended: i32, total: i32, target: i32,
) -> i64 {
    if total <= 0 || target <= 0 { return 0; }
    let (a, n, t) = (100 * attended as i64, total as i64, target as i64);
    let deficit = t * n - a;
    let need = if deficit <= 0 { 0 }
        else if t >= 100 { i32::MAX as i64 / 2 }
        else { ((deficit + 99 - t) / (100 - t)).min(i32::MAX as i64) };
    let spare = if t >= 100 { 0 } else { (a / t - n).clamp(0, i32::MAX as i64) };
    (need << 32) | spare
}
