//! Scroll bars in the colours of the panel they are in. Windows' own bar stays below and does all the work: a small window lies on it, lets
//! the mouse through and paints the thumb where the real one is. Windows 98 shows the real one.
use super::{classic, corner, surface};
use crate::{anim::mix, draw, gui::*};
use std::{cell::RefCell, collections::HashMap, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
};
use winrust_common::style::pal;

const ID: usize = 0xBA5;
const HIDDEN: u32 = 0x8000; // STATE_SYSTEM_INVISIBLE

/// Where a bar is in the parent, and its thumb from the bar's own start.
#[derive(Clone, Copy, PartialEq, Default)]
struct Place {
    at: (i32, i32, i32, i32), // x, y, width, height; no width = there is no bar
    thumb: (i32, i32),
}

struct Cover {
    windows: [isize; 2], // vertical, horizontal
    shown: [Place; 2],
}

thread_local!(static COVERS: RefCell<HashMap<isize, Cover>> = RefCell::new(HashMap::new())); // by the control

/// The scroll bars of `h` take the look of the panel.
pub fn cover(h: HWND) {
    let class = w("wintools-bar");
    unsafe {
        let hinst = GetModuleHandleW(null());
        let wc = WNDCLASSW { lpfnWndProc: Some(bar_proc), hInstance: hinst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc); // again: it only fails
        let make = || CreateWindowExW(0, class.as_ptr(), null(), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 0, 0, GetParent(h), null_mut(), hinst, h.cast()) as isize;
        SetWindowLongW(h, GWL_STYLE, GetWindowLongW(h, GWL_STYLE) | WS_CLIPSIBLINGS as i32);
        let windows = [make(), make()];
        COVERS.with_borrow_mut(|m| m.insert(h as isize, Cover { windows, shown: [Place::default(); 2] }));
        SetWindowSubclass(h, Some(control_proc), ID, 0);
    }
}

fn place_of(h: HWND, down: bool) -> Place {
    unsafe {
        let mut s: SCROLLBARINFO = std::mem::zeroed();
        s.cbSize = size_of::<SCROLLBARINFO>() as u32;
        let there = GetWindowLongW(h, GWL_STYLE) as u32 & (WS_VISIBLE | if down { WS_VSCROLL } else { WS_HSCROLL });
        if classic() || there.count_ones() < 2 || GetScrollBarInfo(h, if down { OBJID_VSCROLL } else { OBJID_HSCROLL }, &mut s) == 0 || s.rgstate[0] & HIDDEN != 0 {
            return Place::default();
        }
        let mut r = s.rcScrollBar;
        MapWindowPoints(null_mut(), GetParent(h), (&mut r as *mut RECT).cast(), 2);
        Place { at: (r.left, r.top, r.right - r.left, r.bottom - r.top), thumb: (s.xyThumbTop, s.xyThumbBottom) }
    }
}

/// Puts the covers where the bars are now.
fn follow(h: HWND) {
    for i in 0..2 {
        let now = place_of(h, i == 0);
        let Some((bar, was)) = COVERS.with_borrow_mut(|m| m.get_mut(&(h as isize)).map(|c| (c.windows[i] as HWND, std::mem::replace(&mut c.shown[i], now)))) else { return };
        if was == now {
            continue;
        }
        let (x, y, cx, cy) = now.at;
        unsafe {
            if was.at != now.at {
                SetWindowPos(bar, HWND_TOP, x, y, cx, cy, SWP_NOACTIVATE | if cx > 0 { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW });
            }
            InvalidateRect(bar, null(), 0);
        }
    }
}

/// The thumb drawn in a bar `across` wide and `length` long: `thin` in the middle. The real one of a long list is only a dot, so a short
/// one is drawn longer, up to where the arrows are.
fn thumb((across, length): (i32, i32), (from, to): (i32, i32), thin: i32, down: bool) -> Option<RECT> {
    let side = (across - thin) / 2;
    if to - from < thin {
        return None;
    }
    let more = (thin * 5 - (to - from)).max(0);
    let long = to - from + more;
    let from = if more > 0 { (from - more / 2).min(length - across - long).max(across) } else { from };
    let to = from + long;
    Some(if down { RECT { left: side, right: side + thin, top: from, bottom: to } } else { RECT { left: from, right: to, top: side, bottom: side + thin } })
}

fn paint(bar: HWND) {
    let control = unsafe { GetWindowLongPtrW(bar, GWLP_USERDATA) } as HWND;
    let Some((place, down)) = COVERS.with_borrow(|m| m.get(&(control as isize)).map(|c| {
        let i = (c.windows[1] == bar as isize) as usize;
        (c.shown[i], i == 0)
    })) else { return };
    draw::paint(bar, |dc, r| {
        let back = surface(control);
        draw::fill(dc, &r, back);
        if let Some(t) = thumb(if down { (r.right, r.bottom) } else { (r.bottom, r.right) }, place.thumb, px(6), down) {
            draw::round(dc, &t, corner(6), mix(back, pal().text, 0.38), None);
        }
    });
}

unsafe extern "system" fn bar_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCCREATE => unsafe {
            SetWindowLongPtrW(h, GWLP_USERDATA, (*(lp as *const CREATESTRUCTW)).lpCreateParams as isize);
            DefWindowProcW(h, msg, wp, lp)
        },
        WM_NCHITTEST => HTTRANSPARENT as LRESULT, // on to the real bar
        WM_PAINT => {
            paint(h);
            0
        }
        WM_ERASEBKGND => 1,
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

unsafe extern "system" fn control_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    match msg {
        WM_NCDESTROY => {
            unsafe { RemoveWindowSubclass(h, Some(control_proc), ID) };
            for bar in COVERS.with_borrow_mut(|m| m.remove(&(h as isize))).map_or([0; 2], |c| c.windows) {
                unsafe { DestroyWindow(bar as HWND) };
            }
        }
        WM_NCPAINT | WM_PAINT | WM_WINDOWPOSCHANGED | WM_SHOWWINDOW | WM_STYLECHANGED | WM_VSCROLL | WM_HSCROLL | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => follow(h),
        _ => {}
    }
    done
}

#[test]
fn the_thumb_is_thin_and_in_the_middle() {
    let sides = |r: RECT| (r.left, r.top, r.right, r.bottom);
    assert_eq!(thumb((18, 200), (20, 60), 6, true).map(sides), Some((6, 20, 12, 60)));
    assert_eq!(thumb((18, 200), (20, 60), 6, false).map(sides), Some((20, 6, 60, 12)));
    assert!(thumb((18, 200), (0, 0), 6, true).is_none()); // nothing to scroll
    // a dot at the top, in the middle and at the end of a long list
    let ends = |thumb: Option<RECT>| thumb.map(|r| (r.top, r.bottom));
    assert_eq!(ends(thumb((18, 200), (18, 26), 6, true)), Some((18, 48)));
    assert_eq!(ends(thumb((18, 200), (96, 104), 6, true)), Some((85, 115)));
    assert_eq!(ends(thumb((18, 200), (174, 182), 6, true)), Some((152, 182)));
}
