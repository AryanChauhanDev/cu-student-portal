#![cfg(unix)]
use super::*;
use crate::account_alias::bind_confirmed;
use cu_store::{AttendanceInput, ScopedStore, StoreSection};
use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf, time::Duration};

const RAW: &str = "Course Name\tCourse Code\tPresent\tTotal\nSynthetic Physics\tPHY101\t4\t5";

struct Temp(PathBuf);
impl Temp {
    fn private() -> Self {
        let nonce = crate::offline_session::next_nonce().unwrap();
        let dir = std::env::temp_dir().join(format!("cu-paste-denial-{}-{nonce}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn all_paste_deep_links_are_closed_including_exact_legacy_routes() {
    for url in [
        "https://cu-preview.invalid/action/manual-import",
        "https://cu-preview.invalid/action/manual-import-review",
        "https://cu-preview.invalid/action/manual-import-confirm",
        "https://cu-preview.invalid/action/manual-import-cancel",
        "https://cu-preview.invalid/action/manual-import?data=ignored",
        "https://cu-preview.invalid/action/manual-import-confirm#note",
        "https://cu-preview.invalid/action/manual-import-review/else",
        "https://students.cuchd.in/action/manual-import",
        "https://private@cu-preview.invalid/action/manual-import",
        "javascript:manual-import",
    ] {
        assert_eq!(local_paste_action(url), None);
    }
}

#[test]
fn locked_unlocked_and_expired_sessions_cannot_preview_or_confirm_any_local_input() {
    let temp = Temp::private();
    let alias = bind_confirmed(&temp.0, "TEST001").unwrap();
    let now = Instant::now();
    let mut legacy = ScopedStore::open_private(&temp.0, alias).unwrap();
    let mut official = ScopedStore::open_cuims_private(&temp.0, alias).unwrap();
    for s in [&mut legacy, &mut official] {
        s.commit_attendance(alias, &[("PHY101", AttendanceInput {
            name: "Original Physics", code: "PHY101", attended: 8, total: 10,
        })], 170).unwrap();
    }
    let mut unlocked = OfflineSession::new();
    let mut service = LocalPasteSession::new();
    let stale = PasteReviewToken::from_native(1).unwrap();
    let receipts = |s: &ScopedStore| (
        s.summaries(alias).unwrap(),
        s.section_observation(alias, StoreSection::Attendance).unwrap(),
    );
    let legacy_before = receipts(&legacy);
    let official_before = receipts(&official);
    let mut check = |s: &mut OfflineSession, timestamp| {
        for section in Section::ALL {
            for text in [RAW, "", "UID\tPassword\nSynthetic\tnever-copy"] {
                assert!(matches!(
                    service.review(s, &temp.0, timestamp, section, text),
                    Err(LocalPasteError::CuimsOnly)
                ));
            }
        }
        assert_eq!(service.confirm(s, &temp.0, timestamp, stale, 180), Err(LocalPasteError::CuimsOnly));
    };
    check(&mut unlocked, now);
    let challenge = unlocked.request(now).unwrap();
    assert_eq!(
        unlocked.accept_verified_unlock(challenge, &temp.0, now),
        Err(crate::offline_session::OfflineError::PinSetupRequired)
    );
    unlocked.skip_pin_setup(&temp.0, challenge, now).unwrap();
    check(&mut unlocked, now);
    check(&mut unlocked, now + Duration::from_secs(61));
    assert_eq!(receipts(&legacy), legacy_before);
    assert_eq!(receipts(&official), official_before);
}

#[test]
fn arbitrary_user_input_and_stale_tokens_do_not_create_new_namespace() {
    let temp = Temp::private();
    let now = Instant::now();
    let mut session = OfflineSession::new();
    let mut retired = LocalPasteSession::new();
    let token = PasteReviewToken::from_native(i64::MAX as u64).unwrap();
    let large = "x".repeat(MAX_PASTE_BYTES + 1);
    assert!(matches!(
        retired.review(&mut session, &temp.0, now, Section::Attendance, &large),
        Err(LocalPasteError::CuimsOnly)
    ));
    assert_eq!(
        retired.confirm(&mut session, &temp.0, now, token, -1),
        Err(LocalPasteError::CuimsOnly)
    );
    assert!(fs::read_dir(&temp.0).unwrap().next().is_none());
}
