//! Runs the built program the way the app will.

use std::process::Command;

#[test]
fn prints_its_version() {
    let out = Command::new(env!("CARGO_BIN_EXE_localsmith-core")).arg("--version").output().expect("core runs");
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "localsmith-core 0.1.0\n");
}

#[test]
fn checked_saves_a_score_only_for_a_saved_model_and_a_sane_count() {
    let home = std::env::temp_dir().join(format!("lsm-cli-{}", std::process::id()));
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_localsmith-core")).args(args).env("LOCALSMITH_HOME", &home).output().unwrap()
    };
    let unsaved = run(&["checked", "nope", "2", "3"]);
    assert!(!unsaved.status.success() && String::from_utf8_lossy(&unsaved.stderr).contains("isn't saved"));
    let wrong = run(&["checked", "nope", "4", "3"]);
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("passed must be 0 to of"));
    let _ = std::fs::remove_dir_all(&home);
}
