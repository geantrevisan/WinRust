//! The rows of every list and tree: taller, with a rounded selection, a chevron and an icon, and no lines between the cells.
//! The controls stay Windows' own (keys, screen readers); only their painting is ours. Windows 98 keeps theirs.
use super::{classic, corner, label, surface, ui_font};
use crate::{anim::mix, draw, gui::*};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::{self, pal};

/// The coloured sign in front of a row; its number is the row's image.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sign {
    None,
    Critical,
    Error,
    Warning,
    Info,
    Quiet,
}

const SIGNS: [Sign; 6] = [Sign::None, Sign::Critical, Sign::Error, Sign::Warning, Sign::Info, Sign::Quiet];

impl Sign {
    /// The glyph and its colour, which reads on a light or a dark row.
    pub fn look(self, light: bool, accent: u32, dim: u32) -> Option<(&'static str, u32)> {
        let red = if light { style::rgb(196, 43, 28) } else { style::rgb(255, 99, 97) };
        Some(match self {
            Sign::None => return None,
            Sign::Critical => ("\u{EB90}", red), // a full disc with a cross
            Sign::Error => ("\u{EA39}", red), // the same as an outline
            Sign::Warning => ("\u{E814}", if light { style::rgb(178, 106, 0) } else { style::rgb(252, 196, 60) }),
            Sign::Info => ("\u{E946}", accent),
            Sign::Quiet => ("\u{E946}", dim),
        })
    }
}

const TALL: i32 = 26; // a row, 96 dpi

/// The colour of a selected row: of the accent while the keyboard is there.
fn chosen(back: u32, focus: bool) -> u32 {
    let p = pal();
    if focus { mix(back, p.accent, 0.28) } else { mix(back, p.text, 0.12) }
}

fn pill(dc: HDC, r: &RECT, back: u32, selected: bool, hot: bool, focus: bool) {
    let r = RECT { left: r.left + px(1), top: r.top + px(1), right: r.right - px(1), bottom: r.bottom - px(1) };
    if selected {
        draw::round(dc, &r, corner(10), chosen(back, focus), None);
    } else if hot {
        draw::round(dc, &r, corner(10), mix(back, pal().text, 0.06), None);
    }
}

// ---- tree ----
pub(super) fn dress_tree(h: HWND) {
    let back = surface(h);
    send(h, TVM_SETBKCOLOR, 0, back as isize);
    send(h, TVM_SETTEXTCOLOR, 0, pal().text as isize);
    let whole = TVS_FULLROWSELECT;
    unsafe {
        let now = GetWindowLongW(h, GWL_STYLE) as u32 & !(TVS_HASLINES | whole);
        SetWindowLongW(h, GWL_STYLE, (now | if classic() { TVS_HASLINES } else { whole }) as i32);
    }
    send(h, TVM_SETEXTENDEDSTYLE, TVS_EX_DOUBLEBUFFER as usize, TVS_EX_DOUBLEBUFFER as isize);
    send(h, TVM_SETITEMHEIGHT, if classic() { usize::MAX } else { px(TALL) as usize }, 0);
}

pub(super) fn draw_tree(c: &NMCUSTOMDRAW) -> LRESULT {
    match c.dwDrawStage {
        _ if classic() => CDRF_DODEFAULT as LRESULT,
        CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as LRESULT,
        CDDS_ITEMPREPAINT => {
            tree_row(c);
            CDRF_SKIPDEFAULT as LRESULT
        }
        _ => CDRF_DODEFAULT as LRESULT,
    }
}

fn tree_row(c: &NMCUSTOMDRAW) {
    let (h, item, p) = (c.hdr.hwndFrom, c.dwItemSpec as HTREEITEM, pal());
    let mut name = [0u16; 300];
    let mut it: TVITEMW = unsafe { std::mem::zeroed() };
    it.mask = TVIF_TEXT | TVIF_CHILDREN | TVIF_STATE | TVIF_IMAGE | TVIF_SELECTEDIMAGE;
    (it.hItem, it.stateMask, it.pszText, it.cchTextMax) = (item, TVIS_EXPANDED | TVIS_CUT, name.as_mut_ptr(), name.len() as i32);
    send(h, TVM_GETITEMW, 0, &mut it as *mut _ as isize);
    // in: the item in the first bytes; out: where its text is
    let mut at: RECT = unsafe { std::mem::zeroed() };
    unsafe { (&mut at as *mut RECT).cast::<HTREEITEM>().write_unaligned(item) };
    if send(h, TVM_GETITEMRECT, 1, &mut at as *mut _ as isize) == 0 {
        return;
    }
    let row = RECT { left: 0, right: client(h).0, ..c.rc };
    let back = surface(h);
    draw::fill(c.hdc, &row, back);
    pill(c.hdc, &row, back, c.uItemState & CDIS_SELECTED != 0, c.uItemState & CDIS_HOT != 0, c.uItemState & CDIS_FOCUS != 0);
    let open = it.state & TVIS_EXPANDED != 0;
    let images = send(h, TVM_GETIMAGELIST, TVSIL_NORMAL as usize, 0) as HIMAGELIST;
    let mut left = at.left - px(3);
    if images != 0 {
        let (mut cx, mut cy) = (0, 0);
        unsafe { ImageList_GetIconSize(images, &mut cx, &mut cy) };
        left -= cx;
        let image = if open { it.iSelectedImage } else { it.iImage };
        let faint = if it.state & TVIS_CUT != 0 { ILD_BLEND50 } else { ILD_NORMAL };
        unsafe { ImageList_DrawEx(images, image, c.hdc, left, (row.top + row.bottom - cy) / 2, 0, 0, CLR_NONE as u32, back, faint) };
    }
    if it.cChildren != 0 {
        let cell = RECT { left: left - send(h, TVM_GETINDENT, 0, 0) as i32, right: left, ..row };
        draw::glyph(c.hdc, if open { "\u{E70D}" } else { "\u{E76C}" }, cell, p.dim, 7);
    }
    let old = unsafe { SelectObject(c.hdc, send(h, WM_GETFONT, 0, 0) as HGDIOBJ) };
    let ink = if it.state & TVIS_CUT != 0 { p.dim } else { p.text };
    label(c.hdc, &from_w(&name), RECT { left: at.left + px(4), right: row.right.max(at.right), ..row }, ink, DT_LEFT | DT_NOPREFIX);
    unsafe { SelectObject(c.hdc, old) };
}

// ---- list ----
thread_local!(static SPACERS: Cell<[HIMAGELIST; 2]> = const { Cell::new([0; 2]) }); // empty pictures one pixel and one row high, shared by the lists

/// A row is as high as its image: an empty one makes it tall and leaves the sign its place, or as low as the text again.
fn spacer(tall: bool) -> HIMAGELIST {
    let mut all = SPACERS.get();
    let one = &mut all[tall as usize];
    if *one == 0 {
        *one = unsafe { ImageList_Create(1, if tall { px(TALL) - 1 } else { 1 }, ILC_COLOR32, 0, 1) };
    }
    let one = *one;
    SPACERS.set(all);
    one
}

pub(super) fn dress_list(h: HWND) {
    let back = surface(h) as isize;
    for (msg, colour) in [(LVM_SETBKCOLOR, back), (LVM_SETTEXTBKCOLOR, back), (LVM_SETTEXTCOLOR, pal().text as isize)] {
        send(h, msg, 0, colour);
    }
    let images = spacer(!classic());
    if send(h, LVM_GETIMAGELIST, LVSIL_SMALL as usize, 0) != images {
        send(h, LVM_SETIMAGELIST, LVSIL_SMALL as usize, images);
        send(h, WM_SETFONT, ui_font() as usize, 1); // measures the rows again
        let (cx, cy) = client(h);
        send(h, WM_SIZE, SIZE_RESTORED as usize, (cy << 16 | cx & 0xffff) as isize); // and puts them below the title of the columns
    }
    stretch(h);
}

pub(super) fn draw_list(c: &NMCUSTOMDRAW) -> LRESULT {
    match c.dwDrawStage {
        _ if classic() => CDRF_DODEFAULT as LRESULT,
        CDDS_PREPAINT => (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as LRESULT,
        CDDS_ITEMPREPAINT => {
            list_row(c);
            CDRF_SKIPDEFAULT as LRESULT
        }
        // Windows draws the columns' lines on to the bottom: cover them below the last row
        CDDS_POSTPAINT => {
            let h = c.hdr.hwndFrom;
            let (cx, cy) = client(h);
            let (mut r, mut head): (RECT, RECT) = unsafe { std::mem::zeroed() };
            unsafe { GetClientRect(send(h, LVM_GETHEADER, 0, 0) as HWND, &mut head) };
            let last = send(h, LVM_GETITEMCOUNT, 0, 0) - 1;
            r.left = LVIR_BOUNDS as i32;
            let top = if last >= 0 && send(h, LVM_GETITEMRECT, last as usize, &mut r as *mut _ as isize) != 0 { r.bottom } else { head.bottom };
            if top < cy {
                draw::fill(c.hdc, &RECT { left: 0, top: top.max(head.bottom), right: cx, bottom: cy }, surface(h));
            }
            CDRF_DODEFAULT as LRESULT
        }
        _ => CDRF_DODEFAULT as LRESULT,
    }
}

fn list_row(c: &NMCUSTOMDRAW) {
    let (h, row, p) = (c.hdr.hwndFrom, c.dwItemSpec, pal());
    let mut whole: RECT = unsafe { std::mem::zeroed() };
    whole.left = LVIR_BOUNDS as i32;
    if send(h, LVM_GETITEMRECT, row, &mut whole as *mut _ as isize) == 0 {
        return;
    }
    let back = surface(h);
    let line = RECT { left: 0, right: client(h).0, ..whole };
    draw::fill(c.hdc, &line, back);
    let selected = send(h, LVM_GETITEMSTATE, row, LVIS_SELECTED as isize) as u32 & LVIS_SELECTED != 0;
    pill(c.hdc, &line, back, selected, c.uItemState & CDIS_HOT != 0, unsafe { GetFocus() } == h);
    let old = unsafe { SelectObject(c.hdc, send(h, WM_GETFONT, 0, 0) as HGDIOBJ) };
    let mut x = whole.left;
    for col in 0..send(send(h, LVM_GETHEADER, 0, 0) as HWND, HDM_GETITEMCOUNT, 0, 0).max(1) as usize {
        let mut b = [0u16; 400];
        let mut it: LVITEMW = unsafe { std::mem::zeroed() };
        it.mask = LVIF_TEXT | if col == 0 { LVIF_IMAGE } else { 0 };
        (it.iItem, it.iSubItem, it.pszText, it.cchTextMax) = (row as i32, col as i32, b.as_mut_ptr(), b.len() as i32);
        send(h, LVM_GETITEMW, 0, &mut it as *mut _ as isize);
        let mut cell = RECT { left: x + px(8), right: x + send(h, LVM_GETCOLUMNWIDTH, col, 0) as i32, ..whole };
        x = cell.right;
        let sign = if col == 0 { SIGNS.get(it.iImage as usize).copied().unwrap_or(Sign::None) } else { Sign::None };
        if let Some((glyph, colour)) = sign.look(style::style().light(), p.accent, p.dim) {
            draw::glyph(c.hdc, glyph, RECT { right: cell.left + px(16), ..cell }, colour, 11);
            cell.left += px(24);
        }
        cell.right -= px(4);
        if cell.left < cell.right {
            label(c.hdc, &from_w(&b), cell, p.text, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
        }
    }
    unsafe { SelectObject(c.hdc, old) };
}

/// The width of the last column in a list `client` wide whose other columns take `others`: up to the edge, never too narrow to read.
fn last_width(client: i32, others: i32, least: i32) -> i32 {
    (client - others).max(least)
}

/// The last column goes on to the edge of the list.
pub(super) fn stretch(h: HWND) {
    let columns = send(send(h, LVM_GETHEADER, 0, 0) as HWND, HDM_GETITEMCOUNT, 0, 0).max(0) as usize;
    let Some(last) = columns.checked_sub(1).filter(|_| !classic()) else { return };
    let others: i32 = (0..last).map(|i| send(h, LVM_GETCOLUMNWIDTH, i, 0) as i32).sum();
    let width = last_width(client(h).0, others, px(110));
    if width != send(h, LVM_GETCOLUMNWIDTH, last, 0) as i32 {
        send(h, LVM_SETCOLUMNWIDTH, last, width as isize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sign_has_its_own_look_and_number() {
        assert!(SIGNS.iter().enumerate().all(|(i, &s)| s as usize == i));
        assert_eq!(Sign::None.look(true, 1, 2), None);
        for light in [true, false] {
            let looks: Vec<_> = SIGNS[1..].iter().map(|s| s.look(light, 0xFF_0000, 0x80_8080).unwrap()).collect();
            assert!((1..looks.len()).all(|i| !looks[..i].contains(&looks[i])), "{looks:?}");
        }
    }

    #[test]
    fn the_last_column_fills_the_list() {
        assert_eq!([last_width(900, 700, 110), last_width(700, 700, 110), last_width(0, 700, 110)], [200, 110, 110]);
    }
}
