//! What the apps use, looked up on a thread of its own and only while a meter's panel is on screen.

use super::*;
use std::collections::HashMap;
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use winrust_common::{net_trace, proc_usage::named_usage};

pub(super) const ROWS: usize = 6;

#[derive(Clone)]
pub(super) struct AppRow {
    pub(super) name: String,
    pub(super) icon: isize,
    pub(super) count: usize,
    pub(super) value: f64,
}

#[derive(Clone)]
pub(super) struct Found {
    pub(super) meter: Meter,
    pub(super) apps: Vec<AppRow>,
    pub(super) blocked: bool, // Windows tells this only to an administrator
}

static WANT: AtomicUsize = AtomicUsize::new(0); // the meter's number + 1; 0: nobody looks
static RUNS: AtomicBool = AtomicBool::new(false);
static ICON: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(18);
static FOUND: std::sync::Mutex<Option<Found>> = std::sync::Mutex::new(None);
static TURN: AtomicUsize = AtomicUsize::new(0); // grows with every new answer

/// Looks after the apps for `meter`; None: nobody looks any more.
pub(super) fn watch(meter: Option<Meter>, icon_px: i32) {
    ICON.store(icon_px, Relaxed);
    WANT.store(meter.map_or(0, |m| m as usize + 1), Relaxed);
    if meter.is_some() && !RUNS.swap(true, Relaxed) && !shared::spawn(run) { RUNS.store(false, Relaxed); }
}

pub(super) fn turn() -> usize {
    TURN.load(Relaxed)
}

pub(super) fn found(meter: Meter) -> Option<Found> {
    FOUND.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|f| f.meter == meter).cloned()
}

fn wanted() -> Option<Meter> {
    WANT.load(Relaxed).checked_sub(1).and_then(|i| Meter::ALL.get(i).copied())
}

fn run() {
    unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) }; // for the icons
    loop {
        look();
        RUNS.store(false, Relaxed);
        if wanted().is_none() || RUNS.swap(true, Relaxed) { return; } // asked again just now: this thread goes on
    }
}

/// Until nobody looks: a first answer after a third of a second, then one each second.
fn look() {
    let mut names = Names::default();
    let (mut was, mut at) = (named_usage(), Instant::now());
    let mut trace: Option<net_trace::Session> = None;
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    let mut pause = Duration::from_millis(350);
    while let Some(meter) = wanted() {
        if meter == Meter::Traffic && trace.is_none() {
            trace = net_trace::start("WinRustBarNet");
            net_trace::drain();
        }
        if meter == Meter::Gpu { widgets::gpu_engines(); } // the first reading of a rate says nothing yet
        let end = Instant::now() + pause;
        while Instant::now() < end && wanted() == Some(meter) { std::thread::sleep(Duration::from_millis(50)); }
        if wanted() != Some(meter) {
            pause = Duration::from_millis(350);
            continue;
        }
        let now = named_usage();
        let secs = at.elapsed().as_secs_f64().max(0.05);
        let each: Vec<(u32, String, f64)> = match meter {
            Meter::Cpu => model::between(&was, &now, |u| u.cpu).into_iter().map(|(p, n, v)| (p, n, v / 1e7 / secs / cores * 100.0)).collect(),
            Meter::Memory => now.iter().map(|(&p, (n, u))| (p, n.clone(), u.private_ws as f64)).collect(),
            Meter::Disk => model::between(&was, &now, |u| u.io).into_iter().map(|(p, n, v)| (p, n, v / secs)).collect(),
            Meter::Gpu => named(&now, model::gpu_by_process(widgets::gpu_engines())),
            Meter::Traffic => named(&now, net_trace::drain().into_iter().map(|(p, (rx, tx))| (p, (rx + tx) as f64 / secs)).collect()),
        };
        (was, at) = (now, Instant::now());
        let apps = model::top(each, ROWS).into_iter().map(|g| names.row(g)).collect();
        let blocked = meter == Meter::Traffic && trace.is_none();
        if wanted() == Some(meter) {
            *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(Found { meter, apps, blocked });
            TURN.fetch_add(1, Relaxed);
        }
        pause = Duration::from_millis(1000);
    }
    if let Some(t) = trace { net_trace::stop(t); }
}

fn named(now: &model::Procs, by: HashMap<u32, f64>) -> Vec<(u32, String, f64)> {
    by.into_iter().filter_map(|(p, v)| now.get(&p).map(|n| (p, n.0.clone(), v))).collect()
}

/// The name and icon of an app, found once for each exe and size and then kept: a panel opens again and again.
#[derive(Default)]
struct Names {
    paths: HashMap<u32, String>,
}

type Known = HashMap<(String, i32), (String, isize)>;
static KNOWN: std::sync::LazyLock<std::sync::Mutex<Known>> = std::sync::LazyLock::new(Default::default);

impl Names {
    fn row(&mut self, g: model::Group) -> AppRow {
        let path = self.paths.entry(g.pid).or_insert_with(|| winrust_common::proc::exe_path(g.pid).unwrap_or_default()).clone();
        // a PID may have gone to another program since
        let path = if path.to_lowercase().ends_with(&g.exe.to_lowercase()) { path } else { String::new() };
        let px = ICON.load(Relaxed);
        let key = (if path.is_empty() { g.exe.clone() } else { path.clone() }, px);
        let known = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get(&key).cloned();
        let (name, icon) = known.unwrap_or_else(|| {
            let found = if path.is_empty() {
                (g.exe.trim_end_matches(".exe").to_string(), 0)
            } else {
                unsafe { (mac::app_name(&path), apps::item_icon(&path, px) as isize) }
            };
            KNOWN.lock().unwrap_or_else(|e| e.into_inner()).insert(key, found.clone());
            found
        });
        AppRow { name, icon, count: g.count, value: g.value }
    }
}
