//! What held the bar up. A step of its thread that took long, or a second full of messages, leaves a line in
//! `%LOCALAPPDATA%\WinRust\bar-slow.log`: "it hangs at times" can be looked up there. Step names, times and counts only: no
//! window titles, programs or files. The log stays small and never leaves the PC.

use super::*;
use std::time::Instant;

const LONG_MS: u128 = 80; // five missed frames: seen as a stop
const FULL: u32 = 400; // so many messages in a second are no work of a bar at rest
const QUIET_MS: u64 = 60_000; // the full seconds are told of once in this time
const LIMIT: u64 = 64 * 1024;

/// Runs a step of the bar's thread and notes when it took long. A menu that is open runs inside of the message that opened
/// it: only for steps that open none.
pub(crate) fn timed<T>(step: &'static str, id: usize, run: impl FnOnce() -> T) -> T {
    let from = Instant::now();
    let out = run();
    let took = from.elapsed().as_millis();
    if took >= LONG_MS { note(format!("{step} {id}: {took} ms")); }
    out
}

#[derive(Default)]
struct Second {
    from: u64,
    told: u64,
    all: u32,
    by: Vec<(u32, u32)>, // message, how often
}

impl Second {
    /// Counts a message; the line to write when the second that just ended was full.
    fn count(&mut self, now: u64, msg: u32) -> Option<String> {
        let mut line = None;
        if now.saturating_sub(self.from) >= 1000 {
            if self.all >= FULL && (self.told == 0 || now.saturating_sub(self.told) >= QUIET_MS) {
                self.told = now;
                self.by.sort_by_key(|b| std::cmp::Reverse(b.1));
                let most: Vec<String> = self.by.iter().take(3).map(|(m, n)| format!("{n} x {m:#x}")).collect();
                line = Some(format!("{} messages in a second: {}", self.all, most.join(", ")));
            }
            (self.from, self.all) = (now, 0);
            self.by.clear();
        }
        self.all += 1;
        match self.by.iter_mut().find(|b| b.0 == msg) { Some(b) => b.1 += 1, None => self.by.push((msg, 1)) }
        line
    }
}

/// Every message the bar's loop takes.
pub(crate) fn message(msg: u32) {
    thread_local!(static NOW: RefCell<Second> = RefCell::new(Second::default()));
    if let Some(line) = NOW.with_borrow_mut(|s| s.count(unsafe { now_ms() }, msg)) { note(line); }
}

fn note(line: String) {
    if cfg!(test) || BAR.load(Relaxed) == 0 { return; } // the start is measured on its own, a preview is no bar
    shared::spawn(move || {
        let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("WinRust")) else { return };
        let file = dir.join("bar-slow.log");
        if std::fs::metadata(&file).is_ok_and(|m| m.len() > LIMIT) { let _ = std::fs::rename(&file, dir.join("bar-slow.old.log")); }
        let _ = std::fs::create_dir_all(&dir);
        let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { zeroed() };
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        let when = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
            use std::io::Write as _;
            let _ = writeln!(f, "{when} {line}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_second_is_told_of_once_a_minute() {
        let mut s = Second::default();
        let fill = |s: &mut Second, at: u64| {
            for i in 0..FULL { assert_eq!(s.count(at, if i % 4 == 0 { 0xF } else { 0x113 }), None); }
        };
        s.count(5_000, 0x113);
        fill(&mut s, 5_100);
        assert_eq!(s.count(6_100, 0x113).unwrap(), "401 messages in a second: 301 x 0x113, 100 x 0xf");
        fill(&mut s, 6_200);
        assert_eq!(s.count(7_200, 0x113), None, "told of already");
        fill(&mut s, 70_000);
        assert!(s.count(71_500, 0x113).is_some());
    }

    #[test]
    fn a_calm_second_is_not_told_of() {
        let mut s = Second::default();
        assert!((0..500u64).all(|i| s.count(5_000 + i * 10, 0x113).is_none()));
    }
}
