//! Quick look, as on the Mac: Space shows the selected file large, without opening a program, and Space or Esc closes it. The keyboard
//! stays with the file list, so the arrows walk through the files and the window follows. Pictures, PDF pages, text, films, sounds;
//! a folder and any other file get a card with their icon and details. A file that is only in the cloud is not fetched for it.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::path::Path;
use windows_sys::Win32::Graphics::Gdi::*;

mod film;
mod kind;
mod load;
mod paint;
mod pdf;
mod window;

pub(crate) use load::Loaded;
use kind::Kind;
use load::{Ask, Pic};

/// The file on screen, with what its row says about it.
#[derive(Clone, PartialEq)]
struct Target { path: PathBuf, name: String, dir: bool, size: u64, time: u64, icon: i32, readable: bool }

/// What the window paints.
enum Show {
    Waiting,
    Picture(Pic),
    Page(Pic, u32, u32),
    Text { lines: Vec<String>, cut: bool, top: usize },
    Media { film: bool },
    Card(Option<Pic>, Option<usize>),
}

/// A part of the window that can be pressed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part { None, Open, Full, Close, Before, After, Play, Sound, Seek }

struct Quick {
    hwnd: isize,
    root: isize,
    target: Target,
    show: Show,
    player: Option<film::Player>,
    film: isize, // the child window of a film
    full: bool,
    hot: Part,
    sized: bool, // the film told its size and the window has it
}

thread_local! { static NOW: RefCell<Option<Quick>> = const { RefCell::new(None) }; }

/// `f` on the open quick look, if any and if nothing is using it.
fn with<R>(f: impl FnOnce(&mut Quick) -> R) -> Option<R> { NOW.with(|n| n.try_borrow_mut().ok().and_then(|mut q| q.as_mut().map(f))) }

pub(crate) fn is_open() -> bool { with(|_| ()).is_some() }

/// The row a quick look is about: the one with the focus if it is selected, else the first selected.
fn target() -> Option<Target> {
    if let Some((path, r)) = twin::looked_at() {
        return Some(Target { name: shown_name(&r.name, false), dir: r.dir, size: r.size, time: r.shown_time(), icon: r.icon, readable: true, path });
    }
    ST.with(|st| {
        let st = st.try_borrow().ok()?;
        if this_pc(&st.dir) && !ui::searching() { return None; }
        let next = |how: u32| usize::try_from(put(st.list, LVM_GETNEXTITEM, usize::MAX, how as isize)).ok();
        let row = next(LVNI_SELECTED | LVNI_FOCUSED).or_else(|| next(LVNI_SELECTED)).and_then(|i| st.rows.get(i))?;
        if row.hdr || is_special_row(&row.name) { return None; }
        let path = exact::row_path(&st.dir, &row.name);
        let readable = !in_zip() && !sh::is_portable(&path);
        Some(Target { name: display_label(&row.name, false, page(&st.dir)), dir: row.dir, size: row.size, time: row.shown_time(), icon: row.icon, readable, path })
    })
}

/// Space: shows the selected file, or puts the window away.
pub(crate) fn toggle(root: HWND) {
    if is_open() { return close(); }
    if let Some(t) = target() { window::open(root, t); }
}

pub(crate) fn close() {
    if let Some(h) = with(|q| q.hwnd) { unsafe { DestroyWindow(h as HWND); } }
}

/// The selection changed: the window shows the new file a moment later, so holding an arrow key does not read every file.
pub(crate) fn follow() {
    if let Some(h) = with(|q| q.hwnd) { unsafe { SetTimer(h as HWND, window::FOLLOW, 70, None); } }
}

/// A key pressed in the list while the window is open. True when it was for the window.
pub(crate) fn key(vk: u32, mods: u32) -> bool {
    if mods != 0 || !is_open() { return false; }
    match vk {
        0x1B => { close(); true }
        0x21 | 0x22 => window::page(if vk == 0x21 { -1 } else { 1 }),
        _ => false,
    }
}

fn kind(t: &Target) -> Kind {
    if !t.readable || (!t.dir && preview::here(&t.path) != Some(true)) { return Kind::Other; }
    let ico = t.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ico"));
    kind::kind_of(&t.path, t.dir, is_pic(&t.path) || ico)
}
