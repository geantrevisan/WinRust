//! The items of the icon views, painted by hand: a rounded card behind the selection and under the pointer, the picture and
//! the name. The list view's own drawing knows only square cards and a dotted focus frame; Windows 98 keeps it.
//! Places and hit tests stay the list's: `place` only says where in an item's rectangles its card, picture and name go.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, VK_TAB};
use winrust_common::style::{Style, style};

/// The icon views of a folder window are painted here.
pub(crate) fn on() -> bool { !desk() && style() != Style::Win98 }

thread_local! { static KEYS: Cell<bool> = const { Cell::new(false) }; } // the list was last used with the keyboard

/// Whether a press of key `vk` goes through the items: Space, Page Up / Down, End, Home and the arrows.
fn walks(vk: u32) -> bool { (0x20..=0x28).contains(&vk) }

/// A message of the list on its way: the focused item has a frame only while the keyboard is used, as in Explorer.
pub(crate) unsafe fn watch_focus(list: HWND, m: u32, wp: WPARAM) {
    let keys = match m {
        WM_KEYDOWN if walks(wp as u32) => true,
        WM_SETFOCUS if GetKeyState(VK_TAB as i32) < 0 => true,
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => false,
        _ => return,
    };
    if KEYS.replace(keys) == keys { return; }
    let i = SendMessageW(list, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize);
    if !custom_rows(list) { redraw_row(list, i); }
}

/// Where the parts of an item go.
#[derive(Clone, Copy)]
pub(crate) struct Place { pub(crate) card: RECT, pub(crate) picture: RECT, pub(crate) name: RECT }

/// The parts of an item of which the list says that its picture has the cell `icon` and its name `label`. `size` is that of
/// the images, whose upper `head` pixels are empty (the group headings lie there); `small`: the name is beside the picture.
pub(crate) fn place(icon: RECT, label: RECT, (w, h): (i32, i32), head: i32, small: bool) -> Place {
    let (x, y) = ((icon.left + icon.right - w) / 2, (icon.top + icon.bottom - h) / 2);
    if small {
        return Place { card: rc(icon.left, icon.top, label.right, label.bottom), picture: rc(x, y, x + w, y + h), name: rc(label.left + sc(2), label.top, label.right, label.bottom) };
    }
    let down = if compact::on() { 0 } else { sc(2) }; // the card is a little higher than the parts in it, where rows have a gap
    let card = rc(icon.left + sc(GRID_CARD_X), if head > 0 { y + head - sc(6) } else { icon.top }, icon.right - sc(GRID_CARD_X), label.bottom + down);
    Place { card, picture: rc(x, y + head + down, x + w, y + h + down), name: rc(card.left, label.top + down, card.right, label.bottom + down) }
}

unsafe fn part(list: HWND, i: usize, part: u32) -> Option<RECT> {
    let mut r = RECT { left: part as i32, ..std::mem::zeroed() };
    (SendMessageW(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize) != 0).then_some(r)
}

/// `place` of item `i` of `list`, and its image list.
pub(crate) unsafe fn of(list: HWND, i: usize) -> Option<(Place, isize)> {
    let small = SendMessageW(list, LVM_GETVIEW, 0, 0) != LV_VIEW_ICON as isize;
    let himl = SendMessageW(list, LVM_GETIMAGELIST, if small { LVSIL_SMALL } else { LVSIL_NORMAL } as usize, 0);
    let (mut w, mut h) = (0, 0);
    if himl == 0 || ImageList_GetIconSize(himl as _, &mut w, &mut h) == 0 { return None; }
    let head = if small || ST.with(|c| c.try_borrow().is_ok_and(|st| st.glist != list)) { 0 } else { (h - w).max(0) };
    Some((place(part(list, i, LVIR_ICON)?, part(list, i, LVIR_LABEL)?, (w, h), head, small), himl))
}

/// `name`, that of row `i`, broken into `most` lines at the most. The one or two lines every item has are kept; the item
/// chosen last can have more.
unsafe fn label(list: HWND, i: usize, name: &str, most: usize) -> String {
    let kept = if most > 2 { None } else { ST.with(|c| c.try_borrow().ok().and_then(|st| st.labels.get(i).filter(|l| !l.is_empty()).cloned())) };
    if let Some(l) = kept { return l; }
    let made = thumb_label(list, name, most);
    if most <= 2 {
        ST.with(|c| if let Ok(mut st) = c.try_borrow_mut() {
            let n = st.rows.len();
            st.labels.resize(n, String::new());
            if let Some(l) = st.labels.get_mut(i) { l.clone_from(&made); }
        });
    }
    made
}

/// Paints item `dwItemSpec` of an icon view; false: the list has to do it.
pub(crate) unsafe fn draw(cd: &NMLVCUSTOMDRAW) -> bool {
    let (dc, list, i) = (cd.nmcd.hdc, cd.nmcd.hdr.hwndFrom, cd.nmcd.dwItemSpec);
    let row = ST.with(|c| c.try_borrow().ok().and_then(|st| {
        let r = st.rows.get(i).filter(|r| !r.hdr)?;
        let cut = clipcue::any() && clipcue::state(&crate::exact::row_path(&st.dir, &r.name)) == clipcue::CUT;
        Some((crate::display_label(&r.name, false, crate::page(&st.dir)), cut))
    }));
    let (Some((name, cut)), Some((p, himl))) = (row, of(list, i)) else { return false };
    let has = |state: u32| SendMessageW(list, LVM_GETITEMSTATE, i, state as isize) as u32 & state != 0;
    let (sel, focused, focus) = (has(LVIS_SELECTED | LVIS_DROPHILITED), has(LVIS_FOCUSED), GetFocus() == list); // or a drag is over it
    let small = SendMessageW(list, LVM_GETVIEW, 0, 0) != LV_VIEW_ICON as isize;
    let (mut card, bg, corner) = (p.card, card_bg(sel, ROWHOT.get() == i as isize, focus), skin::row_corner().max(sc(10)));
    if focused && focus && KEYS.get() {
        fill(dc, card, pal().accent, corner);
        let line = sc(2).max(1);
        card = rc(card.left + line, card.top + line, card.right - line, card.bottom - line);
        fill(dc, card, bg, corner - 2 * line);
    } else if bg != listbg() || focused { fill(dc, card, bg, corner); } // the focused one can unfold over the row below
    // the whole image is drawn, its empty upper part too
    let mut it: LVITEMW = std::mem::zeroed();
    (it.mask, it.iItem) = (LVIF_IMAGE, i as i32);
    if SendMessageW(list, LVM_GETITEMW, 0, &mut it as *mut _ as isize) != 0 && it.iImage >= 0 {
        let (mut w, mut h) = (0, 0);
        ImageList_GetIconSize(himl as _, &mut w, &mut h);
        let (x, y) = (p.picture.left, p.picture.bottom - h);
        if cut { draw_dimmed(himl, it.iImage, dc, x, y, w, h); } else { ImageList_Draw(himl as _, it.iImage, dc, x, y, ILD_TRANSPARENT); }
    }
    if focused && SendMessageW(list, LVM_GETEDITCONTROL, 0, 0) != 0 { return true; } // its name box is open
    SetBkMode(dc, TRANSPARENT as i32);
    let old = SelectObject(dc, SendMessageW(list, WM_GETFONT, 0, 0) as HGDIOBJ);
    if small { text(dc, &name, p.name, pal().text, DT_LEFT); } else {
        let mut tm: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(dc, &mut tm);
        let line_h = tm.tmHeight.max(1);
        let most = ((p.name.bottom - p.name.top) / line_h).max(1); // as many as the list has made room for
        for (k, line) in label(list, i, &name, most as usize).split('\n').enumerate() {
            let y = p.name.top + k as i32 * line_h;
            text(dc, line, rc(p.name.left, y, p.name.right, y + line_h), pal().text, DT_CENTER);
        }
    }
    SelectObject(dc, old);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(a: RECT, b: RECT) -> bool { a.left >= b.left && a.top >= b.top && a.right <= b.right && a.bottom <= b.bottom }

    #[test]
    fn a_card_holds_its_picture_and_name_and_leaves_a_gap_to_the_next_one() {
        let _lock = compact::TESTING.lock().unwrap_or_else(|e| e.into_inner());
        for dpi in [96, 144, 192] {
            set_dpi(dpi);
            for px in [48, 96, 256].map(sc) {
                let cx = px + sc(30);
                for head in [0, sc(GROUP_HEAD_PAD)] {
                    let icon = rc(0, 50, cx, 50 + px + head + 4);
                    let p = place(icon, rc(sc(10), icon.bottom + 1, cx - sc(10), icon.bottom + 1 + 2 * sc(19)), (px, px + head), head, false);
                    assert!(inside(p.picture, p.card) && inside(p.name, p.card), "{dpi} {px} {head}");
                    assert_eq!((p.picture.right - p.picture.left, p.picture.bottom - p.picture.top), (px, px));
                    assert!(p.card.left > 0 && p.card.right < cx, "beside it stands another card");
                    assert!(head == 0 || p.card.top > icon.top, "the heading's room is no part of the card");
                }
            }
        }
        set_dpi(96);
    }

    #[test]
    fn a_small_icon_has_its_name_beside_it_on_one_card() {
        let p = place(rc(0, 24, 20, 47), rc(20, 24, 231, 47), (16, 16), 0, true);
        assert!(inside(p.picture, p.card) && inside(p.name, p.card) && p.picture.right <= p.name.left);
        assert_eq!((p.card.left, p.card.right, p.picture.left, p.picture.top), (0, 231, 2, 27));
    }

    #[test]
    fn only_the_keys_that_go_through_the_items_show_the_focus() {
        for vk in [0x20, 0x21, 0x23, 0x24, 0x25, 0x28] { assert!(walks(vk), "{vk:#x}"); }
        for vk in [0x10, 0x11, 0x12, 0x1B, 0x2E, 0x43, 0x74] { assert!(!walks(vk), "Shift, Ctrl, Alt, Esc, Delete, C, F5: {vk:#x}"); }
    }
}
