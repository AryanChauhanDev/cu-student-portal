//! Synthetic, self-contained fixture generator; accepts no paths or credentials.
use cu_store::{AttendanceInput, ScopedStore};
fn main() {
    let p = std::env::temp_dir().join(format!("cu-jca-synthetic-{}", std::process::id()));
    std::fs::create_dir(&p).unwrap();
    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let t = Fixture(p);
    let b = [4; 16];
    let mut db = ScopedStore::open_private(&t.0, b).unwrap();
    db.commit_attendance(
        b,
        &[(
            "synthetic",
            AttendanceInput {
                name: "Rust fixture only",
                code: "FOO",
                attended: 2,
                total: 4,
            },
        )],
        1,
    )
    .unwrap();
    println!(
        "{}",
        db.export_encrypted_backup(b, "Synthetic fixture 🔐 only", 2)
            .unwrap()
    );
}
