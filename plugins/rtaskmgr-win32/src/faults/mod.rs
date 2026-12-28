//! What crashed, froze or leaked, when, and the likely cause. Two sources: the crashes and hangs that Windows writes to its
//! event log (`log`), and the windows that stop answering while this program runs (`live`), looked at while they are stuck.
//! `why` puts both into words.
mod live;
mod log;
mod wait;
mod why;

pub use live::{Hung, Watch, with};
pub use why::{Blame, Story, blame_text, cause_text, details, report, story};

use std::path::PathBuf;

/// What a stuck window was waiting for, as far as it can be seen from outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Threads that wait for each other: never ends by itself.
    Deadlock,
    /// The thread of the window computes without a pause.
    Busy,
    /// It waits for this program.
    Other(String),
    /// It waits for another thread of its own.
    OwnLock,
    /// It reads or writes files.
    Disk,
    /// The computer had no memory left.
    LowMemory,
    Unknown,
}

/// An exception of a .NET program: Windows notes it with the methods it went through.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Managed {
    pub exception: String,
    pub message: String,
    /// The first method of the program itself, and "file:line" when the program came with its symbols.
    pub method: String,
    pub source: Option<String>,
    pub stack: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Crash { code: u32, module: String, module_path: String, offset: String, managed: Option<Managed> },
    /// From the log, after somebody closed the window that did not answer.
    Hang { across: bool },
    /// Seen by this program: for how many seconds, and whether it came back.
    Stuck { cause: Cause, secs: u32, back: bool },
    /// Grew all the time, from .. to; handles instead of bytes.
    Leak { handles: bool, from: u64, to: u64, mins: u32 },
    /// The computer went down without shutting down; the code of the blue screen, 0 without one.
    PowerLoss { code: u32, button: bool },
    /// The graphics driver stopped and was started again.
    Display { driver: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// "2026-12-28 13:44:13", UTC: the newest of its kind.
    pub utc: String,
    /// "seccenter.exe"; empty for the computer itself.
    pub app: String,
    pub version: String,
    pub path: String,
    pub what: What,
    /// Every time the same thing happened, newest first.
    pub times: Vec<String>,
}

impl Fault {
    fn new(utc: String, app: String, path: String, what: What) -> Fault {
        Fault { times: vec![utc.clone()], utc, app, version: String::new(), path, what }
    }

    /// The same for faults that are the same fault again.
    fn kin(&self) -> (String, String) {
        let kind = match &self.what {
            What::Crash { code, module, managed, .. } => format!("crash {code:x} {} {}", module.to_lowercase(), managed.as_ref().map_or("", |m| &m.method)),
            What::Hang { across } => format!("hang {across}"),
            What::Stuck { cause, .. } => format!("stuck {cause:?}"),
            What::Leak { handles, .. } => format!("leak {handles}"),
            What::PowerLoss { code, button } => format!("power {code:x} {button}"),
            What::Display { driver } => format!("display {driver}"),
        };
        (self.app.to_lowercase(), kind)
    }

    pub fn key(&self) -> String {
        let (app, kind) = self.kin();
        format!("{app}|{kind}")
    }
}

/// The same fault again and again is one line with a count, the newest first.
pub fn group(mut all: Vec<Fault>) -> Vec<Fault> {
    all.sort_by(|a, b| b.utc.cmp(&a.utc));
    let mut out: Vec<Fault> = vec![];
    for f in all {
        match out.iter_mut().find(|o| o.kin() == f.kin()) {
            Some(o) => o.times.extend(f.times),
            None => out.push(f),
        }
    }
    for f in &mut out {
        f.times.sort_by(|a, b| b.cmp(a));
        f.times.dedup();
    }
    out
}

/// Everything known by now. Slow: not on the window's thread.
pub fn read() -> Vec<Fault> {
    let mut all = log::read();
    all.extend(live::read_kept(&kept_path()));
    group(all)
}

fn kept_path() -> PathBuf {
    crate::store::dir().join("incidents.txt")
}

pub fn utc_now() -> String {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { winapi::um::sysinfoapi::GetSystemTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// The day number of "2026-12-28…", for counting days between two dates.
pub fn day(utc: &str) -> Option<i64> {
    let mut n = utc.get(..10)?.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (n.next()??, n.next()??, n.next()??);
    let y = if m <= 2 { y - 1 } else { y };
    let (era, doy) = (y.div_euclid(400), (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1);
    let yoe = y.rem_euclid(400);
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy)
}

/// Whether `utc` is less than 24 hours before `now`.
pub fn within_a_day(now: &str, utc: &str) -> bool {
    let (Some(a), Some(b)) = (day(now), day(utc)) else { return false };
    a == b || (a - b == 1 && utc.get(11..) >= now.get(11..))
}

/// How many faults there were on each of the last `n` days, today last.
pub fn per_day(all: &[Fault], now: &str, n: usize) -> Vec<u32> {
    let mut out = vec![0; n];
    let Some(today) = day(now) else { return out };
    for t in all.iter().flat_map(|f| &f.times).filter_map(|t| day(t)) {
        if let Some(slot) = usize::try_from(today - t).ok().filter(|&b| b < n) {
            out[n - 1 - slot] += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hang(utc: &str, app: &str) -> Fault {
        Fault::new(utc.into(), app.into(), String::new(), What::Hang { across: false })
    }

    #[test]
    fn the_same_fault_again_is_one_line() {
        let all = group(vec![hang("2026-12-01 10:00:00", "a.exe"), hang("2026-12-03 10:00:00", "A.exe"), hang("2026-12-02 10:00:00", "b.exe")]);
        assert_eq!(all.iter().map(|f| (f.app.as_str(), f.times.len())).collect::<Vec<_>>(), [("A.exe", 2), ("b.exe", 1)]);
        assert_eq!(all[0].times, ["2026-12-03 10:00:00", "2026-12-01 10:00:00"]);
    }

    #[test]
    fn days_are_counted_over_months_and_years() {
        assert_eq!(day("2027-01-01").unwrap() - day("2026-12-28").unwrap(), 4);
        assert_eq!(day("2028-03-01").unwrap() - day("2028-02-28").unwrap(), 2, "a leap year");
        assert_eq!(day("rubbish"), None);
        let near = |t| within_a_day("2026-12-28 10:00:00", t);
        assert!(near("2026-12-28 00:00:01") && near("2026-12-27 10:00:00") && !near("2026-12-27 09:59:59"));
        let all = [hang("2026-12-28 01:00:00", "a.exe"), hang("2026-12-26 01:00:00", "b.exe"), hang("2026-01-01 01:00:00", "c.exe")];
        assert_eq!(per_day(&all, "2026-12-28 20:00:00", 4), [0, 1, 0, 1]);
    }
}
