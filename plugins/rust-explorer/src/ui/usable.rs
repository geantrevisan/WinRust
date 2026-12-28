//! Which of the toolbar's file buttons can do something now: the others look switched off. Only a look: a click still goes to
//! the command, which asks again itself.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;

const ALL: u8 = 0x7F;
thread_local! {
    static USABLE: Cell<u8> = const { Cell::new(ALL) }; // a bit per CMD_GLYPHS
    static CLIPBOARD: Cell<bool> = const { Cell::new(true) }; // it holds something to paste
    static CONSOLE: RefCell<(PathBuf, bool)> = const { RefCell::new((PathBuf::new(), false)) }; // the folder asked last, a console starts there
}

/// The buttons in the order of `CMD_GLYPHS`: cut, copy, paste, rename, delete, PowerShell, PowerShell as administrator.
fn mask(selected: bool, folder: bool, zip: bool, clipboard: bool, console: bool) -> u8 {
    let change = selected && !zip;
    [selected, selected, clipboard && folder, change && folder, change, console, console]
        .iter().enumerate().fold(0, |m, (i, &on)| m | u8::from(on) << i)
}

pub(crate) fn usable(command: usize) -> bool { USABLE.get() >> command & 1 != 0 }

/// The selection, the folder or the clipboard changed: repaints the toolbar when that changes a button.
pub(crate) unsafe fn refresh() {
    let Some((list, chrome, dir)) = ST.with(|c| c.try_borrow().ok().map(|s| (s.list, s.tab, s.dir.clone()))) else { return };
    if list.is_null() || chrome.is_null() { return; } // also on a worker thread, which has no window state
    let selected = SendMessageW(list, LVM_GETSELECTEDCOUNT, 0, 0) > 0;
    let console = CONSOLE.with_borrow_mut(|(known, on)| {
        // a share that does not answer must not stop the window for the look of a button
        if *known != dir { *on = dir.to_string_lossy().starts_with(r"\\") || crate::console_dir(&dir); *known = dir.clone(); }
        *on
    });
    let now = mask(selected, !no_folder(&dir), crate::in_zip(), CLIPBOARD.get(), console);
    if USABLE.replace(now) != now { InvalidateRect(chrome, ptr::null(), 0); }
}

/// The clipboard changed.
pub(crate) unsafe fn clipboard_changed() {
    CLIPBOARD.set(crate::sh::can_paste());
    refresh();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_follow_the_selection_the_clipboard_and_the_place() {
        assert_eq!(mask(false, true, false, false, true), 0b110_0000);
        assert_eq!(mask(true, true, false, true, true), ALL);
        assert_eq!(mask(true, true, true, true, false), 0b000_0111, "inside an archive nothing is renamed or deleted");
        assert_eq!(mask(false, false, false, true, false), 0, "no folder to paste into");
    }
}
