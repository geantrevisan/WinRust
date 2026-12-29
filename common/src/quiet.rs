//! "Do not disturb": one switch for everything WinRust shows by itself, kept as a file that is there while it is on.
//! The notification centre (wintools) and the bar's quick settings turn the same one. An empty file holds until it is turned
//! off; one with a time in it (seconds since 1970) holds until then.
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, RegisterWindowMessageW};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Off,
    On,
    /// On until this moment, in seconds since 1970.
    Until(u64),
}

fn flag() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\notifications.quiet"))
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What a file with this text means at `now`; `None` = there is no file.
fn parse(text: Option<&str>, now: u64) -> State {
    let Some(text) = text else { return State::Off };
    match text.trim().parse::<u64>() {
        Ok(t) if t <= now => State::Off,
        Ok(t) => State::Until(t),
        Err(_) => State::On, // empty, or written by a version that knows more: better quiet than not
    }
}

pub fn state() -> State {
    let Some(p) = flag() else { return State::Off };
    match std::fs::read_to_string(&p) {
        Ok(s) => parse(Some(&s), now()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => State::Off,
        Err(_) => State::On,
    }
}

pub fn on() -> bool {
    state() != State::Off
}

/// Turns it on until it is turned off, or off, and tells the other programs.
pub fn set(on: bool) {
    put(if on { State::On } else { State::Off });
}

/// As `set`, with a time it ends at by itself.
pub fn put(to: State) {
    let Some(p) = flag() else { return };
    if to == State::Off {
        let _ = std::fs::remove_file(p);
    } else {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, if let State::Until(t) = to { t.to_string() } else { String::new() });
    }
    tell();
}

/// Asks everyone to read the switch, and who may break it (`notice_rules`), again.
pub fn tell() {
    unsafe { PostMessageW(HWND_BROADCAST, msg(), 0, 0) };
}

/// The broadcast message a window gets when the switch was turned: ask `on()` again.
pub fn msg() -> u32 {
    static M: AtomicU32 = AtomicU32::new(0);
    match M.load(Relaxed) {
        0 => {
            let n: Vec<u16> = "WinRustQuietChanged\0".encode_utf16().collect();
            let m = unsafe { RegisterWindowMessageW(n.as_ptr()) };
            M.store(m, Relaxed);
            m
        }
        m => m,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_ends_it_and_an_empty_file_does_not() {
        assert_eq!(parse(None, 100), State::Off);
        assert_eq!(parse(Some(""), 100), State::On);
        assert_eq!(parse(Some("160\r\n"), 100), State::Until(160));
        assert_eq!(parse(Some("100"), 100), State::Off);
        assert_eq!(parse(Some("something newer"), 100), State::On);
    }
}
