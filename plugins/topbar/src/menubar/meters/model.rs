//! The meters' arithmetic: which app uses how much, and how a number reads. No Windows calls.

use std::collections::HashMap;
use winrust_common::proc_usage::Usage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Meter {
    Cpu,
    Memory,
    Gpu,
    Disk,
    Traffic,
}

impl Meter {
    pub(in crate::menubar) const ALL: [Meter; 5] = [Meter::Cpu, Meter::Memory, Meter::Gpu, Meter::Disk, Meter::Traffic];
}

/// The processes of one exe together: a browser is one app, not forty.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    pub(super) exe: String,
    pub(super) pid: u32, // the one that uses most: where its path and icon come from
    pub(super) count: usize,
    pub(super) value: f64,
}

/// `each` by exe, the hungriest first, at most `n`; what uses nothing is left out.
pub(super) fn top(each: impl IntoIterator<Item = (u32, String, f64)>, n: usize) -> Vec<Group> {
    let mut by: HashMap<String, (Group, f64)> = HashMap::new();
    for (pid, exe, value) in each {
        if pid == 0 || value.is_nan() || value <= 0.0 { continue; }
        let (g, most) = by.entry(exe.to_lowercase()).or_insert_with(|| (Group { exe, pid, count: 0, value: 0.0 }, 0.0));
        g.count += 1;
        g.value += value;
        if value > *most { (*most, g.pid) = (value, pid); }
    }
    let mut v: Vec<Group> = by.into_values().map(|g| g.0).collect();
    v.sort_by(|a, b| b.value.total_cmp(&a.value).then_with(|| a.exe.cmp(&b.exe)));
    v.truncate(n);
    v
}

pub(super) type Procs = HashMap<u32, (String, Usage)>;

/// What each process used between two looks, by `of`; one that is new, or has another's old PID, counts from nothing.
pub(super) fn between(was: &Procs, now: &Procs, of: impl Fn(&Usage) -> u64) -> Vec<(u32, String, f64)> {
    now.iter().map(|(&pid, (name, u))| {
        let before = was.get(&pid).filter(|w| w.1.born == u.born).map_or(0, |w| of(&w.1));
        (pid, name.clone(), of(u).saturating_sub(before) as f64)
    }).collect()
}

/// The PID in a "GPU Engine" counter's name ("pid_1234_luid_0x0_0x1_phys_0_eng_0_engtype_3D"), and the engine.
pub(super) fn gpu_owner(name: &str) -> Option<(u32, &str)> {
    let (pid, engine) = name.strip_prefix("pid_")?.split_once('_')?;
    Some((pid.parse().ok()?, engine))
}

/// The share of the busiest engine for each process, as the Task Manager shows it.
pub(super) fn gpu_by_process(items: impl IntoIterator<Item = (String, f64)>) -> HashMap<u32, f64> {
    let mut out: HashMap<u32, f64> = HashMap::new();
    for (name, v) in items {
        let Some((pid, _)) = gpu_owner(&name) else { continue };
        let e = out.entry(pid).or_insert(0.0);
        *e = e.max(v);
    }
    out
}

/// "0.4", "7.5", "12": a share that is small still says something.
pub(super) fn share(v: f64) -> String {
    if v < 9.95 { format!("{v:.1}%") } else { format!("{:.0}%", v.min(100.0)) }
}

/// "512 MB", "1.4 GB".
pub(super) fn size(bytes: f64) -> String {
    let mb = bytes / 1_048_576.0;
    if mb >= 1000.0 { format!("{:.1} GB", mb / 1024.0) } else if mb >= 1.0 { format!("{mb:.0} MB") } else { format!("{:.0} KB", (bytes / 1024.0).ceil()) }
}

/// "0 KB/s", "34 KB/s", "2.5 MB/s".
pub(super) fn speed(bytes: f64) -> String {
    let kb = bytes / 1024.0;
    if kb < 1000.0 { format!("{kb:.0} KB/s") } else if kb < 10.0 * 1024.0 { format!("{:.1} MB/s", kb / 1024.0) } else { format!("{:.0} MB/s", kb / 1024.0) }
}

pub(super) const HISTORY: usize = 60;

/// Readings as heights of 0..100: shares as they are, speeds against the highest one shown.
pub(super) fn heights(samples: &[f32], shares: bool) -> Vec<u8> {
    let top = if shares { 100.0 } else { samples.iter().copied().fold(1024.0, f32::max) };
    samples.iter().map(|v| (v / top * 100.0).clamp(0.0, 100.0).round() as u8).collect()
}

/// Where the panel's left edge goes: its middle under the meter's, inside the monitor.
pub(super) fn panel_x(mon: (i32, i32), (from, to): (i32, i32), w: i32, gap: i32) -> i32 {
    ((from + to - w) / 2).min(mon.1 - w - gap).max(mon.0 + gap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn procs(v: &[(u32, &str, u64, u64)]) -> Procs {
        v.iter().map(|&(pid, name, born, cpu)| (pid, (name.to_string(), Usage { born, cpu, ..Default::default() }))).collect()
    }

    #[test]
    fn the_processes_of_an_app_are_one_row() {
        let v = [(0, "", 900.0), (4, "System", 3.0), (10, "Browser.exe", 5.0), (11, "browser.exe", 9.0), (12, "idle.exe", 0.0), (13, "notes.exe", 1.0)];
        let t = top(v.map(|(p, n, x)| (p, n.to_string(), x)), 2);
        assert_eq!(t.iter().map(|g| (g.pid, g.count, g.value)).collect::<Vec<_>>(), [(11, 2, 14.0), (4, 1, 3.0)]);
    }

    #[test]
    fn a_pid_used_again_starts_from_nothing() {
        let was = procs(&[(1, "a.exe", 10, 100), (2, "b.exe", 20, 500)]);
        let mut d = between(&was, &procs(&[(1, "a.exe", 10, 160), (2, "c.exe", 30, 7)]), |u| u.cpu);
        d.sort_by_key(|x| x.0);
        assert_eq!(d, [(1, "a.exe".into(), 60.0), (2, "c.exe".into(), 7.0)]);
    }

    #[test]
    fn a_video_engine_belongs_to_a_process() {
        assert_eq!(gpu_owner("pid_1234_luid_0x0_0x1_phys_0_eng_0_engtype_3D").map(|x| x.0), Some(1234));
        assert_eq!(gpu_owner("luid_0x0"), None);
        let by = gpu_by_process([("pid_7_eng_0".to_string(), 12.0), ("pid_7_eng_1".to_string(), 30.0), ("junk".to_string(), 99.0)]);
        assert_eq!(by, HashMap::from([(7, 30.0)]));
    }

    #[test]
    fn numbers_read_short() {
        assert_eq!([share(0.42), share(9.96), share(140.0)], ["0.4%", "10%", "100%"]);
        assert_eq!([size(300.0), size(5.4 * 1_048_576.0), size(1.4 * 1_073_741_824.0)], ["1 KB", "5 MB", "1.4 GB"]);
        assert_eq!([speed(0.0), speed(34.0 * 1024.0), speed(2.5 * 1_048_576.0), speed(120.0 * 1_048_576.0)], ["0 KB/s", "34 KB/s", "2.5 MB/s", "120 MB/s"]);
    }

    #[test]
    fn a_graph_of_speeds_fits_its_highest() {
        assert_eq!(heights(&[0.0, 25.0, 130.0], true), [0, 25, 100]);
        assert_eq!(heights(&[0.0, 5_000.0, 10_000.0], false), [0, 50, 100]);
        assert_eq!(heights(&[10.0, 0.0], false), [1, 0], "next to nothing stays low");
    }

    #[test]
    fn the_panel_stays_on_its_monitor() {
        assert_eq!(panel_x((0, 1920), (900, 960), 300, 8), 780);
        assert_eq!(panel_x((0, 1920), (1880, 1920), 300, 8), 1612);
        assert_eq!(panel_x((-1280, 0), (-1270, -1200), 300, 8), -1272);
    }
}
