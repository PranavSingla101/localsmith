// Stage 0 throwaway: can a keeper end EVERYTHING a sandboxed command started?
//
// How it recognises its own: each command's sandbox may write one private
// marker file that nothing else on the Mac is sandboxed into, and that the command
// can't delete, rename or replace. So a program is ours if it is sandboxed AND may
// write that marker AND may not write the one beside it. The sandbox
// is inherited and can't be dropped, so hiding (new session, new name, cleared
// environment) doesn't help. It never looks at names.
use std::ffi::CString;
use std::io::Read;
use std::os::raw::{c_char, c_int, c_void};
use std::os::unix::process::CommandExt;
use std::process::{exit, Command, Stdio};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
use std::time::{Duration, Instant};

extern "C" {
    fn sandbox_check(pid: c_int, op: *const c_char, kind: c_int, ...) -> c_int;
    fn proc_listpids(kind: u32, info: u32, buf: *mut c_void, size: c_int) -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn getuid() -> u32;
    fn setsid() -> c_int;
    fn getpid() -> c_int;
    fn proc_pidinfo(pid: c_int, kind: c_int, arg: u64, buf: *mut c_void, size: c_int) -> c_int;
}
const UID_ONLY: u32 = 4;
const PATH: c_int = 1;
const QUIET: c_int = 0x4000_0000;

/// macOS's own number for a program. It only goes up and is never reused, unlike a pid.
/// 0 means it couldn't be read, so that program is never touched.
fn unique(p: c_int) -> u64 {
    let mut b = [0u64; 7];
    let n = unsafe { proc_pidinfo(p, 17, 1, b.as_mut_ptr() as *mut c_void, 56) };
    if n == 56 { b[2] } else { 0 }
}

fn all() -> Vec<c_int> {
    let mut buf = vec![0 as c_int; 16384];
    let n = unsafe { proc_listpids(UID_ONLY, getuid(), buf.as_mut_ptr() as *mut c_void, (buf.len() * 4) as c_int) };
    if n <= 0 { return vec![]; }
    buf.truncate(n as usize / 4);
    buf
}

/// The two-sided rule: sandboxed, may write our marker, may not write the one beside it.
/// Loosely sandboxed macOS services may write both.
struct Rule { marker: CString, beside: CString, op: CString }
impl Rule {
    fn new(work: &str) -> Rule { Rule::with(work, "-marker") }
    /// `at` is "-marker" now; test 4 used "/marker", kept only to compare the two.
    fn with(work: &str, at: &str) -> Rule {
        Rule { marker: CString::new(format!("{work}{at}")).unwrap(), beside: CString::new(format!("{work}-beside/marker")).unwrap(), op: CString::new("file-write-data").unwrap() }
    }
    fn ours(&self, p: c_int) -> bool {
        p > 1 && p != unsafe { getpid() } && unsafe {
            sandbox_check(p, std::ptr::null(), 0) == 1
                && sandbox_check(p, self.op.as_ptr(), PATH | QUIET, self.marker.as_ptr()) == 0
                && sandbox_check(p, self.op.as_ptr(), PATH | QUIET, self.beside.as_ptr()) == 1
        }
    }
}
fn ours(work: &str) -> Vec<c_int> { let r = Rule::new(work); all().into_iter().filter(|&p| r.ours(p)).collect() }

/// Look without pause, newest first, and only at programs newer than the command.
/// Freeze each one the moment it's found, so it can't replace itself, then end it.
/// Stop when nothing has appeared for a quarter of a second.
fn sweep(work: &str, since: u64) -> (usize, bool) {
    let rule = Rule::new(work);
    let (mut ended, start, mut quiet) = (0, Instant::now(), Instant::now());
    while quiet.elapsed() < Duration::from_millis(250) && start.elapsed() < Duration::from_secs(5) {
        let mut new: Vec<(u64, c_int)> = all().into_iter().map(|p| (unique(p), p)).filter(|x| x.0 > since).collect();
        new.sort_unstable_by(|a, b| b.cmp(a));
        for (u, p) in new {
            if !rule.ours(p) || unique(p) != u { continue; }
            unsafe { kill(p, 17); } // SIGSTOP
            if unique(p) == u && rule.ours(p) { unsafe { kill(p, 9); } ended += 1; quiet = Instant::now(); }
            else { unsafe { kill(p, 19); } } // SIGCONT: not ours after all, never leave it frozen
        }
    }
    (ended, quiet.elapsed() >= Duration::from_millis(250))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("list") => for p in ours(&a[2]) { println!("{p}") },
        Some("old") => { let r = Rule::with(&a[2], "/marker"); for p in all().into_iter().filter(|&p| r.ours(p)) { println!("{p}") } }
        Some("sweep") => { let since: u64 = a[3].parse().unwrap(); assert!(since > 0, "no starting number: nothing ended"); let (n, ok) = sweep(&a[2], since); println!("ended {n} clean {ok}"); exit(!ok as i32) }
        // run <work> <seconds> <program> <args…>   (stdin is the pipe from the core)
        Some("run") => {
            let (work, secs) = (a[2].clone(), a[3].parse::<u64>().unwrap());
            let before = ours(&work);
            if !before.is_empty() { eprintln!("keeper: {} already match; refusing to start", before.len()); exit(4) }
            let since = unique(unsafe { getpid() });
            if since == 0 { eprintln!("keeper: no starting number; refusing to start"); exit(4) }
            std::fs::write(format!("{work}/../since"), since.to_string()).unwrap(); // for the core, if this keeper dies
            let mut c = Command::new(&a[4]);
            c.args(&a[5..]).stdin(Stdio::null());
            unsafe { c.pre_exec(|| { setsid(); Ok(()) }); }
            let mut child = c.spawn().expect("start");
            let core_gone = Arc::new(AtomicBool::new(false));
            let flag = core_gone.clone();
            std::thread::spawn(move || { let mut b = [0u8; 64]; while matches!(std::io::stdin().read(&mut b), Ok(n) if n > 0) {} flag.store(true, Ordering::SeqCst); });
            let t = Instant::now();
            let why = loop {
                if let Ok(Some(_)) = child.try_wait() { break "finished"; }
                if core_gone.load(Ordering::SeqCst) { break "core gone"; }
                if t.elapsed() > Duration::from_secs(secs) { break "time limit"; }
                std::thread::sleep(Duration::from_millis(20));
            };
            let t = Instant::now();
            let (n, ok) = sweep(&work, since);
            let _ = child.kill(); let _ = child.wait();
            eprintln!("keeper: {why}, ended {n}, clean {ok}, {} ms", t.elapsed().as_millis());
            exit(!ok as i32)
        }
        _ => { eprintln!("list|sweep|run"); exit(2) }
    }
}
