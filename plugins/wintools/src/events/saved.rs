//! A log saved as .evtx, opened next to the channels.
use super::{channel, ctl_h, load};
use crate::gui::*;
use windows_sys::Win32::System::EventLog::{EvtExportLog, EvtExportLogChannelPath, EvtExportLogFilePath};

/// A saved log stands in the box with its path. The names of channels have no backslash.
pub(super) fn is_file(log: &str) -> bool {
    log.contains('\\')
}

/// Puts a saved log in the box, once, and shows it.
pub(super) fn open_saved(h: HWND, file: &std::path::Path) {
    let Ok(file) = std::path::absolute(file) else { return };
    let (boxed, name) = (ctl_h(0), w(&file.to_string_lossy()));
    let had = send(boxed, CB_FINDSTRINGEXACT, usize::MAX, name.as_ptr() as isize);
    let at = if had >= 0 { had } else { send(boxed, CB_ADDSTRING, 0, name.as_ptr() as isize) };
    send(boxed, CB_SETCURSEL, at as usize, 0);
    load(h);
}

pub(super) fn ask(h: HWND) {
    if let Some(file) = open_file(h, "*.evtx|*.evtx|") {
        open_saved(h, &file);
    }
}

#[test]
fn a_path_is_not_a_channel() {
    assert!(is_file(r"C:\logs\old.evtx") && is_file(r"\\srv\logs\old.evtx"));
    assert!(!is_file("System") && !is_file("Microsoft-Windows-Kernel-Power/Thermal-Operational"));
}

/// Asks where to, then writes the channel (with the level filter) as .evtx. true = the file is written.
pub(super) fn export(h: HWND, query: &str) -> bool {
    let Some(mut to) = save_file(h, "", "*.evtx|*.evtx|") else { return false };
    if to.extension().is_none() {
        to.set_extension("evtx");
    }
    // written beside the target first: a failed export must not cost an older file
    let mut tmp = to.clone().into_os_string();
    tmp.push(format!(".{}.evtx", std::process::id()));
    let log = channel();
    let ok = unsafe { EvtExportLog(0, w(&log).as_ptr(), w(query).as_ptr(), w(&tmp.to_string_lossy()).as_ptr(), if is_file(&log) { EvtExportLogFilePath } else { EvtExportLogChannelPath }) } != 0
        && std::fs::rename(&tmp, &to).is_ok();
    if !ok {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        let _ = std::fs::remove_file(&tmp);
        os_error(h, &log, code);
    }
    ok
}
