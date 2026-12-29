use super::{MENU, fill, label, strip, tab_cross, ui_font};
use crate::{draw, gui::*};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::Shell::DefSubclassProc,
};
use winrust_common::style::pal;

pub(super) fn draw_menu(d: &DRAWITEMSTRUCT) {
    let p = pal();
    let (text, gutter) = MENU.with_borrow(|m| m.get(d.itemData).cloned()).unwrap_or_default();
    let hot = d.itemState & (ODS_SELECTED | ODS_HOTLIGHT) != 0;
    let checked = d.itemState & ODS_CHECKED != 0;
    fill(d.hDC, &d.rcItem, if hot { p.hover } else { p.bg });
    if text.is_empty() {
        let mid = (d.rcItem.top + d.rcItem.bottom) / 2;
        return fill(d.hDC, &RECT { top: mid, bottom: mid + 1, ..d.rcItem }, p.line);
    }
    let (name, key) = text.split_once('\t').unwrap_or((&text, ""));
    let pad = if gutter { px(22) } else { px(8) };
    let r = RECT { left: d.rcItem.left + pad, right: d.rcItem.right - px(8), ..d.rcItem };
    unsafe { SelectObject(d.hDC, ui_font()) };
    if checked {
        label(d.hDC, "✓", RECT { left: d.rcItem.left + px(6), right: d.rcItem.left + px(20), ..d.rcItem }, p.text, DT_CENTER);
    }
    label(d.hDC, name, r, p.text, DT_LEFT);
    label(d.hDC, key, r, p.dim, DT_RIGHT);
}

pub(super) fn measure_menu(h: HWND, m: &mut MEASUREITEMSTRUCT) {
    let (text, gutter) = MENU.with_borrow(|v| v.get(m.itemData).cloned()).unwrap_or_default();
    let expanded = text.replace('\t', "    ");
    let (cx, cy) = unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, ui_font());
        let sz = winrust_common::dwrite::measure_text(dc, &expanded, 0, DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        sz
    };
    m.itemWidth = (cx + if gutter { px(30) } else { px(16) }) as u32;
    m.itemHeight = if text.is_empty() { px(9) } else { cy + px(8) } as u32;
}

/// Push buttons are drawn whole, off screen first; other stages are left to the control.
pub(super) fn draw_button(c: &NMCUSTOMDRAW) -> Option<LRESULT> {
    if c.dwDrawStage != CDDS_PREPAINT {
        return None;
    }
    let h = c.hdr.hwndFrom;
    let state = State {
        kind: unsafe { GetPropW(h, w("wr-kind").as_ptr()) } as usize,
        pressed: c.uItemState & CDIS_SELECTED != 0,
        off: c.uItemState & CDIS_DISABLED != 0,
        focus: c.uItemState & CDIS_FOCUS != 0,
        level: crate::anim::hover(h, c.uItemState & CDIS_HOT != 0),
        active: !unsafe { GetPropW(h, w("wr-active").as_ptr()) }.is_null(),
    };
    let caption = face(h).unwrap_or_else(|| text(h));
    draw::buffered(c.hdc, c.rc, |dc, r| {
        let old = unsafe { SelectObject(dc, send(h, WM_GETFONT, 0, 0) as HGDIOBJ) };
        button(dc, r, &caption, &state);
        unsafe { SelectObject(dc, old) };
    });
    Some(CDRF_SKIPDEFAULT as LRESULT)
}

struct State {
    kind: usize,
    pressed: bool,
    off: bool,
    focus: bool,
    level: f32, // 0..1 under the pointer
    active: bool,
}

/// The fill of a key of the calculator: digits stand out from operators and functions, and both from the window.
fn key_back(kind: usize, bg: u32, text: u32, light: bool) -> u32 {
    match (kind == KIND_DIGIT, light) {
        (true, true) => 0xFF_FFFF,
        (false, true) => crate::anim::mix(bg, text, 0.05),
        (digit, false) => crate::anim::mix(bg, text, if digit { 0.16 } else { 0.07 }),
    }
}

fn button(dc: HDC, rc: RECT, caption: &str, s: &State) {
    let p = pal();
    let radius = super::corner(12);
    let mix = crate::anim::mix;
    let ring = if s.focus { Some(p.accent) } else { None };
    // Windows 98 has one kind of key
    let kind = if super::classic() && matches!(s.kind, KIND_DIGIT | KIND_KEY) { 0 } else { s.kind };
    match kind {
        KIND_TAB => {
            let back = strip();
            fill(dc, &rc, back);
            // the active tab runs on into the window below it
            if s.active {
                draw::round(dc, &RECT { bottom: rc.bottom + radius, ..rc }, radius, p.bg, None);
            } else if s.level > 0.0 {
                draw::round(dc, &RECT { bottom: rc.bottom - px(4), ..rc }, radius, mix(back, p.bg, s.level * 0.8), None);
            }
            let ink = if s.active { p.text } else { mix(p.dim, p.text, s.level) };
            let cross = tab_cross(rc.right - rc.left, s.active);
            label(dc, caption, RECT { left: rc.left + px(12), right: rc.right - px(if cross { 30 } else { 4 }), ..rc }, ink, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
            if cross && (s.active || s.level > 0.0) {
                draw::glyph(dc, "\u{E8BB}", RECT { left: rc.right - px(30), right: rc.right - px(8), ..rc }, p.dim, 7);
            }
        }
        KIND_FLAT | KIND_FLAT_STRIP => {
            let base = if kind == KIND_FLAT_STRIP { strip() } else { p.bg };
            fill(dc, &rc, base);
            let t = if s.pressed { 1.0 } else { s.level };
            if t > 0.0 || s.focus {
                draw::round(dc, &rc, radius, mix(base, p.hover, t), ring);
            }
            let ink = if s.off { mix(p.bg, p.text, 0.35) } else { p.text };
            label(dc, caption, rc, ink, DT_CENTER | DT_NOPREFIX);
        }
        KIND_ACCENT => {
            fill(dc, &rc, p.bg);
            let ink = draw::on(p.accent);
            draw::round(dc, &rc, radius, mix(p.accent, ink, if s.pressed { 0.25 } else { s.level * 0.14 }), s.focus.then_some(p.text));
            label(dc, caption, rc, ink, DT_CENTER | DT_NOPREFIX);
        }
        KIND_DIGIT | KIND_KEY => {
            let light = winrust_common::style::style().light();
            let back = key_back(kind, p.bg, p.text, light);
            fill(dc, &rc, p.bg);
            let back = mix(back, p.text, if s.pressed { 0.16 } else { s.level * 0.08 });
            draw::round(dc, &rc, radius, back, ring.or(light.then_some(p.line)));
            label(dc, caption, rc, p.text, DT_CENTER | DT_NOPREFIX);
        }
        _ => {
            let border = if s.focus { p.accent } else { p.line };
            let back = if s.pressed { p.active } else { mix(p.bg, p.active, s.level) };
            let border = if s.level > 0.0 { mix(border, p.accent, s.level * 0.6) } else { border };
            fill(dc, &rc, p.bg);
            draw::round(dc, &rc, radius, back, Some(border));
            label(dc, caption, rc, p.text, DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            if s.active {
                fill(dc, &RECT { left: rc.left + px(8), right: rc.right - px(8), top: rc.bottom - px(3), bottom: rc.bottom - px(1) }, p.accent);
            }
        }
    }
}

/// Windows draws a white line under a menu bar, whatever the colours are.
pub(super) fn cover_menu_line(h: HWND) {
    unsafe {
        if GetMenu(h).is_null() || super::classic() {
            return;
        }
        let (mut r, mut at): (RECT, RECT) = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        GetClientRect(h, &mut at);
        MapWindowPoints(h, std::ptr::null_mut(), (&mut at as *mut RECT).cast(), 2);
        let dc = GetWindowDC(h);
        fill(dc, &RECT { left: at.left - r.left, right: at.right - r.left, top: at.top - r.top - 1, bottom: at.top - r.top }, pal().bg);
        ReleaseDC(h, dc);
    }
}

/// On the list view: its header reports custom draw to the list, not to the main window.
pub(super) unsafe extern "system" fn header_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_SIZE {
        super::rows::stretch(h);
    }
    if msg == WM_NOTIFY && unsafe { (*(lp as *const NMHDR)).code } == NM_CUSTOMDRAW {
        let c = unsafe { &*(lp as *const NMCUSTOMDRAW) };
        match c.dwDrawStage {
            CDDS_PREPAINT => {
                return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as LRESULT;
            }
            // the header paints its own background right of the last column: cover it afterwards
            CDDS_POSTPAINT => {
                let mut r = c.rc;
                unsafe { GetClientRect(c.hdr.hwndFrom, &mut r) };
                for i in 0..send(c.hdr.hwndFrom, HDM_GETITEMCOUNT, 0, 0) {
                    let mut item: RECT = unsafe { std::mem::zeroed() };
                    send(c.hdr.hwndFrom, HDM_GETITEMRECT, i as usize, &mut item as *mut _ as isize);
                    r.left = r.left.max(item.right);
                }
                if r.left < r.right {
                    fill(c.hdc, &r, super::surface(h));
                }
            }
            CDDS_ITEMPREPAINT => {
                let p = pal();
                let mut b = [0u16; 128];
                let mut it: HDITEMW = unsafe { std::mem::zeroed() };
                it.mask = HDI_TEXT | HDI_FORMAT;
                it.pszText = b.as_mut_ptr();
                it.cchTextMax = 128;
                send(c.hdr.hwndFrom, HDM_GETITEMW, c.dwItemSpec, &mut it as *mut _ as isize);
                fill(c.hdc, &c.rc, super::surface(h));
                // the short line the mouse takes a column's width by
                let inset = if super::classic() { 0 } else { px(7) };
                fill(c.hdc, &RECT { left: c.rc.right - 1, top: c.rc.top + inset, right: c.rc.right, bottom: c.rc.bottom - inset }, p.line);
                fill(c.hdc, &RECT { top: c.rc.bottom - 1, ..c.rc }, p.line);
                let arrow = if it.fmt & HDF_SORTUP != 0 { "  ↑" } else if it.fmt & HDF_SORTDOWN != 0 { "  ↓" } else { "" };
                label(c.hdc, &(from_w(&b) + arrow), RECT { left: c.rc.left + px(8), ..c.rc }, p.dim, DT_LEFT | DT_END_ELLIPSIS);
                return CDRF_SKIPDEFAULT as LRESULT;
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

#[test]
fn the_keys_of_the_calculator_have_three_tones() {
    for (bg, text, light) in [(0x20_2020, 0xFF_FFFF, false), (0xF3_F3F3, 0x1A_1A1A, true)] {
        let (digit, key) = (key_back(KIND_DIGIT, bg, text, light), key_back(KIND_KEY, bg, text, light));
        assert!(digit != key && key != bg && digit != bg, "{digit:x} {key:x}");
    }
}
