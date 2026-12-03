//! Runs the built program the way the app will.

use std::process::Command;

#[test]
fn prints_its_version() {
    let out = Command::new(env!("CARGO_BIN_EXE_localsmith-core"))
        .arg("--version")
        .output()
        .expect("core runs");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "localsmith-core 0.1.0\n"
    );
}
