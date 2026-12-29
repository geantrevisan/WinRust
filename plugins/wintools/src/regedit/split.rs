//! The line between the keys and the values: it is dragged with the mouse. A wider window keeps the shares of both.
use crate::gui::*;
use std::{cell::Cell, ptr::null_mut};

thread_local! {
    static SHARE: Cell<f32> = const { Cell::new(1.0 / 3.0) }; // of the window's width, for the keys
    static DRAG: Cell<Option<i32>> = const { Cell::new(None) }; // where the line was taken, from its left side
}

pub(super) fn gap() -> i32 {
    px(8)
}

/// The room around the controls.
pub(super) fn edge() -> i32 {
    px(12)
}

/// Where the tree and the list begin, below the path.
pub(super) fn top() -> i32 {
    px(12) + crate::theme::field_height()
}

/// Whether the pointer is on the line at `line`, in a gap `gap` wide, and not in the room around the controls.
fn on_line((x, y): (i32, i32), line: i32, gap: i32, top: i32) -> bool {
    y >= top && (line..line + gap).contains(&x)
}

/// Neither side goes away: a window too narrow for both keeps the keys.
fn fit(share: f32, cx: i32, least: i32) -> i32 {
    ((cx as f32 * share) as i32).min(cx - least).max(least)
}

/// Where the line is in a window of `cx`.
pub(super) fn left(cx: i32) -> i32 {
    fit(SHARE.get(), cx, px(120))
}

/// The mouse on the window itself: between the two controls that is the line. false: not ours.
pub(super) fn mouse(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    let (at, cx) = (crate::draw::point(lp), client(h).0);
    let x = at.0;
    unsafe {
        match msg {
            WM_SETCURSOR if wp as HWND == h && (lp & 0xffff) as u32 == HTCLIENT => {
                let mut at = POINT { x: 0, y: 0 };
                GetCursorPos(&mut at);
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(h, &mut at);
                if !on_line((at.x, at.y), left(cx), gap(), top()) {
                    return false;
                }
                SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE));
            }
            WM_LBUTTONDOWN if on_line(at, left(cx), gap(), top()) => {
                DRAG.set(Some(x - left(cx)));
                SetCapture(h);
            }
            WM_MOUSEMOVE => {
                let Some(from) = DRAG.get().filter(|_| cx > 0) else { return false };
                SHARE.set(fit((x - from) as f32 / cx as f32, cx, px(120)) as f32 / cx as f32);
                send(h, WM_SIZE, 0, 0);
            }
            WM_LBUTTONUP if DRAG.get().is_some() => _ = ReleaseCapture(),
            WM_CAPTURECHANGED => DRAG.set(None), // also Alt+Tab in the middle of it
            _ => return false,
        }
    }
    true
}

#[test]
fn the_line_is_only_between_the_two() {
    let on = |x, y| on_line((x, y), 300, 8, 44);
    assert_eq!([on(300, 44), on(307, 500), on(308, 100), on(299, 100), on(303, 43), on(5, 100)], [true, true, false, false, false, false]);
}

#[test]
fn both_sides_stay_in_the_window() {
    assert_eq!([0.5, 0.0, -1.0, 1.0, 2.0].map(|s| fit(s, 1000, 120)), [500, 120, 120, 880, 880]);
    assert_eq!(fit(0.5, 150, 120), 120);
}
