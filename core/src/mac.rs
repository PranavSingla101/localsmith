//! The only file with unsafe code: memory and process facts from macOS. Each call is small,
//! checks the size macOS reports back, and gives None when it can't read something. `fit` decides
//! with those facts whether a model may load (Backend 3 section 4).
#![allow(unsafe_code)]

use crate::proto::Pressure;
use std::ffi::CString;
use std::mem::{MaybeUninit, size_of};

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

#[derive(Debug, Clone, PartialEq)]
pub enum Fit {
    Loads,
    /// Fits, under 3 GB to spare.
    LowMemory,
    TooBig(String),
    Red,
}

/// Compares the need with what macOS can free now (plus what our own model would give back)
/// and with the GPU's limit.
pub fn fit(need: u64, m: &Memory, ours: u64) -> Fit {
    if m.pressure == Pressure::Critical {
        return Fit::Red;
    }
    let have = (m.can_free + ours).min(m.gpu_limit);
    let gb = |b: u64| b as f64 / 1e9;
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
        assert!(matches!(fit(22 * GB, &m, 20 * GB), Fit::TooBig(_)), "the GPU limit caps it");
        assert_eq!(fit(1, &Memory { pressure: Pressure::Critical, ..m }, 0), Fit::Red);
    }
}
