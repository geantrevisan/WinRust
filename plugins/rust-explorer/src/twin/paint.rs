//! How the second pane is painted: its header and its rows, in the look of the first list.
use super::{*, window::{HEAD, parts}};
use crate::ui::{card_bg, fill, friendly_date, glow, kept_font, list_fonts, listbg, mix, pal, rc, sc, skin, spot, text, ui_face};
use windows_sys::Win32::Graphics::Gdi::*;

const KEYS: i32 = 7500; // hover easing keys of the buttons

pub(super) fn title(r: &Row, drives: bool) -> String { if drives { ui::drive_text(&r.name, 0) } else { shown_name(&r.name, false) } }

pub(super) unsafe fn head(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(h, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    cr.bottom = cr.bottom.min(sc(HEAD));
    thread_local!(static PICTURE: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });
    let dc = PICTURE.with(|p| p.get(wdc, cr.right, cr.bottom));
    if let (false, Some((dir, hot, way))) = (dc.is_null(), with(|t| (t.dir.clone(), t.hot, !t.trail.is_empty()))) {
        ui::frame_begin();
        let (pal, ground) = (pal(), skin::ground());
        fill(dc, cr, ground, 0);
        fill(dc, rc(0, sc(6), 1, cr.bottom), pal.line, 0);
        SetBkMode(dc, TRANSPARENT as _);
        let old = SelectObject(dc, kept_font(12, 400, winrust_common::style::icon_face()) as HFONT);
        for (p, r) in parts(cr.right) {
            let (glyph, live) = match p {
                Part::Back => ("\u{E72B}", way),
                Part::Up => ("\u{E74A}", up_target(&dir).is_some()),
                Part::Swap => ("\u{E8AB}", true),
                _ => ("\u{E711}", true),
            };
            if live { glow(dc, KEYS + p as i32, r, ground, pal.hover, sc(8), hot == p); }
            text(dc, glyph, r, if live { pal.text } else { ui::off() }, DT_CENTER);
        }
        SelectObject(dc, kept_font(13, if active() { 600 } else { 400 }, ui_face()) as HFONT);
        let name = if this_pc(&dir) { pc_label().to_string() } else { dir.to_string_lossy().into_owned() };
        text(dc, &name, rc(sc(74), 0, cr.right - sc(74), cr.bottom), if active() { pal.text } else { pal.dim }, DT_LEFT | DT_PATH_ELLIPSIS);
        if active() { fill(dc, rc(sc(8), cr.bottom - sc(2), cr.right - sc(8), cr.bottom), mix(ground, pal.accent, 0.8), sc(2)); }
        SelectObject(dc, old);
        PICTURE.with(|p| p.show(wdc, &cr));
        ui::frame_end(h);
    }
    EndPaint(h, &ps);
}

/// NM_CUSTOMDRAW of the list.
pub(super) unsafe fn row(lp: LPARAM) -> LRESULT {
    let cd = &*(lp as *const NMLVCUSTOMDRAW);
    let (dc, list, i) = (cd.nmcd.hdc, cd.nmcd.hdr.hwndFrom, cd.nmcd.dwItemSpec);
    match cd.nmcd.dwDrawStage {
        CDDS_PREPAINT => return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize,
        CDDS_POSTPAINT => {
            // the theme draws lines between the columns below the last row
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(list, &mut cr);
            let mut b = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            let n = with(|t| t.rows.len()).unwrap_or(0);
            if n > 0 { put(list, LVM_GETITEMRECT, n - 1, &mut b as *mut _ as isize); } else { GetWindowRect(put(list, LVM_GETHEADER, 0, 0) as HWND, &mut b); b.bottom -= b.top; }
            if b.bottom < cr.bottom { fill(dc, rc(0, b.bottom, cr.right, cr.bottom), listbg(), 0); }
            return CDRF_DODEFAULT as isize;
        }
        CDDS_ITEMPREPAINT => {}
        _ => return CDRF_DODEFAULT as isize,
    }
    let Some((r, drives, dot, lit)) = with(|t| t.rows.get(i).map(|r| {
        let drives = this_pc(&t.dir);
        (r.clone(), drives, if drives { None } else { tags::dot(&t.dir, &r.name, r.dir) }, t.lit == i as isize)
    })).flatten() else { return CDRF_DODEFAULT as isize };
    let mut b = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
    put(list, LVM_GETITEMRECT, i, &mut b as *mut _ as isize);
    let wide = |c: usize| put(list, LVM_GETCOLUMNWIDTH, c, 0) as i32;
    let (x1, x2) = (b.left + wide(0), b.left + wide(0) + wide(1));
    let end = x2 + wide(2);
    let sel = lit || put(list, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) & LVIS_SELECTED as isize != 0;
    let focus = GetFocus() == list;
    fill(dc, rc(b.left, b.top, b.right.max(end), b.bottom), listbg(), 0);
    let (bg, ink) = if sel && skin::tall() { skin::picked(focus) } else { (card_bg(sel, cd.nmcd.uItemState & CDIS_HOT != 0, focus), None) };
    if bg != listbg() { fill(dc, rc(b.left + sc(4), b.top + 1, end - sc(4), b.bottom - 1), bg, skin::row_corner()); }
    let (himl, mut iw, mut ih) = (ui::small_icons(), 0, 0);
    ImageList_GetIconSize(himl as _, &mut iw, &mut ih);
    ImageList_Draw(himl as _, r.icon, dc, b.left + sc(14), (b.top + b.bottom - ih) / 2, ILD_TRANSPARENT);
    SetBkMode(dc, TRANSPARENT as _);
    let (big, small) = list_fonts();
    let old = SelectObject(dc, big as HFONT);
    if let Some(c) = dot { spot(dc, x1 - sc(14), (b.top + b.bottom) / 2, c); }
    text(dc, &title(&r, drives), rc(b.left + sc(26) + iw, b.top, x1 - sc(if dot.is_some() { 24 } else { 8 }), b.bottom), ink.unwrap_or(pal().text), DT_LEFT);
    SelectObject(dc, small as HFONT);
    let dim = ink.unwrap_or_else(|| if sel { mix(pal().dim, pal().text, 0.45) } else { pal().dim });
    if x2 > x1 { text(dc, &if drives { ui::drive_text(&r.name, 1) } else { friendly_date(r.shown_time()) }, rc(x1 + sc(10), b.top, x2 - sc(4), b.bottom), dim, DT_LEFT); }
    if !drives && r.size != SIZE_UNKNOWN && !r.dir { text(dc, &size_text(r.size), rc(x2 + sc(4), b.top, end - sc(14), b.bottom), dim, DT_RIGHT); }
    SelectObject(dc, old);
    CDRF_SKIPDEFAULT as isize
}
