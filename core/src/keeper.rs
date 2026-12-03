//! The keeper: `localsmith-core keeper PROGRAM ARGS...`. The core starts it, holding its stdin.
//! It starts PROGRAM in a process group of its own and prints the program's number. When its
//! stdin closes, because the core let go or died, it ends the whole group: asked first, forced
//! after 5 seconds. macOS doesn't do this by itself, and a leftover model holds about 12 GB.
//! Commands' sandbox markers (docs/backend/1-RUNTIME.md section 1) come with commands, Stage 2.

use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const GRACE: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_millis(50);

pub fn main(args: &[String]) -> ExitCode {
    let Some((program, rest)) = args.split_first() else {
        eprintln!("keeper: usage: localsmith-core keeper PROGRAM ARGS...");
        return ExitCode::from(2);
    };
    let started = Command::new(program)
        .args(rest)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match started {
        Ok(c) => c,
        Err(e) => {
            eprintln!("keeper: can't start {program}: {e}");
            return ExitCode::from(3);
        }
    };
    let Some(pid) = Pid::from_raw(child.id() as i32) else {
        return ExitCode::from(3);
    };
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{}", child.id()).and_then(|_| out.flush());
    let (tx, core) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 64];
        while matches!(std::io::stdin().read(&mut buf), Ok(n) if n > 0) {}
        drop(tx);
    });
    let ended_itself = loop {
        if exited(pid) {
            break true;
        }
        if !matches!(core.recv_timeout(LOOK), Err(mpsc::RecvTimeoutError::Timeout)) {
            break false;
        }
    };
    end(pid, &mut child);
    ExitCode::from(if ended_itself { 0 } else { 1 })
}

/// True once the program has exited. It isn't reaped here, so its number stays taken.
fn exited(pid: Pid) -> bool {
    let how = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    matches!(waitid(WaitId::Pid(pid), how), Ok(Some(_)) | Err(_))
}

/// Ends the program's group, programs it started included. The program is reaped only at the
/// end, so until then its group number can't belong to anything else.
fn end(pid: Pid, child: &mut Child) {
    let _ = kill_process_group(pid, Signal::TERM);
    let asked = Instant::now();
    while !exited(pid) && asked.elapsed() < GRACE {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = kill_process_group(pid, Signal::KILL);
    let _ = child.wait();
}
