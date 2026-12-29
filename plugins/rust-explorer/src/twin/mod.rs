//! The second pane: another folder right of the file list, for copying and moving between the two. F8 (configurable) or the View menu
//! shows it. It is a details list of its own with its own folder, selection and way back; the tabs, the address and the views belong to
//! the first one. The pane used last takes a folder clicked on the left. Files go across by drag and drop, the clipboard or "Copy /
//! Move to the other pane" in the menus.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::cell::Cell;

mod keys;
mod menu;
mod paint;
mod window;

pub(crate) use keys::key;
pub(crate) use menu::{append, picked};
pub(crate) use window::proc;

const LIST_MIN: i32 = 260; // neither pane gets narrower (DIP)
pub(crate) const MENU_TWIN_OPEN: u32 = 0x9023;
pub(crate) const MENU_TWIN_COPY: u32 = 0x9024;
pub(crate) const MENU_TWIN_MOVE: u32 = 0x9025;

/// A button of the pane's header.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part { None, Back, Up, Swap, Close }

struct Twin {
    wnd: isize,
    list: isize,
    dir: PathBuf,
    seen: Option<std::time::SystemTime>, // the folder's time when its rows were read
    rows: Vec<Row>,
    trail: Vec<PathBuf>, // where Back goes
    sort: (usize, bool),
    select: Vec<String>, // the names to select once they are listed
    era: u32,
    hot: Part,
    lit: isize, // the folder a drag is over
}

thread_local! {
    static TWIN: RefCell<Option<Twin>> = const { RefCell::new(None) };
    static ACTIVE: Cell<bool> = const { Cell::new(false) }; // it had the keyboard last
}

fn with<R>(f: impl FnOnce(&mut Twin) -> R) -> Option<R> { TWIN.with(|t| t.try_borrow_mut().ok().and_then(|mut t| t.as_mut().map(f))) }

pub(crate) fn on() -> bool { with(|_| ()).is_some() }
pub(crate) fn list() -> isize { with(|t| t.list).unwrap_or(0) }
pub(crate) fn dir() -> Option<PathBuf> { with(|t| t.dir.clone()) }
/// The second pane is the one in use.
pub(crate) fn active() -> bool { ACTIVE.get() && on() }

/// The file list has the keyboard again.
pub(crate) fn left_focused() { if ACTIVE.replace(false) { repaint_head(); } }

fn repaint_head() { if let Some(h) = with(|t| t.wnd) { unsafe { InvalidateRect(h as HWND, ptr::null(), 0); } } }

/// Remembers that the pane is shown, and its folder.
fn marker() -> PathBuf { place_file().with_file_name("second-pane") }

pub(crate) fn label() -> &'static str {
    t!("Две панели", "Two panes", ar: "لوحتان", ja: "2 画面表示", pt: "Dois painéis", zh: "双面板", es: "Dos paneles", de: "Zwei Bereiche", fr: "Deux volets", tr: "İki bölme", tw: "雙面板", ko: "두 개의 창", uk: "Дві панелі", pl: "Dwa panele")
}

/// The width of the pane out of `avail`, the room of both lists: half of it, or 0 while they do not both fit.
pub(crate) fn width(avail: i32) -> i32 { if on() { share(avail, ui::sc(LIST_MIN)) } else { 0 } }

fn share(avail: i32, least: i32) -> i32 { if avail < 2 * least { 0 } else { avail / 2 } }

/// Where the window has room for it.
pub(crate) unsafe fn place(x: i32, y: i32, w: i32, h: i32) {
    if let Some(wnd) = with(|t| t.wnd as HWND) { MoveWindow(wnd, x, y, w, h, 1); }
}

/// Shows the pane again if it was there when the last window closed.
pub(crate) fn init(h: HWND) {
    if let Ok(dir) = fs::read_to_string(marker()) { open(h, PathBuf::from(dir.trim())); }
}

pub(crate) fn toggle(h: HWND) {
    if on() { return shut(h); }
    let here = cur_dir();
    open(h, if no_folder(&here) || in_zip() { THIS_PC.into() } else { here });
    unsafe { relayout(h); }
}

fn open(h: HWND, dir: PathBuf) {
    if !unsafe { window::create(h) } { return; }
    go(if dir.is_absolute() && !dir.is_dir() { THIS_PC.into() } else { dir });
}

fn shut(h: HWND) {
    let Some(wnd) = with(|t| t.wnd) else { return };
    ACTIVE.set(false);
    unsafe { DestroyWindow(wnd as HWND); }
    let _ = fs::remove_file(marker());
    unsafe {
        relayout(h);
        SetFocus(ST.with_borrow(|st| st.list));
    }
}

unsafe fn relayout(h: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    ui::layout_children(cr.right, cr.bottom);
}

/// Goes to `dir` and remembers the way back.
pub(crate) fn go(dir: PathBuf) {
    with(|t| if !t.dir.as_os_str().is_empty() && t.dir != dir { let from = t.dir.clone(); t.trail.push(from); });
    show(dir, vec![]);
}

/// Whether `dir` can be shown here: archives, phones and WinRust's own pages are for the first pane.
pub(crate) fn can_show(dir: &Path) -> bool {
    this_pc(dir) || (dir.is_absolute() && !is_bin(dir) && !sh::is_portable(&dir.to_path_buf()) && zipx::split_zip(dir).is_none())
}

fn show(dir: PathBuf, select: Vec<String>) {
    let Some((wnd, era, sort)) = with(|t| {
        t.era = t.era.wrapping_add(1);
        t.select = select;
        (t.wnd, t.era, t.sort)
    }) else { return };
    let seen = listing::changed_at(&dir);
    if this_pc(&dir) || unc_server(&dir).is_some() { return arrived(Rows { era, seen, rows: listing::rows_for(&dir, sort), dir }); }
    std::thread::spawn(move || {
        let rows = listing::rows_for(&dir, sort);
        let own = rows.as_deref().filter(|_| !finding::remote(&dir)).map(own_icons).unwrap_or_default();
        let from = dir.clone();
        if wm::TWIN_ROWS.post(wnd, News::Rows(Rows { era, seen, rows, dir })).is_err() || own.is_empty() { return; }
        let _com = unsafe { ComGuard::init_sta() };
        let icons = own.into_iter().map(|(i, name)| (i, icon_of(&exact::row_path(&from, &name), false))).collect();
        let _ = wm::TWIN_ROWS.post(wnd, News::Icons(era, icons));
    });
}

/// The files whose icon is in the file itself. Many of them would keep the disk busy: the rest show the icon of their type.
fn own_icons(rows: &[Row]) -> Vec<(usize, String)> {
    let own = |r: &Row| !r.dir && Path::new(&r.name).extension().is_some_and(|e| navigate::own_icon_type(&e.to_string_lossy()));
    rows.iter().enumerate().filter(|(_, r)| own(r)).take(300).map(|(i, r)| (i, r.name.clone())).collect()
}

/// What the reader sends: the rows, then the icons that take longer.
pub(crate) enum News { Rows(Rows), Icons(u32, Vec<(usize, i32)>) }

fn told(n: News) {
    match n {
        News::Rows(r) => arrived(r),
        News::Icons(era, icons) => {
            let list = with(|t| {
                if t.era == era { for (i, icon) in icons { if let Some(r) = t.rows.get_mut(i) { r.icon = icon; } } }
                t.list
            });
            if let Some(list) = list { unsafe { InvalidateRect(list as HWND, ptr::null(), 0); } }
        }
    }
}

/// A folder that was read for the pane.
pub(crate) struct Rows { era: u32, seen: Option<std::time::SystemTime>, rows: Option<Vec<Row>>, dir: PathBuf }

fn arrived(r: Rows) {
    let Some((list, n, pick)) = with(|t| {
        if t.era != r.era { return None; }
        // a folder that cannot be read leaves the old one on screen; one that is gone gives way to its parent
        let Some(mut rows) = r.rows else { return Some((0, 0, vec![])) };
        let mut types = std::collections::HashMap::new();
        for row in rows.iter_mut().filter(|r| r.icon < 0) {
            let ext = if row.dir { None } else { Some(Path::new(&row.name).extension().map(|e| e.to_ascii_lowercase())) };
            row.icon = *types.entry(ext).or_insert_with(|| general_icon(&row.name, row.dir));
        }
        (t.dir, t.rows, t.seen) = (r.dir.clone(), rows, r.seen);
        let names = std::mem::take(&mut t.select);
        let pick: Vec<usize> = t.rows.iter().enumerate().filter(|(_, r)| names.iter().any(|n| n.eq_ignore_ascii_case(&r.name))).map(|(i, _)| i).collect();
        Some((t.list, t.rows.len(), pick))
    }).flatten() else { return };
    if list == 0 {
        if let Some(up) = up_target(&r.dir).filter(|_| !r.dir.is_dir()) { with(|t| t.dir = up.clone()); show(up, vec![]); }
        return;
    }
    unsafe {
        let list = list as HWND;
        put(list, LVM_SETITEMCOUNT, n, 0);
        window::state(list, usize::MAX, 0);
        for &i in &pick { window::state(list, i, LVIS_SELECTED | LVIS_FOCUSED); }
        if let Some(&i) = pick.first() { put(list, LVM_ENSUREVISIBLE, i, 0); }
        InvalidateRect(list, ptr::null(), 0);
    }
    repaint_head();
    let m = marker();
    let _ = m.parent().map(fs::create_dir_all);
    let _ = fs::write(m, r.dir.to_string_lossy().as_bytes());
}

/// The style or the scale changed.
pub(crate) fn restyle() {
    let list = list() as HWND;
    if !list.is_null() { ui::style_list(list); repaint_head(); }
}

/// Reads the folder again, the selection kept.
pub(crate) fn refresh() {
    let names = with(|t| (t.dir.clone(), t.list)).map(|(d, _)| (d, selected().into_iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).collect()));
    if let Some((dir, names)) = names.filter(|(d, _)| !d.as_os_str().is_empty()) { show(dir, names); }
}

/// The folder changed on the disk since it was read. A network folder is not asked: it can keep the window waiting.
fn stale() -> bool { with(|t| (t.dir.clone(), t.seen)).is_some_and(|(d, seen)| !this_pc(&d) && !finding::remote(&d) && listing::changed_at(&d) != seen) }

fn back() {
    if let Some(d) = with(|t| t.trail.pop()).flatten() { show(d, vec![]); }
}

fn up() {
    let Some(d) = dir() else { return };
    let from = d.file_name().map(|n| n.to_string_lossy().into_owned());
    if let Some(p) = up_target(&d) {
        with(|t| t.trail.push(d));
        show(p, from.into_iter().collect());
    }
}

/// The two panes change their folders.
fn swap(root: HWND) {
    let (Some(here), there) = (dir(), cur_dir()) else { return };
    if !can_show(&there) || ui::searching() { return; }
    listing::go(root, here);
    go(there);
}

/// The path of row `i`.
fn path_of(t: &Twin, i: usize) -> Option<(PathBuf, bool)> {
    let r = t.rows.get(i)?;
    Some(if this_pc(&t.dir) { (PathBuf::from(&r.name), true) } else { (exact::row_path(&t.dir, &r.name), r.dir) })
}

/// The selected files. Drives are places, not files that can be copied or deleted.
fn selected() -> Vec<PathBuf> { if dir().is_some_and(|d| this_pc(&d)) { vec![] } else { picked_rows().into_iter().map(|(p, _)| p).collect() } }

fn picked_rows() -> Vec<(PathBuf, bool)> {
    let list = list() as HWND;
    let next = |i: isize| Some(put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize)).filter(|&i| i >= 0);
    let rows: Vec<usize> = std::iter::successors(next(-1), |&i| next(i)).map(|i| i as usize).collect();
    with(|t| rows.into_iter().filter_map(|i| path_of(t, i)).collect()).unwrap_or_default()
}

/// The row a quick look opened from this pane is about, if the pane has the keyboard.
pub(crate) fn looked_at() -> Option<(PathBuf, Row)> {
    if !active() || dir().is_some_and(|d| this_pc(&d)) { return None; }
    let i = usize::try_from(put(list() as HWND, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize)).ok()?;
    with(|t| path_of(t, i).zip(t.rows.get(i).cloned()).map(|((p, _), r)| (p, r))).flatten()
}

/// Copies or moves `paths` into the pane that does not hold them.
fn across(root: HWND, paths: Vec<PathBuf>, to: PathBuf, cut: bool) {
    if paths.is_empty() || no_folder(&to) || zipx::split_zip(&to).is_some() { return; }
    start_transfer(root, paths, to, cut, 0, AfterTransfer::Refresh, None);
}

/// Where a drop at screen point `p` goes: the folder row under it, which lights up, or the folder shown.
pub(crate) fn drop_at(p: POINT, dragged: &[PathBuf]) -> Option<PathBuf> {
    let i = unsafe { window::row_at(p) };
    let over = with(|t| usize::try_from(i).ok().and_then(|i| path_of(t, i)).filter(|(_, dir)| *dir).map(|(p, _)| p)).flatten().filter(|p| !dragged.contains(p));
    light(if over.is_some() { i } else { -1 });
    over.or_else(|| dir().filter(|d| !no_folder(d)))
}

pub(crate) fn light(i: isize) {
    let Some((list, old)) = with(|t| (t.list as HWND, std::mem::replace(&mut t.lit, i))) else { return };
    if old != i { unsafe { InvalidateRect(list, ptr::null(), 0); } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_panes_get_half_or_there_is_only_one() {
        assert_eq!((share(1000, 260), share(521, 260), share(519, 260)), (500, 260, 0));
        assert_eq!(width(1000), 0); // not shown
    }

    #[test]
    fn only_real_folders_and_this_pc_are_shown() {
        assert!(can_show(Path::new(r"C:\Windows")) && can_show(Path::new(THIS_PC)) && can_show(Path::new(r"\\nas\share")));
        assert!(!can_show(Path::new(HOME)) && !can_show(Path::new("::recent")));
    }
}
