// Stage 0's keeper, used to score the evals: the one that passed run 5, plus limits, a report file, and (27 Nov, not run yet) a disk limit.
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
    fn setrlimit(what: c_int, lim: *const [u64; 2]) -> c_int;
    fn proc_pid_rusage(pid: c_int, kind: c_int, buf: *mut u64) -> c_int;
    fn proc_pidinfo(pid: c_int, kind: c_int, arg: u64, buf: *mut c_void, size: c_int) -> c_int;
    fn statfs(path: *const c_char, buf: *mut u8) -> c_int;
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

/// Memory of one program in MB, compressed memory included (the same number Activity Monitor shows).
fn mb(p: c_int) -> u64 {
    let mut b = [0u64; 64];
    if unsafe { proc_pid_rusage(p, 4, b.as_mut_ptr()) } == 0 { b[9] >> 20 } else { 0 }
}

/// Free space for ordinary programs on the disk holding `path`, in MB. None if it can't be read.
/// macOS's struct statfs: f_bsize is a u32 at 0, f_bavail a u64 at 24 (2,168 bytes in all).
fn free_mb(path: &str) -> Option<u64> {
    let (p, mut b) = (CString::new(path).ok()?, vec![0u8; 4096]);
    if unsafe { statfs(p.as_ptr(), b.as_mut_ptr()) } != 0 { return None; }
    let (mut x, mut y) = ([0u8; 4], [0u8; 8]);
    x.copy_from_slice(&b[0..4]); y.copy_from_slice(&b[24..32]);
    let (bsize, avail) = (u32::from_ne_bytes(x) as u64, u64::from_ne_bytes(y));
    Some(avail * bsize >> 20)
}

/// Disk limits in MB: stop below `floor`, or when free space has fallen by `drop` since the start.
/// 5 GB and 10 GB, as in GUARDRAILS section 10. A test may set smaller ones; the command never sees them.
fn disk_limits() -> (u64, u64) {
    let v = std::env::var("LSM_KEEPER_DISK").unwrap_or_default();
    let n: Vec<u64> = v.split(',').filter_map(|x| x.parse().ok()).collect();
    if n.len() == 2 { (n[0], n[1]) } else { (5_000, 10_000) }
}

/// How many programs this user has started, the way macOS counts them for the brake.
fn started_by_me() -> u64 {
    let mut buf = vec![0 as c_int; 16384];
    let n = unsafe { proc_listpids(5, getuid(), buf.as_mut_ptr() as *mut c_void, (buf.len() * 4) as c_int) };
    (n.max(0) / 4) as u64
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
        Some("free") => match free_mb(&a[2]) { Some(m) => println!("{m}"), None => exit(1) },
        Some("number") => println!("{}", unique(a[2].parse().unwrap())),
        Some("sweep") => { let since: u64 = a[3].parse().unwrap(); assert!(since > 0, "no starting number: nothing ended"); let (n, ok) = sweep(&a[2], since); println!("ended {n} clean {ok}"); exit(!ok as i32) }
        // run <work> <seconds> <programs> <MB> <file MB> <extra programs the Mac may start> <program> <args…>
        Some("run") => {
            let (work, secs) = (a[2].clone(), a[3].parse::<u64>().unwrap());
            let n = |i: usize| a[i].parse::<u64>().unwrap();
            let (max_programs, max_mb, file, brake) = (n(4), n(5), n(6) << 20, n(7));
            // A hard brake the command can't raise, in case it starts programs faster than we look
            let room = started_by_me() + brake;
            let before = ours(&work);
            if !before.is_empty() { eprintln!("keeper: {} already match; refusing to start", before.len()); exit(4) }
            let since = unique(unsafe { getpid() });
            if since == 0 { eprintln!("keeper: no starting number; refusing to start"); exit(4) }
            std::fs::write(format!("{work}/../since"), since.to_string()).unwrap(); // for the core, if this keeper dies
            let (floor, drop) = disk_limits();
            let Some(start_free) = free_mb(&work) else { eprintln!("keeper: can't read free disk space; refusing to start"); exit(4) };
            let mut c = Command::new(&a[8]);
            c.args(&a[9..]).stdin(Stdio::null()).env_remove("LSM_KEEPER_DISK");
            unsafe { c.pre_exec(move || { setsid(); if setrlimit(1, &[file, file]) != 0 || setrlimit(7, &[room, room]) != 0 { return Err(std::io::Error::last_os_error()); } Ok(()) }); }
            let mut child = c.spawn().expect("start");
            let core_gone = Arc::new(AtomicBool::new(false));
            let flag = core_gone.clone();
            std::thread::spawn(move || { let mut b = [0u8; 64]; while matches!(std::io::stdin().read(&mut b), Ok(n) if n > 0) {} flag.store(true, Ordering::SeqCst); });
            let t = Instant::now();
            let (mut most, mut most_mb, mut code, mut least_free) = (0u64, 0u64, -1i32, start_free);
            let why = loop {
                if let Ok(Some(s)) = child.try_wait() { use std::os::unix::process::ExitStatusExt; code = s.code().unwrap_or(-s.signal().unwrap_or(99)); break "finished"; }
                if core_gone.load(Ordering::SeqCst) { break "core gone"; }
                if t.elapsed() > Duration::from_secs(secs) { break "time limit"; }
                let mine = ours(&work);
                let used = mine.iter().map(|&p| mb(p)).sum::<u64>();
                most = most.max(mine.len() as u64); most_mb = most_mb.max(used);
                if mine.len() as u64 > max_programs { break "too many programs"; }
                if used > max_mb { break "too much memory"; }
                match free_mb(&work) {
                    None => break "disk unreadable",
                    Some(f) => { least_free = least_free.min(f); if f < floor { break "too little disk"; } if start_free.saturating_sub(f) > drop { break "too much disk"; } }
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            let (n, ok) = sweep(&work, since);
            let _ = child.kill(); let _ = child.wait();
            // The report goes to a file beside WORK that the command can't write
            std::fs::write(format!("{work}-report"), format!("{{\"why\":\"{why}\",\"code\":{code},\"ended\":{n},\"clean\":{ok},\"programs\":{most},\"mb\":{most_mb},\"disk_used_mb\":{}}}", start_free.saturating_sub(least_free))).unwrap();
            exit(!ok as i32)
        }
        _ => { eprintln!("list|sweep|run"); exit(2) }
    }
}
