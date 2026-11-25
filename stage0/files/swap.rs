// Stage 0 throwaway: does saving by swap keep every promise in docs/backend/2-FILES.md?
// Works only inside the folder it is given.
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::raw::{c_char, c_int, c_void};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::Duration;

extern "C" {
    fn renameatx_np(a: c_int, from: *const c_char, b: c_int, to: *const c_char, flags: u32) -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn fcopyfile(from: c_int, to: c_int, state: *mut c_void, flags: u32) -> c_int;
    fn getpid() -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
}
const CWD: c_int = -2;
const SWAP: u32 = 2;
const EXCL: u32 = 4;
const BARRIER: c_int = 85;
const METADATA: u32 = 1 | 2 | 4; // access rules, mode and times, tags

fn c(p: &Path) -> CString { CString::new(p.to_str().unwrap()).unwrap() }
fn rename(a: &Path, b: &Path, flags: u32) -> std::io::Result<()> {
    if unsafe { renameatx_np(CWD, c(a).as_ptr(), CWD, c(b).as_ptr(), flags) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}
fn read(p: &Path) -> std::io::Result<Vec<u8>> { let mut v = vec![]; File::open(p)?.read_to_end(&mut v)?; Ok(v) }
/// Stops the whole program by force at step `n`, as a crash would.
fn crash(n: u32) { if std::env::var("CRASH_AT").ok().and_then(|x| x.parse::<u32>().ok()) == Some(n) { unsafe { kill(getpid(), 9); } } }

#[derive(Debug, PartialEq)]
enum Done { Saved(PathBuf), Conflict }

fn put(p: &Path, body: &[u8]) -> std::io::Result<File> {
    let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(p)?;
    f.write_all(body)?;
    Ok(f)
}

/// The plan: write beside, swap, check what came out, swap back if it isn't what was approved.
/// The file that comes out IS the undo copy, so a late write to it can be noticed (see `late`).
fn edit(path: &Path, before: &[u8], after: &[u8], undo: &Path, id: u64) -> std::io::Result<Done> {
    crash(1);
    if read(path)? != before { return Ok(Done::Conflict); }
    crash(2);
    fs::write(undo.join(format!("{id}.start")), [&(before.len() as u64).to_le_bytes()[..], before, after].concat())?;
    File::open(undo.join(format!("{id}.start")))?.sync_all()?;
    crash(3);
    let tmp = path.with_file_name(format!(".localsmith-{id}"));
    let f = put(&tmp, &after[..after.len() / 2])?;
    crash(4);
    let mut f = f;
    f.write_all(&after[after.len() / 2..])?;
    if unsafe { fcopyfile(File::open(path)?.as_raw_fd(), f.as_raw_fd(), std::ptr::null_mut(), METADATA) } != 0 {
        let e = std::io::Error::last_os_error(); let _ = fs::remove_file(&tmp); return Err(e);
    }
    f.set_modified(std::time::SystemTime::now())?; // otherwise the old date comes too, and tools miss the change
    crash(5);
    if unsafe { fcntl(f.as_raw_fd(), BARRIER) } == -1 { f.sync_all()?; }
    crash(6);
    if let Err(e) = rename(&tmp, path, SWAP) { let _ = fs::remove_file(&tmp); return Err(e); }
    crash(7);
    let out = read(&tmp)?;
    if out == before {
        let keep = undo.join(format!("{id}.copy"));
        fs::rename(&tmp, &keep)?;
        crash(8);
        File::open(path.parent().unwrap())?.sync_all()?;
        fs::write(undo.join(format!("{id}.done")), b"")?;
        crash(9);
        return Ok(Done::Saved(keep));
    }
    // You saved in the gap: give it back.
    settle(path, &tmp, after, undo, id)?;
    fs::write(undo.join(format!("{id}.done")), b"")?;
    Ok(Done::Conflict)
}

/// `tmp` holds a newer save of yours; `path` should hold `expect`. Put yours on top.
/// If you save yet again meanwhile, that one comes out instead, so go round once more.
fn settle(path: &Path, tmp: &Path, expect: &[u8], undo: &Path, id: u64) -> std::io::Result<()> {
    let mut expect = expect.to_vec();
    for round in 0..100 {
        let newest = read(tmp)?;
        rename(tmp, path, SWAP)?;
        if read(tmp)? == expect {
            return if round == 0 { fs::remove_file(tmp) } else { fs::rename(tmp, undo.join(format!("{id}.yours"))) };
        }
        expect = newest;
    }
    Err(std::io::Error::other("kept changing"))
}

/// A program that had the old file open may write to it after the swap. Put that save back.
fn late(path: &Path, keep: &Path, before: &[u8], after: &[u8], undo: &Path, id: u64) -> std::io::Result<bool> {
    let now = read(keep)?;
    if now == before { return Ok(false); }
    let t = path.with_file_name(format!(".localsmith-late-{id}"));
    put(&t, &now)?.sync_all()?;
    rename(&t, path, SWAP)?;
    if read(&t)? == after { fs::remove_file(&t)?; } else { settle(path, &t, &now, undo, id)?; } // you saved again since: that stays
    Ok(true)
}

fn num(b: &[u8]) -> Option<u64> { let s = std::str::from_utf8(b).ok()?; let l = s.lines().next()?; if !s.ends_with('\n') { return None; } l.strip_prefix("save ")?.parse().ok() }
fn body(n: u64) -> Vec<u8> { format!("save {n}\n{}end\n", "some text that fills the file\n".repeat(40)).into_bytes() }
fn whole(b: &[u8]) -> bool { b.windows(4).any(|w| w == b"end\n") }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = PathBuf::from(&a[2]);
    assert!(a[2].starts_with("/private/tmp/localsmith-s0.") || a[2].starts_with("/Volumes/localsmith-s0") || a[2].starts_with("/Volumes/LSTEST0/"), "only inside the test folder");
    let file = dir.join("cart.py");
    let undo = dir.join("undo");
    let _ = fs::create_dir_all(&undo);
    match a[1].as_str() {
        // saver <dir> <how> <count>: another program saving quickly
        "saver" => {
            let (how, n) = (a[3].as_str(), a[4].parse::<u64>().unwrap());
            let (mut lost, mut x) = (0, 12345u64);
            for i in 1..=n {
                if how == "replace" { let t = dir.join(".editor"); fs::write(&t, body(i)).unwrap(); fs::rename(&t, &file).unwrap(); }
                else { let mut f = OpenOptions::new().write(true).truncate(true).create(true).open(&file).unwrap();
                       let b = body(i); f.write_all(&b[..b.len() / 2]).unwrap();
                       if i % 7 == 0 { std::thread::sleep(Duration::from_micros(300)); }
                       f.write_all(&b[b.len() / 2..]).unwrap(); }
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                std::thread::sleep(Duration::from_micros((x >> 33) % 400));
                if i % 50 == 0 {                       // pause, let everything settle, then look
                    std::thread::sleep(Duration::from_millis(400));
                    let seen = read(&file).ok().and_then(|b| num(&b));
                    if seen != Some(i) { lost += 1; println!("lost: saved {i}, found {seen:?}"); }
                }
            }
            fs::write(dir.join("stop"), b"").unwrap();
            println!("saver {how}: {n} saves, lost {lost}");
            exit((lost > 0) as i32)
        }
        // agent <dir>: edits the same file as fast as it can
        "agent" => {
            let (mut id, mut saved, mut conflict, mut lates, mut errs) = (0u64, 0, 0, 0, 0);
            while !dir.join("stop").exists() {
                let Ok(b) = read(&file) else { continue };
                if num(&b).is_none() || !whole(&b) || b.len() > 60_000 { continue; }
                let mut after = b.clone(); after.extend_from_slice(format!("agent {id}\n").as_bytes());
                id += 1;
                match edit(&file, &b, &after, &undo, id) {
                    Ok(Done::Saved(k)) => {
                        saved += 1;
                        std::thread::sleep(Duration::from_millis(100)); // the rule: look for a late write before the next edit
                        match late(&file, &k, &b, &after, &undo, id) { Ok(true) => lates += 1, Ok(false) => {}, Err(_) => errs += 1 }
                    }
                    Ok(Done::Conflict) => conflict += 1,
                    Err(_) => errs += 1,
                }
                std::thread::sleep(Duration::from_micros(500));
            }
            println!("agent: {saved} saved, {conflict} conflicts given back, {lates} late saves put back, {errs} errors");
        }
        "once" => { // one edit from the file "before" to the file "after"
            let (b, af) = (fs::read(dir.join("before")).unwrap(), fs::read(dir.join("after")).unwrap());
            match edit(&file, &b, &af, &undo, 1) { Ok(d) => println!("{d:?}"), Err(e) => { println!("error {:?} {e}", e.raw_os_error()); exit(3) } }
        }
        "recover" => { // what the core would say after a crash
            let (b, af, now) = (fs::read(dir.join("before")).unwrap(), fs::read(dir.join("after")).unwrap(), fs::read(&file).unwrap());
            let (started, done) = (undo.join("1.start").exists(), undo.join("1.done").exists());
            let tmp = dir.join(".localsmith-1");
            if now == af && !undo.join("1.copy").exists() && tmp.exists() && fs::read(&tmp).unwrap() == b { fs::rename(&tmp, undo.join("1.copy")).unwrap(); }
            else if tmp.exists() && now == b { fs::remove_file(&tmp).unwrap(); }
            let say = if now == b { "didn't happen" } else if now == af { "happened" } else { "BROKEN" };
            let undo_ok = now == b || fs::read(undo.join("1.copy")).map(|x| x == b).unwrap_or(false);
            println!("{say}, undo {}, leftovers {}, recorded start {started} done {done}", if undo_ok { "ok" } else { "MISSING" }, tmp.exists());
            exit((say == "BROKEN" || !undo_ok || tmp.exists()) as i32)
        }
        // holdsave <dir> <ms>: an editor that opened the file earlier and writes later
        "holdsave" => {
            let mut f = OpenOptions::new().write(true).open(&file).unwrap();
            fs::write(dir.join("held"), b"").unwrap();
            while !dir.join("swapped").exists() { std::thread::sleep(Duration::from_millis(1)); }
            std::thread::sleep(Duration::from_millis(a[3].parse().unwrap()));
            f.set_len(0).unwrap();
            f.write_all(b"my late save\n").unwrap();
        }
        // latetest <dir>: edit, then look for late writes at 0.1 s and when the task ends
        "latetest" => {
            while !dir.join("held").exists() { std::thread::sleep(Duration::from_millis(1)); }
            let (b, af) = (fs::read(dir.join("before")).unwrap(), fs::read(dir.join("after")).unwrap());
            let Done::Saved(k) = edit(&file, &b, &af, &undo, 1).unwrap() else { panic!("conflict") };
            fs::write(dir.join("swapped"), b"").unwrap();
            std::thread::sleep(Duration::from_millis(100));
            let first = late(&file, &k, &b, &af, &undo, 1).unwrap();
            std::thread::sleep(Duration::from_millis(900)); // the task goes on, then ends
            let end = !first && late(&file, &k, &b, &af, &undo, 2).unwrap();
            println!("found at 0.1 s: {first}, found at the end: {end}");
        }
        "create" => { // create only if nothing is there
            let t = dir.join(format!(".new-{}", a[3])); put(&t, a[3].as_bytes()).unwrap();
            match rename(&t, &dir.join("new.txt"), EXCL) { Ok(()) => println!("won {}", a[3]), Err(_) => { let _ = fs::remove_file(&t); } }
        }
        _ => exit(2),
    }
}
