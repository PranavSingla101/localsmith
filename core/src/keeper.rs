//! The keeper: `localsmith-core keeper PROGRAM ARGS...`. The core starts it, holding its stdin.
//! It starts PROGRAM in a process group of its own and prints the program's number. When its
//! stdin closes, because the core let go or died, it ends the whole group: asked first, forced
//! after 5 seconds. macOS doesn't do this by itself, and a leftover model holds about 12 GB.
//! Commands' sandbox markers come with commands, Stage 2. `start` is the core's side.

use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitCode, Stdio};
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
        .stderr(Stdio::inherit()) // the program's own words reach the core, for errors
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
    let (tx, core) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 64];
        while matches!(std::io::stdin().read(&mut buf), Ok(n) if n > 0) {}
        drop(tx);
    });
    let ended_itself = loop {
        if exited(pid) {
            break true;
        }
        if !matches!(core.recv_timeout(LOOK), Err(std::sync::mpsc::RecvTimeoutError::Timeout)) {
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

/// A program the core started under the keeper. Dropping it lets go, which ends the program.
pub struct Kept {
    keeper: Child,
    hold: Option<ChildStdin>,
    pub pid: u32,
    log: PathBuf,
}

/// Starts `program` under the keeper, with only `env` set, `dir` as its folder, its words in `log`.
pub fn start(program: &str, args: &[String], env: &[(&str, &Path)], dir: &Path, log: &Path) -> Result<Kept, String> {
    let built = concat!(env!("CARGO_MANIFEST_DIR"), "/target/debug/localsmith-core"); // tests run in a harness
    let me = if cfg!(test) { Ok(built.into()) } else { std::env::current_exe().map_err(|e| e.to_string()) };
    let mut c = Command::new(me?);
    c.arg("keeper").arg(program).args(args).env_clear().env("PATH", "/usr/bin:/bin").envs(env.iter().copied());
    let words = std::fs::File::create(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let c = c.current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(words);
    let mut keeper = c.spawn().map_err(|e| format!("the keeper didn't start: {e}"))?;
    let (mut line, out) = (String::new(), keeper.stdout.take());
    let _ = out.map(|o| BufReader::new(o).read_line(&mut line));
    let mut k = Kept { hold: keeper.stdin.take(), pid: line.trim().parse().unwrap_or(0), keeper, log: log.into() };
    if k.pid == 0 {
        let _ = k.keeper.wait();
        return Err(format!("the program didn't start: {}", k.tail()));
    }
    Ok(k)
}

impl Kept {
    /// The program's last words.
    pub fn tail(&self) -> String {
        let l = std::fs::read(&self.log).unwrap_or_default();
        String::from_utf8_lossy(&l[l.len().saturating_sub(600)..]).trim().to_string()
    }

    pub fn running(&mut self) -> bool {
        matches!(self.keeper.try_wait(), Ok(None))
    }

    /// Lets go and waits until the program and the keeper are gone: up to 5 s, then forced.
    pub fn end(mut self) -> Result<(), String> {
        drop(self.hold.take());
        self.keeper.wait().map(|_| ()).map_err(|e| e.to_string())
    }
}
