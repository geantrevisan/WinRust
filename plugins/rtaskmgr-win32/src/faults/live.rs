//! Looks at a window while it does not answer, and at programs that only ever grow. Runs in the polling thread.
use super::{Cause, Fault, What, group, kept_path, utc_now, wait};
use std::{collections::HashMap, io::Write, path::Path};
use sysinfo::{Process, System};

/// Windows calls a window hung after it has not answered for this long.
const BEFORE: f64 = 5.0;
/// The share of a processor core from which the thread of a window is busy, not waiting.
const BUSY: f64 = 0.6;
const DISK: f64 = 1_000_000.0;
/// A program is looked at once a minute; this many times in a row it must have grown.
const GROWS: usize = 15;
const MOST_KEPT: usize = 300;

struct Stuck {
    utc: String,
    app: String,
    path: String,
    secs: f64,
    cpu: Option<u64>,
    /// Seen while it was stuck: seconds busy, seconds with files, what it waited for the last time.
    busy: f64,
    disk: f64,
    waits: Option<Cause>,
    low_memory: bool,
}

impl Stuck {
    /// The clearest sign wins: who is waited for is known for sure, the rest is a guess from the load.
    fn cause(&self) -> Cause {
        let seen = (self.secs - BEFORE).max(1.0);
        match &self.waits {
            Some(c @ (Cause::Deadlock | Cause::Other(_))) => c.clone(),
            _ if self.busy > seen / 2.0 => Cause::Busy,
            _ if self.low_memory => Cause::LowMemory,
            _ if self.disk > seen / 2.0 => Cause::Disk,
            Some(c) => c.clone(),
            None => Cause::Unknown,
        }
    }
}

#[derive(Default)]
pub struct Watch {
    stuck: HashMap<u32, Stuck>,
    /// By process: the start time, and (memory, handles) once a minute.
    grows: HashMap<u32, (u64, Vec<(u64, u64)>)>,
    minute: f64,
}

/// A window that does not answer: its process, its thread and its title.
#[derive(Clone, Debug)]
pub struct Hung {
    pub pid: u32,
    pub tid: u32,
    pub title: String,
}

fn exe(p: &Process) -> String {
    p.exe().map(|e| e.display().to_string()).unwrap_or_default()
}

impl Watch {
    /// One look, `dt` seconds after the last one. Gives what is over and kept now, and the likely cause of what is still stuck.
    pub fn look(&mut self, dt: f64, sys: &System, hung: &[Hung]) -> (Vec<Fault>, Vec<(u32, Cause)>) {
        let mut done = vec![];
        let low = sys.total_memory() > 0 && sys.available_memory() < sys.total_memory() / 25;
        let name = |pid: u32| sys.process(sysinfo::Pid::from_u32(pid)).map(|p| p.name().to_string_lossy().into_owned());
        for h in hung {
            let Some(p) = sys.process(sysinfo::Pid::from_u32(h.pid)) else { continue };
            let s = self.stuck.entry(h.pid).or_insert_with(|| Stuck {
                utc: utc_now(), app: p.name().to_string_lossy().into_owned(), path: exe(p), secs: BEFORE - dt, cpu: None, busy: 0.0, disk: 0.0, waits: None, low_memory: false,
            });
            s.secs += dt;
            let now = wait::thread_time(h.tid);
            if let (Some(a), Some(b)) = (s.cpu, now) {
                if b.saturating_sub(a) as f64 / 1e7 > dt * BUSY { s.busy += dt; }
            }
            s.cpu = now;
            let io = p.disk_usage();
            if (io.read_bytes + io.written_bytes) as f64 > DISK * dt.max(0.1) { s.disk += dt; }
            s.low_memory |= low;
            s.waits = wait::chain(h.pid, h.tid, name).or(s.waits.take());
        }
        let over: Vec<u32> = self.stuck.keys().copied().filter(|pid| !hung.iter().any(|h| h.pid == *pid)).collect();
        for pid in over {
            if let Some(s) = self.stuck.remove(&pid) {
                let what = What::Stuck { cause: s.cause(), secs: s.secs.round() as u32, back: name(pid).is_some() };
                done.push(Fault::new(s.utc, s.app, s.path, what));
            }
        }
        self.minute += dt;
        if self.minute >= 60.0 {
            self.minute = 0.0;
            self.grown(sys, &mut done);
        }
        if !done.is_empty() {
            keep(&kept_path(), &done);
        }
        (done, self.stuck.iter().map(|(pid, s)| (*pid, s.cause())).collect())
    }

    fn grown(&mut self, sys: &System, done: &mut Vec<Fault>) {
        let mut was = std::mem::take(&mut self.grows);
        for (pid, p) in sys.processes() {
            let pid = pid.as_u32();
            let mut seen = was.remove(&pid).filter(|s| s.0 == p.start_time()).unwrap_or((p.start_time(), vec![]));
            seen.1.push((p.virtual_memory(), handles(pid)));
            if seen.1.len() > GROWS {
                seen.1.remove(0);
            }
            let (memory, open): (Vec<u64>, Vec<u64>) = seen.1.iter().copied().unzip();
            for (handles, leak) in [(false, leak(&memory, 400 << 20)), (true, leak(&open, 5000))] {
                let Some((from, to)) = leak else { continue };
                done.push(Fault::new(utc_now(), p.name().to_string_lossy().into_owned(), exe(p), What::Leak { handles, from, to, mins: GROWS as u32 - 1 }));
                seen.1.clear(); // told once; again only when it goes on for as long as this
            }
            self.grows.insert(pid, seen);
        }
    }
}

/// Grew from look to look without ever giving anything back, by `least` and by two fifths or more.
fn leak(v: &[u64], least: u64) -> Option<(u64, u64)> {
    let (from, to) = (*v.first()?, *v.last()?);
    let climbs = v.windows(2).filter(|w| w[1] > w[0]).count();
    let falls = v.windows(2).any(|w| w[1] < w[0] - w[0] / 50);
    (v.len() >= GROWS && !falls && climbs * 5 >= (v.len() - 1) * 4 && to - from >= least && to >= from + from * 2 / 5).then_some((from, to))
}

fn handles(pid: u32) -> u64 {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{GetProcessHandleCount, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION}};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return 0;
        }
        let mut n = 0;
        GetProcessHandleCount(h, &mut n);
        CloseHandle(h);
        n as u64
    }
}

// ---------- the file: a fault in a line, the fields separated by tabs ----------
fn line(f: &Fault) -> Option<String> {
    let what = match &f.what {
        What::Stuck { cause, secs, back } => {
            let (c, who) = match cause {
                Cause::Deadlock => ("deadlock", ""),
                Cause::Busy => ("busy", ""),
                Cause::Other(w) => ("other", w.as_str()),
                Cause::OwnLock => ("lock", ""),
                Cause::Disk => ("disk", ""),
                Cause::LowMemory => ("memory", ""),
                Cause::Unknown => ("unknown", ""),
            };
            format!("stuck\t{c}\t{who}\t{secs}\t{}", *back as u8)
        }
        What::Leak { handles, from, to, mins } => format!("leak\t{}\t{from}\t{to}\t{mins}", *handles as u8),
        _ => return None, // Windows keeps the others
    };
    Some(format!("{}\t{}\t{}\t{what}", f.utc, f.app, f.path))
}

fn parse(l: &str) -> Option<Fault> {
    let p: Vec<&str> = l.split('\t').collect();
    let &[utc, app, path, kind, a, b, c, d] = p.as_slice() else { return None };
    super::day(utc).filter(|_| utc.len() == 19 && !app.is_empty())?;
    let what = match kind {
        "stuck" => {
            let cause = match a {
                "deadlock" => Cause::Deadlock,
                "busy" => Cause::Busy,
                "other" => Cause::Other(b.into()),
                "lock" => Cause::OwnLock,
                "disk" => Cause::Disk,
                "memory" => Cause::LowMemory,
                _ => Cause::Unknown,
            };
            What::Stuck { cause, secs: c.parse().ok()?, back: d == "1" }
        }
        "leak" => What::Leak { handles: a == "1", from: b.parse().ok()?, to: c.parse().ok()?, mins: d.parse().ok()? },
        _ => return None,
    };
    Some(Fault::new(utc.into(), app.into(), path.into(), what))
}

pub(super) fn read_kept(path: &Path) -> Vec<Fault> {
    std::fs::read(path).map(|b| String::from_utf8_lossy(&b).lines().filter_map(parse).collect()).unwrap_or_default()
}

fn keep(path: &Path, new: &[Fault]) {
    let _ = path.parent().map(std::fs::create_dir_all);
    let text: String = new.iter().filter_map(line).map(|l| l + "\n").collect();
    let kept = std::fs::read(path).map(|b| String::from_utf8_lossy(&b).lines().map(String::from).collect::<Vec<_>>()).unwrap_or_default();
    if kept.len() >= MOST_KEPT {
        let _ = crate::store::replace(path, &(kept[kept.len() - MOST_KEPT / 2..].join("\n") + "\n" + &text));
    } else if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(text.as_bytes());
    }
}

/// `all` with the new ones among them.
pub fn with(mut all: Vec<Fault>, new: Vec<Fault>) -> Vec<Fault> {
    all.extend(new);
    group(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stuck(busy: f64, disk: f64, waits: Option<Cause>, low_memory: bool) -> Cause {
        Stuck { utc: String::new(), app: String::new(), path: String::new(), secs: 15.0, cpu: None, busy, disk, waits, low_memory }.cause()
    }

    #[test]
    fn the_clearest_sign_is_the_cause() {
        assert_eq!(stuck(9.0, 0.0, None, false), Cause::Busy);
        assert_eq!(stuck(9.0, 0.0, Some(Cause::Other("b.exe".into())), false), Cause::Other("b.exe".into()));
        assert_eq!(stuck(0.0, 9.0, Some(Cause::OwnLock), false), Cause::Disk, "the lock is held while the files are read");
        assert_eq!(stuck(0.0, 9.0, None, true), Cause::LowMemory);
        assert_eq!(stuck(1.0, 1.0, Some(Cause::OwnLock), false), Cause::OwnLock);
        assert_eq!(stuck(0.0, 0.0, None, false), Cause::Unknown);
    }

    #[test]
    fn only_steady_growth_is_a_leak() {
        let mb = 1u64 << 20;
        let up: Vec<u64> = (0..GROWS as u64).map(|i| (500 + i * 40) * mb).collect();
        assert_eq!(leak(&up, 400 * mb), Some((500 * mb, 1060 * mb)));
        assert_eq!(leak(&up[1..], 400 * mb), None, "not long enough");
        let mut saw = up.clone();
        saw[7] = 500 * mb;
        assert_eq!(leak(&saw, 400 * mb), None, "it gave memory back");
        let step: Vec<u64> = (0..GROWS).map(|i| if i < 7 { 500 * mb } else { 1100 * mb }).collect();
        assert_eq!(leak(&step, 400 * mb), None, "it opened one large thing");
    }

    #[test]
    fn lines_survive_the_file() {
        let all = [
            Fault::new("2026-12-28 13:44:13".into(), "a.exe".into(), r"C:\a.exe".into(), What::Stuck { cause: Cause::Other("b.exe".into()), secs: 12, back: true }),
            Fault::new("2026-12-28 13:45:13".into(), "a.exe".into(), String::new(), What::Leak { handles: true, from: 100, to: 9000, mins: 14 }),
        ];
        for f in &all {
            assert_eq!(parse(&line(f).unwrap()).as_ref(), Some(f));
        }
        assert_eq!(parse("rubbish"), None);
        assert_eq!(parse("2026-12-28 13:44:13\t\t\tstuck\tbusy\t\t3\t1"), None, "no name");
    }
}
