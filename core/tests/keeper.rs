//! The keeper, run as the core runs it: holding its stdin, with a program to keep.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn keep(program: &[&str]) -> (Child, u32) {
    let mut keeper = Command::new(env!("CARGO_BIN_EXE_localsmith-core"))
        .arg("keeper")
        .args(program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(keeper.stdout.take().unwrap()).read_line(&mut line).unwrap();
    (keeper, line.trim().parse().unwrap())
}

/// True while any program in the group is alive.
fn group_alive(pgid: u32) -> bool {
    Command::new("kill").args(["-0", "--", &format!("-{pgid}")]).stderr(Stdio::null()).status().unwrap().success()
}

/// Closes the keeper's stdin, as the core dying does, and times how long until the group is gone.
fn let_go(mut keeper: Child, pgid: u32) -> (Duration, i32) {
    assert!(group_alive(pgid));
    let t = Instant::now();
    drop(keeper.stdin.take());
    let code = keeper.wait().unwrap().code().unwrap();
    while group_alive(pgid) && t.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!group_alive(pgid), "left behind");
    (t.elapsed(), code)
}

#[test]
fn ends_the_program_when_the_core_lets_go() {
    let (keeper, pid) = keep(&["sleep", "1000"]);
    let (took, code) = let_go(keeper, pid);
    println!("sleep ended in {took:?}");
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert_eq!(code, 1);
}

#[test]
fn ends_programs_the_program_started() {
    let (keeper, pid) = keep(&["sh", "-c", "sleep 1000 & sleep 1000 & wait"]);
    std::thread::sleep(Duration::from_millis(200));
    let (took, _) = let_go(keeper, pid);
    assert!(took < Duration::from_secs(1), "{took:?}");
}

#[test]
fn forces_a_program_that_ignores_being_asked() {
    let (keeper, pid) = keep(&["sh", "-c", "trap '' TERM; while :; do sleep 0.05; done"]);
    std::thread::sleep(Duration::from_millis(200));
    let (took, _) = let_go(keeper, pid);
    println!("forced after {took:?}");
    assert!(took >= Duration::from_secs(5) && took < Duration::from_secs(6), "{took:?}");
}

#[test]
fn a_program_that_ends_by_itself_ends_the_keeper() {
    let (mut keeper, pid) = keep(&["sh", "-c", "exit 0"]);
    let _held = keeper.stdin.take(); // wait() would close it, which means "the core let go"
    assert_eq!(keeper.wait().unwrap().code(), Some(0));
    assert!(!group_alive(pid));
}

#[test]
fn a_program_that_cant_start_is_reported() {
    let out =
        Command::new(env!("CARGO_BIN_EXE_localsmith-core")).args(["keeper", "/no/such/program"]).output().unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&out.stderr).contains("can't start"));
}
