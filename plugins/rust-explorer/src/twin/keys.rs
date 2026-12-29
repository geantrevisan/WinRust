//! Keys while the second pane is shown.
use super::*;
use winrust_common::shortcuts::{self as sc, Action, MOD_ALT, MOD_CONTROL};

/// A key pressed in either list. True when it was for the panes. Tab goes from one to the other.
pub(crate) unsafe fn key(msg: &MSG, main: HWND) -> bool {
    let list = list() as HWND;
    if list.is_null() || !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) || (msg.hwnd != list && msg.hwnd != main) { return false; }
    let (vk, mods, root) = (msg.wParam as u32, sc::current_mods(), GetAncestor(msg.hwnd, GA_ROOT));
    if vk == 0x09 && mods == 0 {
        SetFocus(if msg.hwnd == list { main } else { list });
        return true;
    }
    if msg.hwnd != list { return false; }
    if quicklook::key(vk, mods) { return true; }
    let is = |a: Action| sc::get(a).matches(mods, vk);
    match () {
        _ if is(Action::ExplorerQuickLook) => quicklook::toggle(root),
        _ if is(Action::ExplorerParent) || (vk == 0x26 && mods == MOD_ALT) => up(),
        _ if is(Action::ExplorerBack) => back(),
        _ if is(Action::ExplorerRefresh) => refresh(),
        _ if is(Action::ExplorerTwoPanes) => toggle(root),
        _ if is(Action::ExplorerRename) => rename(list),
        _ if is(Action::ExplorerDelete) => remove(root),
        _ if is(Action::ExplorerNewFolder) => new_folder(root),
        _ if is(Action::ExplorerProperties) => { let sel = selected(); if !sel.is_empty() { properties_many(root, &sel); } }
        _ if is(Action::ExplorerCopyPath) => { let _ = sh::clip_text(root, &path_text(&selected())); }
        _ if mods == MOD_CONTROL && vk == 0x41 => window::state(list, usize::MAX, LVIS_SELECTED),
        _ if mods == MOD_CONTROL && matches!(vk, 0x43 | 0x58) => clip(root, vk == 0x58),
        _ if mods == MOD_CONTROL && vk == 0x56 => put_in(root),
        _ => return false,
    }
    true
}

pub(super) fn rename(list: HWND) {
    let i = put(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    if i >= 0 { put(list, LVM_EDITLABELW, i as usize, 0); }
}

pub(super) fn remove(root: HWND) {
    let sel = selected();
    if !sel.is_empty() { delete_in_background(root, &sel); }
}

pub(super) fn clip(root: HWND, cut: bool) {
    let sel = selected();
    if !sel.is_empty() { let _ = sh::clip_set(root as _, &sel, cut); }
}

pub(super) fn put_in(root: HWND) {
    if let Some(d) = dir().filter(|d| !no_folder(d)) { paste_here(root, &d); }
}

pub(super) fn new_folder(root: HWND) {
    let Some(d) = dir().filter(|d| !no_folder(d)) else { return };
    match new_entry(&d, new_folder_label(), true) {
        Ok(name) => show(d, name.into_iter().collect()),
        Err(e) => warn(root, &e),
    }
}
