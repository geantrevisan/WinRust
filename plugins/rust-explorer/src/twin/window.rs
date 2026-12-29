//! The window of the second pane: a header of its own and a details list below it.
use super::*;
use crate::ui::{WM_MOUSELEAVE, sc};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};

const WATCH: usize = 1;
pub(super) const HEAD: i32 = 36;

pub(super) unsafe fn create(root: HWND) -> bool {
    let inst = GetModuleHandleW(ptr::null());
    let wnd = CreateWindowExW(0, w("RxTwin").as_ptr(), w(label()).as_ptr(), WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN, 0, 0, 0, 0, root, 0 as _, inst, ptr::null());
    if wnd.is_null() { return false; }
    let style = WS_CHILD | WS_VISIBLE | LVS_REPORT | LVS_OWNERDATA | LVS_SHAREIMAGELISTS | LVS_SHOWSELALWAYS | LVS_EDITLABELS;
    let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), style, 0, 0, 0, 0, wnd, 0 as _, inst, ptr::null());
    if list.is_null() { DestroyWindow(wnd); return false; }
    put(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
    put(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, ui::small_icons());
    col(list, 0, column_name(0), sc(200));
    col(list, 1, column_name(1), sc(140));
    col(list, 2, column_name(3), sc(84));
    ui::style_list(list);
    let _ = sh::register_drop(list as _, root as isize);
    TWIN.set(Some(Twin { wnd: wnd as isize, list: list as isize, dir: PathBuf::new(), seen: None, rows: vec![], trail: vec![], sort: (0, true), select: vec![], era: 0, hot: Part::None, lit: -1 }));
    SetTimer(wnd, WATCH, 1500, None);
    true
}

/// Sets the state of row `i`, or of all (usize::MAX).
pub(super) unsafe fn state(list: HWND, i: usize, state: u32) {
    let mut it: LVITEMW = std::mem::zeroed();
    (it.stateMask, it.state) = (LVIS_SELECTED | LVIS_FOCUSED, state);
    put(list, LVM_SETITEMSTATE, i, &it as *const _ as isize);
}

/// The row under screen point `p`, or -1.
pub(super) unsafe fn row_at(mut p: POINT) -> isize {
    let list = list() as HWND;
    ScreenToClient(list, &mut p);
    let mut hit: LVHITTESTINFO = std::mem::zeroed();
    hit.pt = p;
    put(list, LVM_SUBITEMHITTEST, 0, &mut hit as *mut _ as isize)
}

/// The buttons of the header, from the left and from the right.
pub(super) fn parts(w: i32) -> [(Part, RECT); 4] {
    let at = |x: i32| ui::rc(x, sc(4), x + sc(28), sc(32));
    [(Part::Back, at(sc(6))), (Part::Up, at(sc(36))), (Part::Swap, at(w - sc(66))), (Part::Close, at(w - sc(36)))]
}

unsafe fn part_at(h: HWND, lp: LPARAM) -> Part {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    parts(cr.right).into_iter().find(|(_, r)| ui::inside(r, lp as i16 as i32, (lp >> 16) as i16 as i32)).map_or(Part::None, |p| p.0)
}

/// The columns fill the list; a narrow pane shows no date.
unsafe fn fit(list: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let date = if cr.right < sc(430) { 0 } else { sc(140) };
    let size = sc(84);
    for (i, w) in [(1, date), (2, size), (0, (cr.right - date - size).max(sc(120)))] { put(list, LVM_SETCOLUMNWIDTH, i, w as isize); }
}

/// Opens the row with the focus: a folder here, a file with its program.
pub(super) fn activate_picked(root: HWND) {
    let rows = picked_rows();
    match rows.as_slice() {
        [(p, true)] if can_show(p) => go(p.clone()),
        [] => {}
        rows => for (p, _) in rows.iter().filter(|r| !r.1).take(MOST) { unsafe { activate(root, p.clone(), false) }; }
    }
}

unsafe fn text_of(lp: LPARAM) {
    let it = &mut (*(lp as *mut NMLVDISPINFOW)).item;
    if it.mask & LVIF_TEXT == 0 || it.cchTextMax <= 0 || it.pszText.is_null() { return; }
    // the rows are painted by hand; this is what a screen reader says and the name box holds
    let s = with(|t| t.rows.get(it.iItem.max(0) as usize).map(|r| match it.iSubItem {
        0 => paint::title(r, this_pc(&t.dir)),
        1 => date_text(r.shown_time()),
        _ => if r.size == SIZE_UNKNOWN { String::new() } else { size_text(r.size) },
    })).flatten().unwrap_or_default();
    let u: Vec<u16> = s.encode_utf16().take(it.cchTextMax as usize - 1).collect();
    ptr::copy_nonoverlapping(u.as_ptr(), it.pszText, u.len());
    *it.pszText.add(u.len()) = 0;
}

unsafe fn renamed(root: HWND, lp: LPARAM) {
    let it = &(*(lp as *const NMLVDISPINFOW)).item;
    if it.pszText.is_null() { return; }
    let new = wstr(it.pszText);
    let Some((from, _)) = with(|t| path_of(t, it.iItem.max(0) as usize)).flatten() else { return };
    let old = from.file_name().map(exact::show_name).unwrap_or_default();
    let new = ui::keep_link_ext(&from, new);
    if new.is_empty() || new == old { return; }
    if ui::has_invalid_name_chars(&new) { return warn(root, handlers::bad_name_text()); }
    let (outcome, name) = desk::rename_file(root, &from, &new);
    match outcome {
        sh::Outcome::Done => { record_rename(&from, name.as_deref()); show(dir().unwrap_or_default(), name.into_iter().collect()); reload_kept(root); }
        sh::Outcome::Failed(e) if exact::beyond_shell(&from) => warn(root, &e),
        _ => {}
    }
}

unsafe fn notified(h: HWND, lp: LPARAM) -> LRESULT {
    let (nm, root) = (&*(lp as *const NMHDR), GetParent(h));
    if nm.hwndFrom != list() as HWND { return 0; }
    match nm.code {
        NM_CUSTOMDRAW => return paint::row(lp),
        LVN_GETDISPINFOW => text_of(lp),
        NM_DBLCLK | NM_RETURN => activate_picked(root),
        NM_SETFOCUS => if !ACTIVE.replace(true) { repaint_head(); InvalidateRect(nm.hwndFrom, ptr::null(), 0); },
        NM_KILLFOCUS => { InvalidateRect(nm.hwndFrom, ptr::null(), 0); }
        LVN_ITEMCHANGED | LVN_ODSTATECHANGED => quicklook::follow(),
        LVN_COLUMNCLICK => {
            let col = [0, 1, 3][((*(lp as *const NMLISTVIEW)).iSubItem.max(0) as usize).min(2)];
            with(|t| t.sort = if t.sort.0 == col { (col, !t.sort.1) } else { (col, col == 0) });
            refresh();
        }
        LVN_BEGINDRAG | LVN_BEGINRDRAG => {
            let paths = selected();
            if !paths.is_empty() { let _ = sh::drag(root, nm.hwndFrom as _, &paths); after_job(root); refresh(); }
        }
        LVN_BEGINLABELEDITW => {
            if dir().is_some_and(|d| this_pc(&d)) { return 1; }
            let i = (*(lp as *const NMLVDISPINFOW)).item.iItem.max(0) as usize;
            let stem = with(|t| t.rows.get(i).map(|r| ui::stem_utf16_len(&r.name, r.dir))).flatten().unwrap_or(0);
            PostMessageW(put(nm.hwndFrom, LVM_GETEDITCONTROL, 0, 0) as HWND, 0xB1 /* EM_SETSEL */, 0, stem as isize); // the type stays
        }
        LVN_ENDLABELEDITW => renamed(root, lp),
        LVN_ODFINDITEMW => {
            // typing the start of a name goes to it
            let f = &*(lp as *const NMLVFINDITEMW);
            if f.lvfi.flags & (LVFI_STRING | LVFI_PARTIAL) == 0 || f.lvfi.psz.is_null() { return -1; }
            let typed = wstr(f.lvfi.psz as _).to_lowercase();
            return with(|t| {
                let n = t.rows.len();
                (0..n).map(|k| (k + f.iStart.max(0) as usize) % n).find(|&i| t.rows[i].name.to_lowercase().starts_with(&typed)).map_or(-1, |i| i as isize)
            }).unwrap_or(-1);
        }
        _ => {}
    }
    0
}

pub(crate) unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => { paint::head(h); 0 }
        WM_ERASEBKGND => 1,
        WM_SIZE => {
            let list = list() as HWND;
            if !list.is_null() { MoveWindow(list, 0, sc(HEAD), lp as u16 as i32, ((lp >> 16) as u16 as i32 - sc(HEAD)).max(0), 1); fit(list); }
            InvalidateRect(h, ptr::null(), 0);
            0
        }
        WM_NOTIFY => notified(h, lp),
        crate::wm::WM_TWIN_ROWS => { told(crate::wm::TWIN_ROWS.take(wp)); fit(list() as HWND); 0 }
        WM_TIMER if wp == WATCH => { if IsWindowVisible(h) != 0 && put(list() as HWND, LVM_GETEDITCONTROL, 0, 0) == 0 && stale() { refresh(); } 0 }
        WM_TIMER => { InvalidateRect(h, ptr::null(), 0); 0 } // a button lights up
        WM_MOUSEMOVE => {
            let p = part_at(h, lp);
            if with(|t| std::mem::replace(&mut t.hot, p) != p) == Some(true) { InvalidateRect(h, ptr::null(), 0); }
            TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            0
        }
        WM_MOUSELEAVE => { with(|t| t.hot = Part::None); InvalidateRect(h, ptr::null(), 0); 0 }
        WM_LBUTTONDOWN => { SetFocus(list() as HWND); 0 }
        WM_LBUTTONUP => {
            match part_at(h, lp) {
                Part::Back => back(),
                Part::Up => up(),
                Part::Swap => swap(GetParent(h)),
                Part::Close => shut(GetParent(h)),
                Part::None => {}
            }
            0
        }
        WM_CONTEXTMENU => { menu::open(GetParent(h), lp); 0 }
        WM_DESTROY => { drop(TWIN.take()); 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
