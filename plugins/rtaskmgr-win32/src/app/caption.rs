//! The title row above the page and the side bar, with the buttons the user chose for WinRust's windows
//! (`common::style::caption`). Windows 98 and contrast themes keep Windows' title bar: then there is no such row.
use super::*;
use winapi::shared::windef::HWND;
use winrust_common::style::caption::{Frame, Inks};

thread_local! { static FRAME: Frame = const { Frame::new() } }

fn dpi(s: f64) -> i32 {
    (s * 96.0).round() as i32
}

/// The height of the row; the layout begins below it.
pub(super) fn row(s: f64) -> i32 {
    FRAME.with(|f| f.row(dpi(s)))
}

pub fn message(hwnd: HWND, msg: u32, w: usize, l: isize, s: f64) -> Option<isize> {
    unsafe { FRAME.with(|f| f.row_message(hwnd as _, msg, w, l, dpi(s))) }
}

/// Reads the user's choice and lays the window out for it. The state must not be borrowed: the window gets messages.
pub fn refresh(hwnd: HWND) {
    unsafe { FRAME.with(|f| f.refresh(hwnd as _)) }
}

/// How much higher than with Windows' title bar the client area is, px. The saved size is without it, or the window would
/// grow by this at every start.
pub(super) fn gained(hwnd: HWND) -> i32 {
    unsafe { FRAME.with(|f| f.gained(hwnd as _)) }
}

/// Draws the row over the top of `lay`. The side bar goes on to the top of the window only when it is wide enough for what is there.
pub(super) fn draw(hwnd: HWND, g: &G, lay: &Lay) {
    let (th, r) = (g.th, R::new(0, 0, lay.client.r, row(g.s)));
    if r.b == 0 || !g.shown(r) {
        return;
    }
    let split = lay.nav.w() > g.px(NAV_W);
    g.fill(r, if split { th.bg } else { th.nav });
    if split {
        g.fill(R::new(0, 0, lay.nav.r, r.b), th.nav);
        g.vline(lay.nav.r - 1, 0, r.b, th.border);
    } else {
        g.hline(0, r.r, r.b - 1, th.border);
    }
    let inks = Inks { ground: if split { th.bg } else { th.nav }.c(), text: th.text.c(), dim: th.dim.c() };
    unsafe { FRAME.with(|f| f.paint_row(hwnd as _, g.dc as _, r.r, dpi(g.s), &inks)) }
}
