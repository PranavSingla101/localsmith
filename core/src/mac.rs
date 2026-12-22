//! The only file with unsafe code: memory, process and folder facts from macOS. Each call is small,
//! checks the size macOS reports back, and gives None when it can't read something. `fit` decides
//! with those facts whether a model may load (Backend 3 section 4).
#![allow(unsafe_code)]

use crate::proto::Pressure;
use std::ffi::CString;
use std::mem::{MaybeUninit, size_of};
use std::os::unix::ffi::OsStrExt;

/// One value read with sysctlbyname, if macOS gives exactly the size asked for.
fn sysctl<T: Copy>(name: &str) -> Option<T> {
    let name = CString::new(name).ok()?;
    let mut value = MaybeUninit::<T>::zeroed();
    let mut len = size_of::<T>();
    // SAFETY: `value` has room for `len` bytes, and `len` is checked before the value is read.
    let ok = unsafe { libc::sysctlbyname(name.as_ptr(), value.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
    // SAFETY: macOS wrote exactly size_of::<T>() bytes, and T is plain data.
    (ok == 0 && len == size_of::<T>()).then(|| unsafe { value.assume_init() })
}

/// A sysctl count that macOS may give as 32 or 64 bits.
fn count(name: &str) -> Option<u64> {
    sysctl::<u64>(name).or_else(|| sysctl::<u32>(name).map(u64::from))
}

/// The Mac's memory now, in bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Memory {
    pub total: u64,
    /// What macOS can give without swapping: free, purgeable and cached file pages.
    pub can_free: u64,
    pub swap_used: u64,
    pub pressure: Pressure,
    /// The most the GPU may hold: the set limit, or macOS's default share of memory.
    pub gpu_limit: u64,
}

pub fn memory() -> Option<Memory> {
    let page = count("hw.pagesize")?;
    let pages = [
        "vm.page_free_count",
        "vm.page_purgeable_count",
        "vm.page_pageable_external_count",
        "vm.page_speculative_count",
    ];
    let can_free = pages.iter().map(|n| count(n)).sum::<Option<u64>>()? * page;
    let total = sysctl::<u64>("hw.memsize")?;
    let swap = sysctl::<libc::xsw_usage>("vm.swapusage")?;
    let pressure = match count("kern.memorystatus_vm_pressure_level")? {
        4 => Pressure::Critical,
        2 => Pressure::Warn,
        _ => Pressure::Normal,
    };
    // macOS lets the GPU use about two thirds of memory on Macs up to 36 GB, three quarters above.
    let set = count("iogpu.wired_limit_mb").unwrap_or(0) << 20;
    let default = if total <= 36 << 30 { total / 3 * 2 } else { total / 4 * 3 };
    Some(Memory { total, can_free, swap_used: swap.xsu_used, pressure, gpu_limit: if set > 0 { set } else { default } })
}

/// A program's memory as Activity Monitor counts it (its footprint), or None if it's gone.
pub fn footprint(pid: u32) -> Option<u64> {
    let mut info = MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the buffer is a whole rusage_info_v4, which is what RUSAGE_INFO_V4 writes.
    let ok = unsafe { libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V4, info.as_mut_ptr().cast()) };
    // SAFETY: macOS filled it in, as it returned 0.
    (ok == 0).then(|| unsafe { info.assume_init() }.ri_phys_footprint)
}

/// `proc_regionwithpathinfo` from <sys/proc_info.h>: one region, and its file's path if it maps one.
#[repr(C)]
struct RegionPath {
    head: [u32; 9], // protection, flags, offset, behaviour, wired count, tag
    pages_resident: u32,
    rest: [u32; 10],
    address: u64,
    size: u64,
    vnode: [u8; 152],
    path: [u8; 1024],
}
const PROC_PIDREGIONPATHINFO: i32 = 8;

/// Bytes in memory of the files `keep` picks that a program maps; None if it maps none of them.
pub fn mapped(pid: u32, keep: &dyn Fn(&std::path::Path) -> bool) -> Option<u64> {
    let page = count("hw.pagesize")?;
    let (mut at, mut found) = (0u64, None);
    for _ in 0..1_000_000 {
        let mut r = MaybeUninit::<RegionPath>::zeroed();
        let size = size_of::<RegionPath>() as i32;
        // SAFETY: `r` is a whole proc_regionwithpathinfo, and the size macOS wrote is checked.
        let n = unsafe { libc::proc_pidinfo(pid as i32, PROC_PIDREGIONPATHINFO, at, r.as_mut_ptr().cast(), size) };
        if n != size {
            break;
        }
        // SAFETY: macOS filled it in, as the size shows; every field is plain data.
        let r = unsafe { r.assume_init() };
        let len = r.path.iter().position(|&b| b == 0).unwrap_or(r.path.len());
        if len > 0 && keep(std::path::Path::new(std::ffi::OsStr::from_bytes(&r.path[..len]))) {
            found = Some(found.unwrap_or(0) + (u64::from(r.pages_resident) * page).min(r.size));
        }
        at = r.address + r.size.max(1);
    }
    found
}

/// Every program's number.
pub fn all_pids() -> Vec<i32> {
    let mut pids = vec![0i32; 8192];
    // SAFETY: the buffer holds 8,192 ids; macOS says how many it wrote.
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), 8192 * 4) };
    pids.truncate(n.clamp(0, 8192) as usize);
    pids.retain(|&p| p > 0);
    pids
}

/// Your programs whose arguments name a file in `dir`, such as Ollama's runner and its model.
pub fn using(dir: &std::path::Path) -> Vec<u32> {
    let names = |p| args(p).iter().any(|a| std::path::Path::new(a).starts_with(dir));
    all_pids().into_iter().filter(|&p| names(p)).map(|p| p as u32).collect()
}

unsafe extern "C" {
    // libsandbox, part of macOS's system library; Apple doesn't document it (Stage 0 keeper notes).
    fn sandbox_check(pid: libc::pid_t, op: *const libc::c_char, kind: libc::c_int, ...) -> libc::c_int;
    fn setiopolicy_np(kind: libc::c_int, scope: libc::c_int, policy: libc::c_int) -> libc::c_int;
}

/// One of a command's own programs, by its sandbox marker (Stage 0 keeper, run 5): sandboxed,
/// may write `marker`, and may not write `beside`. Never this program itself.
pub fn marked(pid: i32, marker: &std::ffi::CStr, beside: &std::ffi::CStr) -> bool {
    let (path, quiet, op) = (1, 0x4000_0000, c"file-write-data");
    // SAFETY: each string ends in a zero byte and outlives the call; the checks only read.
    pid > 1
        && pid != std::process::id() as i32
        && unsafe {
            sandbox_check(pid, std::ptr::null(), 0) == 1
                && sandbox_check(pid, op.as_ptr(), path | quiet, marker.as_ptr()) == 0
                && sandbox_check(pid, op.as_ptr(), path | quiet, beside.as_ptr()) == 1
        }
}

/// macOS's own number for a program, which only goes up and is never reused; 0 if unreadable.
pub fn unique(pid: i32) -> u64 {
    let mut b = [0u64; 7];
    // SAFETY: `b` has the 56 bytes of `proc_uniqidentifierinfo` (flavour 17); the size is checked.
    let n = unsafe { libc::proc_pidinfo(pid, 17, 1, b.as_mut_ptr().cast(), 56) };
    if n == 56 { b[2] } else { 0 }
}

/// The lasting id of the disk an open file is on, its volume UUID. Unlike the disk number, which
/// macOS may change when it mounts the disk again (after a restart), this stays the same.
pub fn volume(fd: std::os::fd::BorrowedFd) -> Option<[u8; 16]> {
    use std::os::fd::AsRawFd;
    let mut a = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: libc::ATTR_VOL_INFO | libc::ATTR_VOL_UUID,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut b = [0u8; 20];
    // SAFETY: `a` is a whole attrlist; `b` has 20 bytes: the length macOS writes, then the
    // 16-byte UUID. The length is checked before the UUID is used.
    let ok = unsafe { libc::fgetattrlist(fd.as_raw_fd(), (&raw mut a).cast(), b.as_mut_ptr().cast(), 20, 0) };
    let len = u32::from_ne_bytes([b[0], b[1], b[2], b[3]]);
    let uuid: [u8; 16] = b[4..].try_into().ok()?;
    (ok == 0 && len == 20 && uuid != [0; 16]).then_some(uuid)
}

/// One name in a folder; `file` is a plain file, not a link or pipe. `facts`: its size, date, number and how many names it has; `None` for a
/// folder, or where the disk doesn't give them all.
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub name: std::ffi::OsString,
    pub folder: bool,
    pub file: bool,
    pub facts: Option<(u64, i64, u64, u32)>,
}

/// macOS couldn't read a name's facts (sys/attr.h); libc has no name for it.
const ATTR_CMN_ERROR: u32 = 0x2000_0000;

/// Everything in an open folder with its facts, many names per call: about 6 times faster than
/// asking for each file. Fails if any name can't be read, so nothing is passed over unsaid.
pub fn entries(dir: std::os::fd::BorrowedFd) -> std::io::Result<Vec<Entry>> {
    use std::os::fd::AsRawFd;
    let mut a = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_RETURNED_ATTRS
            | ATTR_CMN_ERROR
            | libc::ATTR_CMN_NAME
            | libc::ATTR_CMN_OBJTYPE
            | libc::ATTR_CMN_MODTIME
            | libc::ATTR_CMN_FILEID,
        volattr: 0,
        dirattr: 0,
        fileattr: libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_DATALENGTH,
        forkattr: 0,
    };
    let (mut all, mut b) = (vec![], vec![0u8; 64 * 1024]);
    loop {
        // SAFETY: `a` is a whole attrlist and `b` has the length given; macOS writes only within it.
        let n =
            unsafe { libc::getattrlistbulk(dir.as_raw_fd(), (&raw mut a).cast(), b.as_mut_ptr().cast(), b.len(), 0) };
        if n < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut rest = &b[..];
        for _ in 0..n {
            let len = number::<4>(rest, 0).map(|l| u32::from_ne_bytes(l) as usize);
            let one = len.and_then(|l| rest.get(..l)).ok_or(std::io::ErrorKind::InvalidData)?;
            all.push(entry(one)?);
            rest = &rest[one.len()..];
        }
        if n == 0 {
            return Ok(all);
        }
    }
}

fn number<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at + N)?.try_into().ok()
}

/// One record of getattrlistbulk: its length, which facts it has, then those, in a fixed order.
/// Every read is checked against the record's own length.
fn entry(b: &[u8]) -> std::io::Result<Entry> {
    let bad = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let word = |at| number::<4>(b, at).map(u32::from_ne_bytes).ok_or_else(bad);
    let long = |at| number::<8>(b, at).map(u64::from_ne_bytes).ok_or_else(bad);
    let (common, file, mut at) = (word(4)?, word(16)?, 24);
    if common & ATTR_CMN_ERROR != 0 {
        match word(at)? {
            0 => at += 4,
            e => return Err(std::io::Error::from_raw_os_error(e as i32)),
        }
    }
    let wanted = libc::ATTR_CMN_NAME | libc::ATTR_CMN_OBJTYPE;
    if common & wanted != wanted {
        return Err(bad());
    }
    let (start, len) = (at + word(at)? as usize, word(at + 4)? as usize);
    let name = b.get(start..start + len).and_then(|n| n.strip_suffix(b"\0")).ok_or_else(bad)?;
    let kind = word(at + 8)?; // VREG 1, VDIR 2 (sys/vnode.h)
    let (file_kind, folder) = (kind == 1, kind == 2);
    at += 12;
    let more = libc::ATTR_CMN_MODTIME | libc::ATTR_CMN_FILEID;
    let all = common & more == more && file == libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_DATALENGTH;
    let facts = if folder || !all {
        None
    } else {
        let date = long(at)? as i64 * 1_000_000_000 + long(at + 8)? as i64;
        Some((long(at + 28)?, date, long(at + 16)?, word(at + 24)?))
    };
    Ok(Entry { name: std::ffi::OsStr::from_bytes(name).to_owned(), folder, file: file_kind, facts })
}

/// Stops reads from downloading files kept only in iCloud, for this whole program (Backend 2
/// section 2): such a read fails instead, and you're asked.
pub fn no_icloud_downloads() -> bool {
    // SAFETY: plain numbers: materialising dataless files (3), this process (0), off (1).
    unsafe { setiopolicy_np(3, 0, 1) == 0 }
}

/// A program's arguments, the first being its own path. Its environment, which follows, is never read.
fn args(pid: i32) -> Vec<String> {
    let (mut buf, mut len, mut mib) = (vec![0u8; 1 << 16], 1usize << 16, [libc::CTL_KERN, libc::KERN_PROCARGS2, pid]);
    // SAFETY: `buf` has `len` bytes; macOS writes at most that and says how many.
    let ok = unsafe { libc::sysctl(mib.as_mut_ptr(), 3, buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
    let Some(count) = buf.get(..4).filter(|_| ok == 0 && len >= 4) else { return vec![] };
    let argc = i32::from_ne_bytes([count[0], count[1], count[2], count[3]]).max(0) as usize;
    let parts = buf[4..len.min(buf.len())].split(|&b| b == 0).filter(|s| !s.is_empty()); // the path, then padding
    parts.skip(1).take(argc).map(|s| String::from_utf8_lossy(s).into_owned()).collect()
}

/// Every network address this Mac has, its own `127.0.0.1` too, as bytes: 4 for IPv4, 16 for IPv6.
pub fn addresses() -> Vec<Vec<u8>> {
    let (mut first, mut found) = (std::ptr::null_mut::<libc::ifaddrs>(), vec![]);
    // SAFETY: macOS makes the list and puts its start in `first`; it's freed once, below.
    if unsafe { libc::getifaddrs(&mut first) } != 0 {
        return found;
    }
    let mut at = first;
    // SAFETY: each entry and its address live until freeifaddrs. The family says which kind of
    // address it is, and it's copied out, wherever it lies.
    while let Some(entry) = unsafe { at.as_ref() } {
        match unsafe { entry.ifa_addr.as_ref() }.map(|a| i32::from(a.sa_family)) {
            Some(libc::AF_INET) => {
                let v4 = unsafe { entry.ifa_addr.cast::<libc::sockaddr_in>().read_unaligned() };
                found.push(v4.sin_addr.s_addr.to_ne_bytes().to_vec());
            }
            Some(libc::AF_INET6) => {
                let v6 = unsafe { entry.ifa_addr.cast::<libc::sockaddr_in6>().read_unaligned() };
                found.push(v6.sin6_addr.s6_addr.to_vec());
            }
            _ => {}
        }
        at = entry.ifa_next;
    }
    // SAFETY: the list from getifaddrs, not used again.
    unsafe { libc::freeifaddrs(first) };
    found
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fit {
    Loads,
    /// Fits, under 3 GB to spare.
    LowMemory,
    /// More than macOS can free now. You may load it anyway: macOS then squeezes other apps.
    TooBig(String),
    /// More than macOS lets the graphics chip use. Never loaded, even anyway.
    OverGpu(String),
    Red,
}

/// Compares the need with what macOS can free now (plus what our own model would give back)
/// and with the GPU's limit.
pub fn fit(need: u64, m: &Memory, ours: u64) -> Fit {
    if m.pressure == Pressure::Critical {
        return Fit::Red;
    }
    let gb = |b: u64| b as f64 / 1e9;
    if need > m.gpu_limit {
        return Fit::OverGpu(format!(
            "needs about {:.1} GB, more than the {:.1} GB macOS lets the graphics chip use",
            gb(need),
            gb(m.gpu_limit)
        ));
    }
    let have = (m.can_free + ours).min(m.gpu_limit);
    match have.checked_sub(need) {
        Some(spare) if spare >= 3 * crate::models::GB => Fit::Loads,
        Some(_) => Fit::LowMemory,
        None => Fit::TooBig(format!("needs about {:.1} GB, {:.1} GB can be freed", gb(need), gb(have))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::GB;

    #[test]
    fn finds_this_macs_network_addresses() {
        let all = addresses();
        assert!(all.contains(&vec![127, 0, 0, 1]), "{all:?}");
        assert!(all.contains(&[vec![0; 15], vec![1]].concat()), "{all:?}");
        assert!(all.iter().all(|a| a.len() == 4 || a.len() == 16), "{all:?}");
    }

    #[test]
    fn reads_this_macs_memory() {
        let m = memory().unwrap();
        assert!(m.total >= 8 << 30, "{m:?}");
        assert!(m.can_free > 0 && m.can_free < m.total, "{m:?}");
        assert!(m.gpu_limit > m.total / 2 && m.gpu_limit <= m.total, "{m:?}");
        println!("{m:?}");
    }

    #[test]
    fn reads_a_programs_footprint_and_none_once_gone() {
        let me = footprint(std::process::id()).unwrap();
        assert!(me > 1 << 20 && me < 4 << 30, "{me}");
        assert_eq!(footprint(999_999), None);
    }

    #[test]
    fn the_region_record_matches_macos() {
        assert_eq!(std::mem::offset_of!(RegionPath, pages_resident), 36);
        assert_eq!(std::mem::offset_of!(RegionPath, address), 80, "proc_regioninfo is 96 bytes");
        assert_eq!((size_of::<RegionPath>(), std::mem::offset_of!(RegionPath, path)), (1272, 248));
    }

    #[test]
    fn counts_only_the_mapped_pages_of_the_file_asked_for() {
        let dir = std::env::temp_dir().join(format!("localsmith-mapped-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("weights.bin");
        std::fs::write(&file, vec![7u8; 8 << 20]).unwrap();
        let real = file.canonicalize().unwrap();
        let me = std::process::id();
        let picks = |p: &std::path::Path| p == real;
        assert_eq!(mapped(me, &picks), None, "not mapped yet");
        let f = std::fs::File::open(&file).unwrap();
        use std::os::fd::AsRawFd;
        // SAFETY: a read-only private mapping of a file this test owns, unmapped below.
        let at =
            unsafe { libc::mmap(std::ptr::null_mut(), 8 << 20, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0) };
        assert_ne!(at, libc::MAP_FAILED);
        // SAFETY: reads within the 8 MB just mapped.
        let touched: u64 = (0..4 << 20).step_by(4096).map(|i| u64::from(unsafe { *at.cast::<u8>().add(i) })).sum();
        assert!(touched > 0);
        let got = mapped(me, &picks).expect("the file is mapped");
        assert!((4 << 20..=8 << 20).contains(&got), "{got}: at least the half that was read");
        assert_eq!(mapped(me, &|p| p.ends_with("nothing.bin")), None);
        // SAFETY: the same mapping, once.
        unsafe { libc::munmap(at, 8 << 20) };
        assert_eq!(mapped(me, &picks), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finds_programs_by_the_files_their_arguments_name() {
        let me = std::process::id();
        let exe = std::env::current_exe().unwrap();
        assert!(using(exe.parent().unwrap()).contains(&me), "this test's own path is its first argument");
        assert!(!using(std::path::Path::new("/no/such/folder")).contains(&me));
        assert!(args(me as i32).iter().all(|a| !a.contains("PATH=")), "the environment is never read");
    }

    #[test]
    fn a_wrong_size_or_name_gives_nothing() {
        assert_eq!(sysctl::<u8>("hw.memsize"), None);
        assert_eq!(count("no.such.name"), None);
    }

    #[test]
    fn fit_needs_3_gb_spare_and_never_loads_at_red() {
        let m =
            Memory { total: 32 * GB, can_free: 16 * GB, swap_used: 0, pressure: Pressure::Normal, gpu_limit: 21 * GB };
        assert_eq!(fit(13 * GB, &m, 0), Fit::Loads);
        assert_eq!(fit(14 * GB, &m, 0), Fit::LowMemory);
        assert!(matches!(fit(17 * GB, &m, 0), Fit::TooBig(w) if w == "needs about 18.3 GB, 17.2 GB can be freed"));
        assert_eq!(fit(17 * GB, &m, 4 * GB), Fit::Loads, "our own model's memory comes back");
        assert!(matches!(fit(22 * GB, &m, 20 * GB), Fit::OverGpu(w) if w.contains("graphics chip")), "the GPU limit");
        assert!(matches!(fit(20 * GB, &m, 3 * GB), Fit::TooBig(_)), "under the GPU limit: too big, not over it");
        assert_eq!(fit(1, &Memory { pressure: Pressure::Critical, ..m }, 0), Fit::Red);
    }

    #[test]
    fn a_folder_read_in_bulk_gives_what_macos_gives_for_each_file() {
        use std::os::{fd::AsFd, unix::fs::MetadataExt};
        let t = crate::db::tests::Tmp::new();
        for i in 0..3000 {
            std::fs::write(t.0.join(format!("a file with a long enough name, number {i}")), "x".repeat(i % 7)).unwrap();
        }
        std::fs::write(t.0.join("é 日本"), "text").unwrap();
        std::fs::hard_link(t.0.join("é 日本"), t.0.join("second")).unwrap();
        std::os::unix::fs::symlink("second", t.0.join("link")).unwrap();
        std::fs::create_dir(t.0.join("folder")).unwrap();
        let all = entries(std::fs::File::open(&t.0).unwrap().as_fd()).unwrap();
        assert_eq!(all.len(), std::fs::read_dir(&t.0).unwrap().count());
        for e in all {
            let m = std::fs::symlink_metadata(t.0.join(&e.name)).unwrap();
            let facts = (m.len(), m.mtime() * 1_000_000_000 + m.mtime_nsec(), m.ino(), m.nlink() as u32);
            assert_eq!((e.folder, e.file), (m.is_dir(), m.is_file()), "{:?}", e.name);
            assert_eq!(e.facts, (!m.is_dir()).then_some(facts), "{:?}", e.name);
        }
        assert!(entries(std::fs::File::open(t.0.join("second")).unwrap().as_fd()).is_err(), "not a folder");
        assert!(entry(&[]).is_err() && entry(&[0xff; 24]).is_err(), "a broken record is refused");
    }
}
