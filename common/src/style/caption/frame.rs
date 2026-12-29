//! The frame of a window without Windows' title bar: its messages, and which of its buttons the pointer is at.
//!
//! The buttons still are the system's to Windows (HTMAXBUTTON opens the snap layouts), and the free part of the row is its
//! caption: dragging, double click and the system menu work as ever.
use super::{Caps, ROW_H, is_button, px};
use crate::style::{Style, high_contrast, style};
use std::{cell::Cell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{InvalidateRect, ScreenToClient},
    UI::{
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent},
        WindowsAndMessaging::*,
    },
};

const WM_NCMOUSELEAVE: u32 = 0x02A2; // not exported under the enabled features

/// The frame of a program's main window, in a `thread_local`. Call `load` before the window is made, `message` first in its
/// window procedure and `refresh` on `style::msg()` and when Windows' theme changes.
pub struct Frame {
    caps: Cell<Option<Caps>>, // None: Windows' own title bar stays
    pub(super) hot: Cell<u32>, // the button the pointer is at, HTNOWHERE: none
    pub(super) down: Cell<u32>,
    pub(super) front: Cell<bool>,
    on: Cell<bool>, // the window has no title bar of Windows now
    always: bool,
}

impl Frame {
    /// Windows 98 and a contrast theme keep Windows' own title bar.
    pub const fn new() -> Frame { Frame::made(None, false) }

    /// For a window whose page always reaches the top edge: there it has Windows' buttons.
    pub const fn always() -> Frame { Frame::made(Some(Caps::Flat), true) }

    const fn made(caps: Option<Caps>, always: bool) -> Frame {
        Frame { caps: Cell::new(caps), hot: Cell::new(HTNOWHERE), down: Cell::new(HTNOWHERE), front: Cell::new(true), on: Cell::new(false), always }
    }

    /// Reads the user's choice.
    pub fn load(&self) {
        let own = style() != Style::Win98 && !high_contrast();
        self.set(own.then(Caps::chosen).or(self.always.then_some(Caps::Flat)));
    }

    /// Shows these buttons; None: Windows' own title bar.
    pub fn set(&self, caps: Option<Caps>) { self.caps.set(caps) }

    pub fn caps(&self) -> Caps { self.caps.get().unwrap_or(Caps::Flat) }

    /// The height of the title row the window draws; 0 while Windows draws one, and in full screen.
    pub fn row(&self, dpi: i32) -> i32 { if self.on.get() { px(ROW_H, dpi) } else { 0 } }

    /// How much higher (px) the page's area became by leaving out Windows' title bar.
    ///
    /// # Safety
    /// `h` is a window of this thread.
    pub unsafe fn gained(&self, h: HWND) -> i32 {
        if !self.on.get() { return 0; }
        unsafe { GetSystemMetricsForDpi(SM_CYCAPTION, dpi_of(h) as u32) + border(h) }
    }

    /// Reads the choice again and has the window laid out for it.
    ///
    /// # Safety
    /// `h` is a window of this thread, whose state is not borrowed: it gets messages.
    pub unsafe fn refresh(&self, h: HWND) {
        self.load();
        unsafe {
            SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            InvalidateRect(h, null(), 0);
        }
    }

    /// Paints the title row again.
    ///
    /// # Safety
    /// `h` is a window of this thread.
    pub unsafe fn repaint(&self, h: HWND) {
        unsafe {
            if self.always { InvalidateRect(h, null(), 0); return; }
            if !self.on.get() { return; }
            let mut r = client(h);
            r.bottom = self.row(dpi_of(h));
            InvalidateRect(h, &r, 0);
        }
    }

    /// The frame messages of a window with a title row, drawn at `dpi`. None: the usual handling goes on.
    ///
    /// # Safety
    /// Called by the window procedure of `h` with what it got.
    pub unsafe fn row_message(&self, h: HWND, m: u32, wp: WPARAM, lp: LPARAM, dpi: i32) -> Option<LRESULT> {
        let row = self.row(dpi);
        unsafe { self.message(h, m, wp, lp, (row, dpi), |_, y, _| y < row) }
    }

    /// The same for a window with its buttons in a strip `band` (its height in px, the DPI). `free(x, y, width)`: whether the
    /// window is dragged by this client point.
    ///
    /// # Safety
    /// Called by the window procedure of `h` with what it got.
    pub unsafe fn message(&self, h: HWND, m: u32, wp: WPARAM, lp: LPARAM, (band, dpi): (i32, i32), free: impl FnOnce(i32, i32, i32) -> bool) -> Option<LRESULT> {
        unsafe {
            match m {
                WM_NCCALCSIZE => {
                    let on = self.caps.get().is_some() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
                    self.on.set(on);
                    if !on { return None; }
                    let r = lp as *mut RECT; // also the first field of NCCALCSIZE_PARAMS
                    let top = (*r).top;
                    let res = DefWindowProcW(h, m, wp, lp);
                    // a maximized window hangs over the edges of the screen by its sizing border
                    (*r).top = top + if IsZoomed(h) != 0 { border(h) } else { 0 };
                    Some(res)
                }
                WM_NCACTIVATE => { self.front.set(wp != 0); self.repaint(h); None }
                _ if !self.on.get() => None,
                WM_NCHITTEST => {
                    let usual = DefWindowProcW(h, m, wp, lp);
                    if usual != HTCLIENT as LRESULT { return Some(usual); }
                    let mut p = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
                    ScreenToClient(h, &mut p);
                    let cw = client(h).right;
                    Some(self.caps().part((cw, band, dpi), (p.x, p.y), IsZoomed(h) != 0, free(p.x, p.y, cw)) as LRESULT)
                }
                WM_NCMOUSEMOVE => {
                    let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
                    TrackMouseEvent(&mut leave);
                    self.at(h, if is_button(wp as u32) { wp as u32 } else { HTNOWHERE }, self.down.get());
                    is_button(wp as u32).then_some(0)
                }
                WM_NCMOUSELEAVE => { self.at(h, HTNOWHERE, HTNOWHERE); None }
                // the usual handling would paint the buttons of the old title bar here
                WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if is_button(wp as u32) => { self.at(h, wp as u32, wp as u32); Some(0) }
                WM_NCLBUTTONUP if is_button(wp as u32) => {
                    let held = self.down.get();
                    self.at(h, wp as u32, HTNOWHERE);
                    if held == wp as u32 {
                        let command = match held {
                            HTMINBUTTON => SC_MINIMIZE,
                            HTCLOSE => SC_CLOSE,
                            _ if IsZoomed(h) != 0 => SC_RESTORE,
                            _ => SC_MAXIMIZE,
                        };
                        self.at(h, HTNOWHERE, HTNOWHERE); // the window moves away from under the pointer
                        PostMessageW(h, WM_SYSCOMMAND, command as usize, lp);
                    }
                    Some(0)
                }
                _ => None,
            }
        }
    }

    unsafe fn at(&self, h: HWND, hot: u32, down: u32) {
        if (self.hot.replace(hot), self.down.replace(down)) != (hot, down) { unsafe { self.repaint(h) }; }
    }
}

impl Default for Frame {
    fn default() -> Frame { Frame::new() }
}

unsafe fn client(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { GetClientRect(h, &mut r) };
    r
}

unsafe fn dpi_of(h: HWND) -> i32 {
    match unsafe { GetDpiForWindow(h) } { 0 => 96, d => d as i32 }
}

unsafe fn border(h: HWND) -> i32 {
    unsafe {
        let dpi = dpi_of(h) as u32;
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}
