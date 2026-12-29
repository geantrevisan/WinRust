#![allow(unsafe_op_in_unsafe_fn)]
//! What a screen reader is told about the drawn parts of the window (see `winrust_common::a11y`): the strip on top (tabs,
//! buttons, the address) and the pane on the left. The file list is Windows' own control and speaks for itself. A press is
//! the click the mouse would make.
use super::*;
use winrust_common::a11y::{self, Act, Item, Role, Source, State};

const CHROME: Source = Source { items: chrome_items, act: chrome_act };
const PANE: Source = Source { items: pane_items, act: pane_act };
const ADDRESS: i32 = 90; // between the commands and the tabs
/// A press in the pane lands this far from its left edge, clear of the scroll bar and the grip at the right.
const PRESS_X: i32 = 24;

pub(crate) unsafe fn chrome(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> { a11y::message(h, m, wp, lp, &CHROME) }
pub(crate) unsafe fn pane(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> { a11y::message(h, m, wp, lp, &PANE) }

fn client(h: HWND) -> RECT {
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(h, &mut r);
        r
    }
}

fn chrome_items(h: HWND) -> Option<Vec<Item>> {
    let (tabs, active, back, fwd, dir) = ST.with(|c| c.try_borrow().ok().map(|s| {
        let tabs: Vec<PathBuf> = s.tabs.iter().map(|t| t.dir.clone()).collect();
        (tabs, s.active, s.hist.pos > 0, s.hist.pos + 1 < s.hist.v.len(), s.dir.clone())
    }))?;
    let l = layout(client(h).right, tabs.len());
    let mut v = Vec::new();
    for (i, dir) in tabs.iter().enumerate() {
        let Some(r) = key_rect(&l, TAB + i as i32) else { continue };
        let name = crate::label(dir);
        let (r, close) = (r, l.close.get(i).copied().filter(|c| tabs.len() > 1 && c.right > c.left));
        v.push(Item::new(TAB + i as i32, Role::Tab, name.clone(), r).state(State::Selected(i == active)));
        if let Some(c) = close {
            v.push(Item::new(CLOSE + i as i32, Role::Button, tf!("Закрыть вкладку {}", "Close tab {}", pt: "Fechar guia {}", es: "Cerrar pestaña {}",
                zh: "关闭标签页 {}", tw: "關閉分頁 {}", name), c));
        }
    }
    let mut keys = vec![TABS_PREV, TABS_NEXT, PLUS, BACK, FWD, UP, RELOAD, ADDRESS, SCOPE, SEARCH, NEW];
    keys.extend(CMD..CMD_END);
    keys.extend([VIEW, SIDE, MORE]);
    for k in keys {
        if (k == BACK && !back) || (k == FWD && !fwd) { continue; } // nowhere to go
        if k == ADDRESS {
            let name = t!("Адрес", "Address", pt: "Endereço", es: "Dirección", zh: "地址", tw: "位址");
            let at = if no_folder(&dir) { crate::label(&dir) } else { dir.display().to_string() };
            v.push(Item::new(k, Role::Choice, name, l.pill).value(at));
            let parts: Vec<(RECT, PathBuf)> = CRUMBS.with_borrow(Clone::clone);
            v.extend(parts.iter().enumerate().map(|(i, (r, p))| Item::new(CRUMB + i as i32, Role::Button, crate::label(p), *r)));
        } else if let Some(r) = key_rect(&l, k).filter(|r| r.right > r.left) {
            v.push(Item::new(k, Role::Button, tip_text(k), r));
        }
    }
    v.retain(|i| !i.name.is_empty());
    Some(v)
}

unsafe fn click(h: HWND, x: i32, y: i32) {
    let at = ((y as u32 & 0xFFFF) << 16 | (x as u32 & 0xFFFF)) as i32 as LPARAM;
    SendMessageW(h, WM_LBUTTONDOWN, 1, at);
    SendMessageW(h, WM_LBUTTONUP, 0, at);
}

unsafe fn chrome_act(h: HWND, id: i32, act: Act) {
    if act != Act::Press { return; }
    if id == ADDRESS { return crate::edits::address_focus(); }
    let Some(r) = chrome_items(h).and_then(|v| v.into_iter().find(|i| i.id == id)).map(|i| i.rect) else { return };
    // a tab's own middle can be under its close button when it is narrow
    let x = if (TAB..CLOSE).contains(&id) { r.left + (r.right - r.left) / 4 } else { (r.left + r.right) / 2 };
    click(h, x, (r.top + r.bottom) / 2);
}

fn pane_items(h: HWND) -> Option<Vec<Item>> {
    let (cr, hot) = (client(h), ST.with(|c| c.try_borrow().ok().map(|s| s.dir.clone()))?);
    nav_pins::NAV.with(|n| n.try_borrow().ok().map(|n| {
        pane_rows(&n, cr.bottom, NAVSCROLL.get()).filter(|(_, it, _)| !it.title.is_empty()).map(|(i, it, top)| {
            let r = RECT { left: 0, top, right: cr.right, bottom: top + nav_h(it) };
            let role = if it.path.as_os_str().is_empty() { Role::Heading } else if it.sec.is_some() { Role::Button } else { Role::Line };
            let state = if role == Role::Line { State::Selected(it.path == hot) } else { State::None };
            let value = match it.sec {
                Some(s) if section_folded(s) => t!("свёрнуто", "collapsed", pt: "recolhido", es: "contraído", zh: "已折叠", tw: "已摺疊").into(),
                Some(_) => t!("развёрнуто", "expanded", pt: "expandido", es: "expandido", zh: "已展开", tw: "已展開").into(),
                None => it.cap.map_or_else(String::new, free_text),
            };
            Item::new(i as i32, role, it.title.as_str(), r).value(value).state(state)
        }).collect()
    }))
}

unsafe fn pane_act(h: HWND, id: i32, act: Act) {
    if act != Act::Press { return; }
    let Some(r) = pane_items(h).and_then(|v| v.into_iter().find(|i| i.id == id)).map(|i| i.rect) else { return };
    click(h, sc(PRESS_X), ((r.top.max(0)) + r.bottom.min(client(h).bottom)) / 2);
}
