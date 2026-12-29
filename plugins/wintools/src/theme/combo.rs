//! The closed box of a drop-down list, painted like the panels around it. Opening, keys and the list itself are Windows' own.
use super::{classic, corner, field_height, label};
use crate::{anim, draw, gui::*};
use std::{cell::Cell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
};
use winrust_common::style::{self, pal};

const ID: usize = 0xC0B;

thread_local!(static SIZING: Cell<bool> = const { Cell::new(false) });

/// At the start and at each style change.
pub(super) fn dress(h: HWND) {
    let list = unsafe {
        let mut i: COMBOBOXINFO = std::mem::zeroed();
        i.cbSize = size_of::<COMBOBOXINFO>() as u32;
        SetWindowSubclass(h, Some(combo_proc), ID, 0);
        GetComboBoxInfo(h, &mut i);
        i.hwndList
    };
    unsafe { SetWindowTheme(list, w(if style::style().light() { "Explorer" } else { "DarkMode_Explorer" }).as_ptr(), null()) };
    send(h, CB_SETITEMHEIGHT, 0, px(if classic() { 18 } else { 26 }) as isize);
    tall(h);
}

/// The closed box as high as the fields beside it.
fn tall(h: HWND) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(h, &mut r) };
    if r.bottom - r.top != field_height() && !SIZING.replace(true) {
        let edge = r.bottom - r.top - send(h, CB_GETITEMHEIGHT, usize::MAX, 0) as i32;
        send(h, CB_SETITEMHEIGHT, usize::MAX, (field_height() - edge) as isize);
        SIZING.set(false);
    }
}

/// A row of the open list; in Windows 98 the text in the closed box, too.
pub(super) fn draw_item(d: &DRAWITEMSTRUCT) {
    let p = pal();
    let on = d.itemState & ODS_SELECTED != 0;
    let mut name = vec![0u16; send(d.hwndItem, CB_GETLBTEXTLEN, d.itemID as usize, 0).max(0) as usize + 1];
    send(d.hwndItem, CB_GETLBTEXT, d.itemID as usize, name.as_mut_ptr() as isize);
    draw::buffered(d.hDC, d.rcItem, |dc, r| {
        let old = unsafe { SelectObject(dc, send(d.hwndItem, WM_GETFONT, 0, 0) as HGDIOBJ) };
        draw::fill(dc, &r, if on && classic() { p.accent } else { p.bg });
        if on && !classic() {
            let pill = RECT { left: r.left + px(2), top: r.top + 1, right: r.right - px(2), bottom: r.bottom - 1 };
            draw::round(dc, &pill, corner(10), anim::mix(p.bg, p.accent, 0.28), None);
        }
        let ink = if on && classic() { draw::on(p.accent) } else { p.text };
        label(dc, &from_w(&name), RECT { left: r.left + px(if classic() { 3 } else { 9 }), ..r }, ink, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
        unsafe { SelectObject(dc, old) };
    });
}

fn paint(h: HWND) {
    let p = pal();
    let mut at = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut at);
        ScreenToClient(h, &mut at);
    }
    let (cx, cy) = client(h);
    let open = send(h, CB_GETDROPPEDSTATE, 0, 0) != 0;
    let hot = anim::hover(h, draw::inside(&RECT { left: 0, top: 0, right: cx, bottom: cy }, (at.x, at.y)) && !open);
    let focus = open || unsafe { GetFocus() } == h;
    let (name, font) = (text(h), send(h, WM_GETFONT, 0, 0) as HGDIOBJ);
    draw::paint(h, |dc, r| {
        draw::fill(dc, &r, p.bg);
        draw::round(dc, &r, corner(12), anim::mix(style::card(), p.text, hot * 0.05), Some(if focus { p.accent } else { p.line }));
        let old = unsafe { SelectObject(dc, font) };
        label(dc, &name, RECT { left: px(10), right: r.right - px(28), ..r }, p.text, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
        unsafe { SelectObject(dc, old) };
        draw::glyph(dc, "\u{E70D}", RECT { left: r.right - px(28), right: r.right - px(6), ..r }, p.dim, 7);
    });
}

unsafe extern "system" fn combo_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let next = || unsafe { DefSubclassProc(h, msg, wp, lp) };
    match msg {
        WM_NCDESTROY => {
            unsafe { RemoveWindowSubclass(h, Some(combo_proc), ID) };
            next()
        }
        WM_SIZE => {
            let done = next();
            tall(h); // a move with the height of the list measures the box by its font again
            done
        }
        _ if classic() => next(),
        WM_PAINT => {
            paint(h);
            0
        }
        WM_ERASEBKGND => 1,
        // Windows paints its own box at once in all of these
        WM_SETFOCUS | WM_KILLFOCUS | WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_KEYDOWN | WM_KEYUP | WM_CHAR | WM_MOUSEWHEEL | WM_COMMAND | WM_CAPTURECHANGED
        | WM_ENABLE | CB_SETCURSEL | CB_SHOWDROPDOWN => {
            let done = next();
            unsafe { RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_NOERASE) };
            done
        }
        _ => next(),
    }
}
