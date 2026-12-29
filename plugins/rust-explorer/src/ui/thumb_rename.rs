#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::cell::{Cell};

pub const ROW_H: i32 = 36;
pub const DETAILS_ROW_H: i32 = 36; // details row pitch: the row card plus its top and bottom margins
pub(crate) const CARD_X: i32 = 6; // inset of a details row card from the left edge and from the last column
pub(crate) const CARD_TOP: i32 = 4; // margin above each details row card, also under the header
pub(crate) const CARD_BOTTOM: i32 = 2; // margin below each details row card (6 px between two cards)
pub(crate) const GRID_GAP_X: i32 = 12; // extra margin between thumbnail grid cells
pub(crate) const GRID_GAP_Y: i32 = 6; // extra margin between thumbnail grid rows
pub(crate) const GRID_CARD_X: i32 = 3; // margin between a grid item card and its cell side
pub(crate) const GRID_CARD_TOP: i32 = 2; // margin above a grid item card
pub(crate) const GRID_CARD_BOTTOM: i32 = 2; // margin below a grid item card

/// Details rows get the current details row pitch (`compact::cur().details_row_h`) tall through an empty 1 px wide state
/// image list (a row is as tall as its tallest image).
/// The thumbnail view instead gets icon cells sized by `thumb_spacing`, which always leaves room for two lines.
pub fn row_height(list: HWND, on: bool) {
    unsafe {
        let il = if on { ImageList_Create(1, sc(compact::cur().details_row_h), ILC_COLOR32, 1, 1) as isize } else { 0 };
        let old = SendMessageW(list, LVM_SETIMAGELIST, LVSIL_STATE as usize, il);
        if old != 0 { ImageList_Destroy(old as _); }
        if !on && !desk() && !viewmode::list() { thumb_spacing(list); }
    }
}

/// Room per thumbnail across: the picture plus a bounded margin so high-DPI icon cells stay proportionate.
pub(crate) fn thumb_cell_w() -> i32 { (thumb() + sc(18).min(48)).max(sc(72).min(152)) }

/// Thumbnail cells of the grouped icon view: thumb() px for the picture plus `GROUP_HEAD_PAD` blank pixels above it
/// for the date heading, and room for two lines of the list's current font, at any DPI.
/// Only mutates `LVM_SETICONSPACING` when the list's native view is `LV_VIEW_ICON` (Small icons and List use column
/// width instead) and preserves cached labels while wrap width and font metrics are unchanged.
pub(crate) unsafe fn thumb_spacing(list: HWND) {
    if SendMessageW(list, LVM_GETVIEW, 0, 0) as u32 != LV_VIEW_ICON { return; }
    let _g = overlays::layout_guard(list);
    // the thumbnail grid gets a gap between its cells, down only where no group heading makes one
    let grid = ST.with(|c| c.try_borrow().is_ok_and(|st| st.thumbs && st.main_list == list && st.glist != list));
    let spacing = compact::cur();
    let cx = thumb_cell_w() + sc(spacing.grid_gap_x);
    let dc = GetDC(list);
    let old = SelectObject(dc, SendMessageW(list, WM_GETFONT, 0, 0) as HGDIOBJ);
    let mut tm: TEXTMETRICW = std::mem::zeroed();
    GetTextMetricsW(dc, &mut tm);
    SelectObject(dc, old);
    ReleaseDC(list, dc);
    let line_h = (tm.tmHeight + tm.tmExternalLeading).max(1);
    if drive_tiles::on(list) { return drive_tiles::lay_out(list, line_h); }
    let label_key = (label_room(), line_h);
    if LABEL_KEY.replace(label_key) != label_key {
        ST.with(|c| if let Ok(mut st) = c.try_borrow_mut() { st.labels.clear(); });
    }
    // the grouped icon view's pictures carry extra top padding for its date heading rows
    let pad = if ST.with(|c| c.try_borrow().is_ok_and(|st| st.glist == list)) { sc(GROUP_HEAD_PAD) } else { 0 };
    let cy = thumb() + pad + line_h * 2 + sc(spacing.label_gap) + if grid { sc(spacing.grid_gap_y) } else { 0 };
    let want = ((cy as isize) << 16) | cx as isize;
    if put(list, LVM_GETITEMSPACING, 0, 0) != want {
        put(list, LVM_SETICONSPACING, 0, want);
        invalidate_heading_cache();
    }
}

/// Runs `f` with a measure of texts in the font of `list`.
unsafe fn with_list_font<R>(list: HWND, f: impl FnOnce(&dyn Fn(&str) -> i32) -> R) -> R {
    let dc = GetDC(list);
    let old = SelectObject(dc, SendMessageW(list, WM_GETFONT, 0, 0) as HGDIOBJ);
    let out = f(&|s| label_width(dc, s));
    SelectObject(dc, old);
    ReleaseDC(list, dc);
    out
}

/// How wide a line under a picture may be: nearly all of its card.
fn label_room() -> i32 { thumb_cell_w() + sc(compact::cur().grid_gap_x - 2 * GRID_CARD_X - 4) }

/// Label under a thumbnail: `name` in at most `most` lines of the list font, cut in the middle when it does not fit.
/// Called for visible items only.
pub(crate) unsafe fn thumb_label(list: HWND, name: &str, most: usize) -> String {
    with_list_font(list, |wide| label_fit::fit(name, label_room(), most, &wide))
}

/// `name` with a line break wherever the tile has one. The grouped list keeps whole names: it shows two lines of them, all
/// lines of the item chosen last, and knows no break inside a word by itself.
pub(crate) unsafe fn broken_label(list: HWND, name: &str) -> String {
    with_list_font(list, |wide| label_fit::lines(name, label_room(), usize::MAX, &wide)).map_or_else(|| name.into(), |l| l.join("\n"))
}

/// Width `s` takes on a single line.
pub(crate) unsafe fn label_width(dc: HDC, s: &str) -> i32 {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    DrawTextW(dc, w(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
    r.right - r.left
}

thread_local! {
    pub(crate) static ROWHOT: Cell<isize> = const { Cell::new(-1) }; // list row under the pointer
    pub(crate) static HDRHOT: Cell<isize> = const { Cell::new(-1) }; // date heading under the pointer in the grouped icon view
    pub(crate) static HDR_H: Cell<i32> = const { Cell::new(0) }; // height of a system group heading band, learned from the layout
    pub(crate) static LABEL_KEY: Cell<(i32, i32)> = const { Cell::new((0, 0)) }; // (label_room, line_h) of cached labels
    pub(crate) static FONTS: Cell<(isize, isize)> = const { Cell::new((0, 0)) }; // (name, details) fonts of the list rows
    pub(crate) static EDIT_ROW: Cell<isize> = const { Cell::new(-1) }; // row currently being renamed inline
    pub(crate) static EDIT_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) }; // clamped rect for the rename EDIT control
}

/// Clears shared row and group-heading hover state when rows or views change.
pub(crate) fn reset_hover() {
    ROWHOT.set(-1);
    HDRHOT.set(-1);
}

/// UTF-16 code-unit length of the stem to pre-select on rename (keeps file extensions unselected).
pub(crate) fn stem_utf16_len(name: &str, is_dir: bool) -> usize {
    let name = name.rsplit('\\').next().unwrap_or(name); // a search hit's row holds the whole path, the box only the name
    if is_dir { return name.encode_utf16().count(); }
    match name.rfind('.') {
        Some(dot) if dot > 0 => name[..dot].encode_utf16().count(),
        _ => name.encode_utf16().count(),
    }
}

/// The name to rename `from` to: a shortcut's `.lnk` / `.url` / `.pif` is never shown by Windows, so a typed name
/// without it keeps it; the Shell's rename drops it otherwise and the shortcut no longer opens (#986).
pub(crate) fn keep_link_ext(from: &std::path::Path, new: String) -> String {
    let Some(ext) = from.extension().and_then(|e| e.to_str()).filter(|e| ["lnk", "url", "pif"].iter().any(|x| e.eq_ignore_ascii_case(x))) else { return new };
    if std::path::Path::new(&new).extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) { new } else { format!("{new}.{ext}") }
}

/// True when `name` cannot be a file name: \ / : * ? " < > | or a control character (a rename to it is refused with an explanation, #683).
pub(crate) fn has_invalid_name_chars(name: &str) -> bool {
    name.chars().any(|c| c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
}

/// Preselect only the name stem of the label being renamed; the list view sets its own selection after
/// LVN_BEGINLABELEDIT returns, so post EM_SETSEL instead of sending it now (#682).
pub(crate) unsafe fn select_rename_stem(edit: HWND, is_dir: bool, name: &str) {
    PostMessageW(edit, EM_SETSEL, 0, stem_utf16_len(name, is_dir) as isize);
}

/// Aligns and styles the native SysListView32 rename EDIT control to match list_draw's custom row layout.
pub unsafe fn begin_rename(list: HWND, edit: HWND, item: usize, is_dir: bool, name: &str) {
    let (drives, thumbs) = ST.with(|c| c.try_borrow().map_or((false, true), |s| (this_pc(&s.dir) && !searching(), s.thumbs)));
    // the thumbnail view hands the list a shortened label, and Home the translated name of a known folder: once the list has
    // filled the box, put the file's own whole name in it
    let file = crate::file_label(name);
    if !drives && (thumbs || file != crate::shown_name(name, false)) {
        let _ = crate::wm::LABEL_FULL.post(edit as isize, (w(&file), stem_utf16_len(name, is_dir)));
    }
    if thumbs && !drives { return; }
    PostMessageW(edit, EM_SETSEL, 0, stem_utf16_len(name, is_dir) as isize);
    let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
    if SendMessageW(list, LVM_GETITEMRECT, item, &mut r as *mut _ as isize) == 0 { return; }
    let cw0 = SendMessageW(list, LVM_GETCOLUMNWIDTH, 0, 0) as i32;
    let himl = SendMessageW(list, LVM_GETIMAGELIST, LVSIL_SMALL as usize, 0);
    let (mut iw, mut ih) = (0, 0);
    ImageList_GetIconSize(himl as _, &mut iw, &mut ih);
    let left = r.left + icon_x() + iw + sc(12);
    let right = (r.left + cw0 - sc(12)).max(left + sc(48));
    let eh = sc(20).min((r.bottom - r.top - sc(8)).max(sc(16)));
    let top = (r.top + r.bottom - eh) / 2;
    let er = rc(left, top, right, top + eh);
    EDIT_ROW.set(item as isize);
    EDIT_RECT.set(er);
    SendMessageW(edit, WM_SETFONT, list_fonts().0 as usize, 1);
    let style = GetWindowLongPtrW(edit, GWL_STYLE);
    SetWindowLongPtrW(edit, GWL_STYLE, style & !(WS_BORDER as isize));
    SetWindowPos(edit, ptr::null_mut(), er.left, er.top, er.right - er.left, er.bottom - er.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    redraw_row(list, item as isize);
}

/// Prevents SysListView32 from shrinking or shifting the rename EDIT control while typing.
pub unsafe fn clamp_rename_pos(lp: LPARAM) {
    if EDIT_ROW.get() < 0 { return; }
    let wp = &mut *(lp as *mut WINDOWPOS);
    if (wp.flags & SWP_HIDEWINDOW) != 0 { return; }
    let r = EDIT_RECT.get();
    wp.x = r.left;
    wp.y = r.top;
    wp.cx = r.right - r.left;
    wp.cy = r.bottom - r.top;
}

/// Clears inline rename state and repaints the row when editing ends or cancels.
pub unsafe fn end_rename(list: HWND) {
    let prev = EDIT_ROW.replace(-1);
    if prev >= 0 { redraw_row(list, prev); }
}

pub(crate) fn list_fonts() -> (isize, isize) {
    if FONTS.get().0 == 0 { FONTS.set((font(14, 400, ui_face()), font(13, 400, ui_face()))); }
    FONTS.get()
}
