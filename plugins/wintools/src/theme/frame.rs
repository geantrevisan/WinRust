//! The soft panel around an edit box, a list, a tree or a text: a rounded line in the palette's colour with room inside, which turns
//! to the accent while the keyboard is there, and a dim line of text while there is nothing to show. All of it is the control's own
//! non-client area, so the tools place and hide controls as before. Windows 98 keeps the sunken border of Windows.
use crate::{draw, gui::*};
use std::{cell::RefCell, collections::HashMap, ptr::null};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
};
use winrust_common::style::{self, Style, pal};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Frame {
    /// No line and the colour of the window: the calculator's display.
    Bare,
    /// One line of text, in the middle of the box.
    Field,
    /// Many lines of text.
    Text,
    /// A list or a tree: the rows bring their own room.
    Rows,
}

const ALL: [Frame; 4] = [Frame::Bare, Frame::Field, Frame::Text, Frame::Rows];
const ID: usize = 0xF4A;

thread_local!(static HINTS: RefCell<HashMap<isize, String>> = RefCell::new(HashMap::new()));

/// Windows 98: native borders, rows and buttons' tones as they always were.
pub fn classic() -> bool {
    style::style() == Style::Win98
}

/// The corner's diameter of panels, buttons and rows.
pub fn corner(v: i32) -> i32 {
    if style::style().square() { 0 } else { px(v) }
}

/// How high a box with one line of text is, and a drop-down list beside it.
pub fn field_height() -> i32 {
    px(if classic() { 24 } else { 32 })
}

/// Gives the control `h` a panel.
pub fn frame(h: HWND, kind: Frame) -> HWND {
    unsafe { SetWindowSubclass(h, Some(frame_proc), ID, kind as usize) };
    if matches!(kind, Frame::Text | Frame::Rows) && !h.is_null() {
        super::cover(h);
    }
    h
}

/// What `h` says while it is empty.
pub fn hint(h: HWND, text: &str) {
    HINTS.with_borrow_mut(|m| m.insert(h as isize, text.to_string()));
}

pub(super) fn framed(h: HWND) -> Option<Frame> {
    let mut kind = 0;
    (unsafe { GetWindowSubclass(h, Some(frame_proc), ID, &mut kind) } != 0).then(|| ALL[kind % ALL.len()])
}

/// The colour behind the contents of `h`.
pub(super) fn surface(h: HWND) -> u32 {
    if classic() || matches!(framed(h), None | Some(Frame::Bare)) { pal().bg } else { style::card() }
}

/// Room left at each side and on top of a box `height` high with lines of `line`: one line of text stands in the middle.
fn room(kind: Frame, height: i32, line: i32, unit: i32) -> (i32, i32) {
    match kind {
        Frame::Bare => (4 * unit / 96, ((height - line) / 2).max(0)),
        Frame::Field => (10 * unit / 96, ((height - line) / 2).max(1)),
        Frame::Text | Frame::Rows => (4 * unit / 96, 4 * unit / 96),
    }
}

/// The height of a line in the font of `h`.
fn line_height(h: HWND) -> i32 {
    unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, send(h, WM_GETFONT, 0, 0) as HGDIOBJ);
        let mut t: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(dc, &mut t);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        t.tmHeight
    }
}

/// The style changed: the native border comes back or goes.
pub(super) fn restyle(h: HWND) {
    if framed(h).is_none() {
        return;
    }
    unsafe {
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        SetWindowLongW(h, GWL_EXSTYLE, if classic() { ex | WS_EX_CLIENTEDGE } else { ex & !WS_EX_CLIENTEDGE } as i32);
        SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

/// The text of a read-only box; its scroll bar is there only when the text needs it.
pub fn set_text_box(h: HWND, s: &str) {
    set_text(h, s);
    fit_bar(h);
    margins(h); // the box forgets them when its bar comes or goes
}

/// Room between the panel and the text of a box of many lines.
fn margins(h: HWND) {
    let (cx, cy) = client(h);
    if !classic() && framed(h) == Some(Frame::Text) {
        let r = RECT { left: px(8), top: px(6), right: cx - px(8), bottom: cy - px(4) };
        send(h, EM_SETRECT, 0, &r as *const _ as isize);
        unsafe { InvalidateRect(h, null(), 1) };
    }
}

fn fit_bar(h: HWND) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    send(h, EM_GETRECT, 0, &mut r as *mut _ as isize);
    let long = send(h, EM_GETLINECOUNT, 0, 0) as i32 * line_height(h) > r.bottom - r.top;
    unsafe {
        if long != (GetWindowLongW(h, GWL_STYLE) as u32 & WS_VSCROLL != 0) {
            ShowScrollBar(h, SB_VERT, long as i32);
        }
    }
}

/// The class of a control in small letters.
pub(super) fn class(h: HWND) -> String {
    let mut name = [0u16; 64];
    unsafe { GetClassNameW(h, name.as_mut_ptr(), 64) };
    from_w(&name).to_ascii_lowercase()
}

fn empty(h: HWND) -> bool {
    match class(h).as_str() {
        "listbox" => send(h, LB_GETCOUNT, 0, 0) == 0,
        "syslistview32" => send(h, LVM_GETITEMCOUNT, 0, 0) == 0,
        "systreeview32" => send(h, TVM_GETCOUNT, 0, 0) == 0,
        _ => unsafe { GetWindowTextLengthW(h) == 0 },
    }
}

fn paint_hint(h: HWND) {
    let Some(s) = HINTS.with_borrow(|m| m.get(&(h as isize)).cloned()).filter(|_| empty(h)) else { return };
    let (cx, cy) = client(h);
    if framed(h) == Some(Frame::Field) {
        // over Windows' own cue, which is too faint on the dark styles
        unsafe {
            HideCaret(h);
            let dc = GetDC(h);
            let old = SelectObject(dc, super::ui_font());
            let r = RECT { left: 0, top: 0, right: cx, bottom: cy };
            draw::fill(dc, &r, surface(h));
            super::label(dc, &s, RECT { left: px(1), ..r }, pal().dim, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
            SelectObject(dc, old);
            ReleaseDC(h, dc);
            ShowCaret(h);
        }
        return;
    }
    unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, super::ui_font());
        let (_, tall) = winrust_common::dwrite::measure_text(dc, &s, cx - px(16), DT_WORDBREAK | DT_NOPREFIX);
        let top = ((cy - tall) * 2 / 5).max(0);
        SetBkMode(dc, TRANSPARENT as i32);
        winrust_common::dwrite::draw_text(dc, &s, RECT { left: px(8), top, right: cx - px(8), bottom: top + tall }, pal().dim, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
    }
}

/// The line of the panel with the keyboard: softer around a large one, whose selected row shows it too.
fn ring(kind: Frame) -> u32 {
    crate::anim::mix(pal().line, pal().accent, if kind == Frame::Field { 1.0 } else { 0.6 })
}

fn paint_frame(h: HWND, kind: Frame) {
    unsafe {
        let (mut r, mut inner): (RECT, RECT) = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        GetClientRect(h, &mut inner);
        MapWindowPoints(h, std::ptr::null_mut(), (&mut inner as *mut RECT).cast(), 2);
        let (x, y) = (r.left, r.top);
        OffsetRect(&mut r, -x, -y);
        let dc = GetWindowDC(h);
        ExcludeClipRect(dc, inner.left - x, inner.top - y, inner.right - x, inner.bottom - y);
        for (bar, there) in [(OBJID_VSCROLL, WS_VSCROLL), (OBJID_HSCROLL, WS_HSCROLL)] {
            let mut s: SCROLLBARINFO = std::mem::zeroed();
            s.cbSize = size_of::<SCROLLBARINFO>() as u32;
            if GetWindowLongW(h, GWL_STYLE) as u32 & there != 0 && GetScrollBarInfo(h, bar, &mut s) != 0 {
                ExcludeClipRect(dc, s.rcScrollBar.left - x, s.rcScrollBar.top - y, s.rcScrollBar.right - x, s.rcScrollBar.bottom - y);
            }
        }
        draw::buffered(dc, r, |dc, r| {
            draw::fill(dc, &r, pal().bg);
            if kind != Frame::Bare {
                draw::round(dc, &r, corner(12), surface(h), Some(if GetFocus() == h { ring(kind) } else { pal().line }));
            }
        });
        ReleaseDC(h, dc);
    }
}

unsafe extern "system" fn frame_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, kind: usize) -> LRESULT {
    let next = |lp| unsafe { DefSubclassProc(h, msg, wp, lp) };
    if msg == WM_NCDESTROY {
        HINTS.with_borrow_mut(|m| m.remove(&(h as isize)));
        unsafe { RemoveWindowSubclass(h, Some(frame_proc), ID) };
        return next(lp);
    }
    if msg == WM_PAINT {
        let done = next(lp);
        paint_hint(h);
        return done;
    }
    // the edit box writes its cue at once here
    if matches!(msg, WM_CHAR | WM_KEYDOWN | WM_SETFOCUS | WM_KILLFOCUS | WM_CUT | WM_CLEAR | WM_UNDO | WM_SETTEXT) && kind == Frame::Field as usize {
        let done = next(lp);
        if msg == WM_SETFOCUS || msg == WM_KILLFOCUS {
            unsafe { SendMessageW(h, WM_NCPAINT, 1, 0) }; // the ring
        }
        paint_hint(h);
        return done;
    }
    if classic() {
        return next(lp);
    }
    let kind = ALL[kind % ALL.len()];
    match msg {
        WM_NCCALCSIZE => {
            // the window's rectangle comes in, the client's goes out; Windows takes the scroll bars off what is left
            let r = unsafe { &mut *(lp as *mut RECT) };
            let height = r.bottom - r.top;
            let (side, top) = room(kind, height, if matches!(kind, Frame::Bare | Frame::Field) { line_height(h) } else { 0 }, px(96));
            r.left += side;
            r.right = (r.right - side).max(r.left);
            r.top += top;
            r.bottom = (r.bottom - top).max(r.top);
            next(lp)
        }
        // the line around it tells where the keyboard is
        WM_NCPAINT | WM_SETFOCUS | WM_KILLFOCUS => {
            let done = next(lp);
            paint_frame(h, kind);
            done
        }
        WM_NCHITTEST => match next(lp) as u32 {
            HTNOWHERE | HTBORDER => HTCLIENT as LRESULT, // the room around the text belongs to it
            hit => hit as i32 as LRESULT,
        },
        WM_SIZE if kind == Frame::Text => {
            let done = next(lp);
            margins(h);
            if class(h) == "edit" {
                fit_bar(h);
                margins(h);
            }
            unsafe { InvalidateRect(h, null(), 1) };
            done
        }
        _ => next(lp),
    }
}

#[test]
fn a_line_of_text_stands_in_the_middle_of_its_box() {
    assert_eq!(room(Frame::Field, 32, 16, 96), (10, 8));
    assert_eq!(room(Frame::Field, 64, 32, 192), (20, 16));
    assert_eq!((room(Frame::Field, 10, 16, 96), room(Frame::Bare, 0, 16, 96)), ((10, 1), (4, 0))); // not placed yet, or too low
    assert_eq!(room(Frame::Rows, 300, 0, 144), (6, 6));
    assert!(ALL.iter().enumerate().all(|(i, &k)| k as usize == i));
}
