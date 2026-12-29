//! What is around the page: the title row with the buttons the user chose (`common::style::caption`; Windows' title bar in
//! Windows 98 and contrast themes) and the scroll bar, in a window of its own so that it begins below that row.
use crate::paint::theme;
use crate::state::SIDE_W;
use crate::wide;
use std::{cell::Cell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, HDC},
    UI::{
        Controls::{SetScrollInfo, SetWindowTheme},
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        WindowsAndMessaging::*,
    },
};
use winrust_common::style::caption::{Frame, Inks};

thread_local! {
    static FRAME: Frame = const { Frame::new() };
    static BAR: Cell<HWND> = const { Cell::new(null_mut()) };
    static SHOWN: Cell<bool> = const { Cell::new(false) }; // the list is longer than the page
}

fn dpi(hwnd: HWND) -> i32 {
    match unsafe { GetDpiForWindow(hwnd) } { 0 => 96, d => d as i32 }
}

fn bar_w(hwnd: HWND) -> i32 {
    unsafe { GetSystemMetricsForDpi(SM_CXVSCROLL, dpi(hwnd) as u32) }
}

/// Before the window is made.
pub(crate) fn load() {
    FRAME.with(Frame::load);
}

pub(crate) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    FRAME.with(|f| f.row_message(hwnd, msg, wp, lp, dpi(hwnd)))
}

/// The user's choice or Windows' theme has changed.
pub(crate) unsafe fn refresh(hwnd: HWND) {
    FRAME.with(|f| f.refresh(hwnd));
}

/// The height of the title row: the page begins below it.
pub(crate) fn row(hwnd: HWND) -> i32 {
    FRAME.with(|f| f.row(dpi(hwnd)))
}

/// The size of the page. Everything else in this program counts from its corner.
pub(crate) unsafe fn page(hwnd: HWND) -> RECT {
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let bar = if SHOWN.get() { bar_w(hwnd) } else { 0 };
    RECT { left: 0, top: 0, right: (rc.right - bar).max(0), bottom: (rc.bottom - row(hwnd)).max(0) }
}

/// A mouse message with its point counted from the corner of the page.
pub(crate) fn inside(hwnd: HWND, msg: u32, lp: LPARAM) -> LPARAM {
    if !matches!(msg, WM_MOUSEMOVE | WM_LBUTTONUP | WM_RBUTTONUP) {
        return lp;
    }
    let y = (lp >> 16) as i16 as i32 - row(hwnd);
    ((y as i16 as isize) << 16) | (lp & 0xFFFF)
}

/// A window that is all scroll bar. The control of this kind has no dark theme without a manifest for Common Controls 6.
unsafe extern "system" fn bar_proc(bar: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_VSCROLL => SendMessageW(GetParent(bar), msg, wp, lp),
        _ => DefWindowProcW(bar, msg, wp, lp),
    }
}

/// Shows where the list is. This can send messages to the window: its state must not be borrowed.
pub(crate) unsafe fn scroll_bar(hwnd: HWND, page: u32, end: i32, at: i32) {
    if BAR.get().is_null() {
        let name = wide("WinRustShortcutsBar");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(bar_proc), lpszClassName: name.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..Default::default() });
        BAR.set(CreateWindowExW(0, name.as_ptr(), null(), WS_CHILD | WS_VSCROLL, 0, 0, 0, 0, hwnd, null_mut(), null_mut(), null()));
        tint();
    }
    let bar = BAR.get();
    let info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, nMax: end - 1, nPage: page, nPos: at, ..Default::default() };
    SetScrollInfo(bar, SB_VERT, &info, 1);
    let show = end > page as i32;
    SHOWN.set(show);
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let (top, w) = (row(hwnd), bar_w(hwnd));
    SetWindowPos(bar, null_mut(), rc.right - w, top, w, (rc.bottom - top).max(0), SWP_NOZORDER | SWP_NOACTIVATE | if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW });
}

/// The scroll bar is Windows' own, in the light or the dark theme.
pub(crate) unsafe fn tint() {
    let name = if winrust_common::style::style().light() { "Explorer" } else { "DarkMode_Explorer" };
    if !BAR.get().is_null() {
        SetWindowTheme(BAR.get(), wide(name).as_ptr(), null());
    }
}

/// Draws the title row: the sidebar and the page go on to the top of the window.
pub(crate) unsafe fn draw(hwnd: HWND, dc: HDC) {
    let (t, dpi) = (theme(), dpi(hwnd));
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let side = (SIDE_W as f64 * dpi as f64 / 96.0).round() as i32;
    FRAME.with(|f| f.show_row(hwnd, dc, rc.right, dpi, &Inks { ground: t.bg, text: t.fg, dim: t.dim }, |mem, r| {
        for (left, right, colour) in [(0, side - 1, t.side), (side - 1, side, t.sep), (side, r.right, t.bg)] {
            let b = CreateSolidBrush(colour);
            FillRect(mem, &RECT { left, right, ..r }, b);
            DeleteObject(b);
        }
    }));
}
