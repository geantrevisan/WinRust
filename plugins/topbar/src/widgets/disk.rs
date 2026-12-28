//! topbar: widgets: how busy the disks are, read away from the bar's thread.

use super::gpu::pdh_array;
use crate::wide;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock, atomic::AtomicBool};

/// Percent of the time the busiest disk works, and the bytes read and written each second by all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Disks {
    pub(crate) busy: u32,
    pub(crate) read: u64,
    pub(crate) written: u64,
}

/// The last reading; asking starts the next one.
pub(crate) fn disks() -> Disks {
    static BUSY: AtomicBool = AtomicBool::new(false);
    static LAST: Mutex<Disks> = Mutex::new(Disks { busy: 0, read: 0, written: 0 });
    crate::shared::spawn_one(&BUSY, || {
        let now = sample();
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = now;
    });
    *LAST.lock().unwrap_or_else(|e| e.into_inner())
}

fn sample() -> Disks {
    use windows_sys::Win32::System::Performance::{PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhOpenQueryW};
    static QUERY: OnceLock<Option<(usize, [usize; 3])>> = OnceLock::new();
    let &Some((query, counters)) = QUERY.get_or_init(|| unsafe {
        let mut q = null_mut();
        if PdhOpenQueryW(null(), 0, &mut q) != 0 { return None; }
        let mut c = [0usize; 3];
        for (slot, name) in c.iter_mut().zip(["% Idle Time", "Disk Read Bytes/sec", "Disk Write Bytes/sec"]) {
            let mut one = null_mut();
            if PdhAddEnglishCounterW(q, wide(&format!(r"\PhysicalDisk(*)\{name}")).as_ptr(), 0, &mut one) != 0 {
                PdhCloseQuery(q);
                return None;
            }
            *slot = one as usize;
        }
        PdhCollectQueryData(q);
        Some((q as usize, c))
    }) else { return Disks::default() };
    unsafe {
        if PdhCollectQueryData(query as _) != 0 { return Disks::default(); }
        let [idle, read, written] = counters.map(|c| pdh_array(c));
        Disks { busy: busiest(&idle), read: total(&read), written: total(&written) }
    }
}

fn busiest(idle: &[(String, f64)]) -> u32 {
    let least = idle.iter().filter(|d| d.0 != "_Total").map(|d| d.1).fold(100.0, f64::min);
    (100.0 - least).clamp(0.0, 100.0).round() as u32
}

fn total(rates: &[(String, f64)]) -> u64 {
    rates.iter().find(|d| d.0 == "_Total").map_or(0, |d| d.1.max(0.0) as u64)
}

#[test]
fn the_busiest_disk_counts_and_the_total_is_not_one() {
    let d = |v: &[(&str, f64)]| v.iter().map(|(n, x)| (n.to_string(), *x)).collect::<Vec<_>>();
    assert_eq!(busiest(&d(&[("0 C:", 40.0), ("1 D:", 99.0), ("_Total", 69.5)])), 60);
    assert_eq!(busiest(&[]), 0);
    assert_eq!(total(&d(&[("0 C:", 10.0), ("1 D:", 20.0), ("_Total", 30.0)])), 30);
}
