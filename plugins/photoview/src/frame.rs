//! The window around the picture: a title row on the picture's own ground with the buttons the user chose
//! (`common::style::caption`), or Windows' title bar in Windows 98 and contrast themes. In full screen there is neither.
use crate::BG;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::{Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE}, Gdi::{CreateSolidBrush, DeleteObject, FillRect, HDC, RedrawWindow, RDW_FRAME, RDW_INVALIDATE}},
    UI::{HiDpi::GetDpiForSystem, WindowsAndMessaging::{GetClientRect, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE}},
};
use winrust_common::style::{caption::{Frame, Inks}, rgb};

thread_local! { static FRAME: Frame = const { Frame::new() } }

pub(super) const GROUND: u32 = rgb(BG[2], BG[1], BG[0]);

fn dpi() -> i32 {
    unsafe { GetDpiForSystem() as i32 }
}

/// Before the window is made.
pub(super) fn load() {
    FRAME.with(Frame::load);
}

/// The height of the title row; the picture's area begins below it.
pub(super) fn row() -> i32 {
    FRAME.with(|f| f.row(dpi()))
}

/// The size of the picture's area. Everything else in this program counts from its corner.
pub(super) fn area(hwnd: HWND) -> RECT {
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    RECT { bottom: (rc.bottom - row()).max(0), ..rc }
}

/// A mouse message with its point counted from the corner of the picture's area.
pub(super) fn inside(msg: u32, lp: LPARAM) -> LPARAM {
    if !matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK) {
        return lp;
    }
    let y = (lp >> 16) as i16 as i32 - row();
    ((y as i16 as isize) << 16) | (lp & 0xFFFF)
}

pub(super) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    unsafe { FRAME.with(|f| f.row_message(hwnd, msg, wp, lp, dpi())) }
}

/// The title has changed.
pub(super) fn retitled(hwnd: HWND) {
    unsafe { FRAME.with(|f| f.repaint(hwnd)) };
}

pub(super) unsafe fn draw(hwnd: HWND, dc: HDC, cw: i32) {
    let inks = Inks { ground: GROUND, text: rgb(236, 236, 240), dim: rgb(142, 142, 147) };
    unsafe {
        FRAME.with(|f| f.show_row(hwnd, dc, cw, dpi(), &inks, |mem, r| {
            let b = CreateSolidBrush(GROUND);
            FillRect(mem, &r, b);
            DeleteObject(b as _);
        }));
    }
}

/// The viewer keeps a neutral canvas for photos; the native frame follows WinRust.
pub(super) fn apply(hwnd: HWND) {
    let (dark, caption, text) = if winrust_common::style::high_contrast() {
        // Leave the caption and its buttons to Windows when a contrast theme is active.
        (false, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_DEFAULT)
    } else {
        let p = winrust_common::style::pal();
        (!winrust_common::style::style().light(), p.bg, p.text)
    };
    let set = |attr: i32, value: u32| unsafe { DwmSetWindowAttribute(hwnd, attr as u32, (&raw const value).cast(), size_of::<u32>() as u32) };
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark));
    // The immersive flag alone can keep a light caption when Windows uses Light.
    // Older Windows without explicit caption colors retains its own native frame.
    set(DWMWA_CAPTION_COLOR, caption);
    set(DWMWA_TEXT_COLOR, text);
    winrust_common::style::menus(); // the right-click menu follows too
}

pub(super) fn refresh(hwnd: HWND) {
    winrust_common::style::reload();
    apply(hwnd);
    unsafe { FRAME.with(|f| f.refresh(hwnd)) };
    unsafe { RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_FRAME | RDW_INVALIDATE) };
}
