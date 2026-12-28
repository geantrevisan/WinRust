//! The menus a program has itself: read from its window's menu handle, chosen by the message the menu would send. Programs
//! that draw their own menus (browsers, Electron, WinUI) have no handle, and nothing is made up for them.

use super::*;
use std::rc::Rc;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMenu, GetMenuInfo, GetMenuItemCount, GetMenuItemInfoW, HMENU, MENUINFO, MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED, MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID,
    MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, MIM_STYLE, MNS_NOTIFYBYPOS, WM_INITMENUPOPUP, WM_MENUCOMMAND, WM_UNINITMENUPOPUP,
};

/// More rows than this go into a "More" menu of their own: the panel does not scroll.
const ROWS: usize = 30;

/// A menu's name on the program's menu line.
#[derive(Clone, PartialEq)]
pub(super) struct Title {
    pub(super) text: String,
    menu: isize, // its popup
    pos: usize,
}

struct Item {
    text: String,
    keys: String,
    id: u32,
    pos: usize,
    sub: isize,
    on: bool,
    dead: bool,
    line: bool, // a divider stands above it
}

/// The items of a menu; the ones without a text (pictures, a maximized child's buttons) are left out.
unsafe fn items(menu: HMENU) -> Vec<Item> {
    let mut v = Vec::new();
    let mut line = false;
    for pos in 0..GetMenuItemCount(menu).clamp(0, 400) {
        let mut buf = [0u16; 256];
        let mut m: MENUITEMINFOW = zeroed();
        m.cbSize = size_of::<MENUITEMINFOW>() as u32;
        m.fMask = MIIM_STRING | MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU;
        m.dwTypeData = buf.as_mut_ptr();
        m.cch = buf.len() as u32;
        if GetMenuItemInfoW(menu, pos as u32, 1, &mut m) == 0 { continue; }
        if m.fType & MFT_SEPARATOR != 0 {
            line = !v.is_empty();
            continue;
        }
        let (text, keys) = label(&String::from_utf16_lossy(&buf[..(m.cch as usize).min(buf.len())]));
        if text.is_empty() { continue; }
        v.push(Item { text, keys, id: m.wID, pos: pos as usize, sub: m.hSubMenu as isize, on: m.fState & MFS_CHECKED != 0, dead: m.fState & MFS_DISABLED != 0, line });
        line = false;
    }
    v
}

/// The program's menu line; empty when it has none.
pub(super) unsafe fn titles(app: HWND) -> Vec<Title> {
    let menu = GetMenu(app);
    if menu.is_null() { return Vec::new(); }
    items(menu).into_iter().filter(|i| i.sub != 0).take(16).map(|i| Title { text: i.text, menu: i.sub, pos: i.pos }).collect()
}

/// How a menu reads, a line per item.
#[cfg(test)]
pub(super) unsafe fn outline(title: &Title) -> Vec<String> {
    items(title.menu as HMENU).iter().map(|i| {
        format!("{}{} [{}]{}{}{}", if i.line { "-" } else { "" }, i.text, i.keys, if i.dead { " grey" } else { "" }, if i.on { " on" } else { "" }, if i.sub != 0 { " >" } else { "" })
    }).collect()
}

/// Opens a menu of the program under the bar at `x`.
pub(super) unsafe fn open(app: HWND, title: &Title, x: i32) {
    popup(app, title.menu, title.pos, title.text.clone(), x, 0, None);
}

/// Shows the popup `menu`, from its row `from` on; `back` is the menu that led to it.
unsafe fn popup(app: HWND, menu: isize, pos: usize, name: String, x: i32, from: usize, back: Option<Rc<dyn Fn()>>) {
    // the program fills its menu in and greys what cannot be chosen when it is about to open
    let mut r = 0usize;
    SendMessageTimeoutW(app, WM_INITMENUPOPUP, menu as usize, (pos & 0xFFFF) as isize, SMTO_ABORTIFHUNG, 250, &mut r);
    let mut list: Vec<Item> = items(menu as HMENU).into_iter().skip(from).collect();
    SendMessageTimeoutW(app, WM_UNINITMENUPOPUP, menu as usize, 0, SMTO_ABORTIFHUNG, 100, &mut r);
    if list.is_empty() { return; }
    let more = list.len() > ROWS;
    list.truncate(ROWS);
    let mut rows: Vec<fly::MItem> = list.iter().enumerate().map(|(i, it)| {
        let row = if it.dead { fly::MItem::head(&it.text) } else { fly::MItem::new(&it.text) };
        let row = if it.sub != 0 { row.hint("\u{203A}") } else { row.hint(it.keys.clone()) }.on(it.on);
        if it.line && i > 0 { row.sep() } else { row }
    }).collect();
    if more {
        rows.push(fly::MItem::new(t!("Ещё", "More", pt: "Mais", es: "Más", zh: "更多", tw: "更多")).hint("\u{203A}").sep());
    }
    if rows.iter().any(|r| r.label.chars().count() + r.hint.chars().count() > 30) { fly::widen_next_menu(90); }
    let head = back.is_some().then(|| (null_mut(), "\u{E700}", name.clone(), String::new()));
    if let Some(back) = back.clone() { fly::menu_back(move || back()); }
    let again: Rc<dyn Fn()> = {
        let (name, back) = (name.clone(), back.clone());
        Rc::new(move || unsafe { popup(app, menu, pos, name.clone(), x, from, back.clone()) })
    };
    fly::menu(x, head, rows, move |i| {
        if IsWindow(app) == 0 { return; }
        match list.get(i) {
            None => popup(app, menu, pos, name, x, from + ROWS, Some(again)),
            Some(it) if it.sub != 0 => popup(app, it.sub, it.pos, it.text.clone(), x, 0, Some(again)),
            Some(it) => choose(app, menu as HMENU, it),
        }
    });
    drop_menu(x);
}

/// Does what choosing the item in the program's own menu does.
unsafe fn choose(app: HWND, menu: HMENU, it: &Item) {
    crate::run::allow_fg(app);
    force_fg(app);
    let mut mi: MENUINFO = zeroed();
    mi.cbSize = size_of::<MENUINFO>() as u32;
    mi.fMask = MIM_STYLE;
    if GetMenuInfo(menu, &mut mi) != 0 && mi.dwStyle & MNS_NOTIFYBYPOS != 0 {
        PostMessageW(app, WM_MENUCOMMAND, it.pos, menu as isize);
    } else if it.id >= 0xF000 && it.id <= 0xFFFF {
        PostMessageW(app, WM_SYSCOMMAND, it.id as usize, 0);
    } else {
        PostMessageW(app, WM_COMMAND, (it.id & 0xFFFF) as usize, 0);
    }
}

fn drop_menu(x: i32) {
    fly::drop_from(x, unsafe { menus::under() }, false);
}
