//! What a screen reader is told about the menu bar (see `winrust_common::a11y`): its parts from left to right.

use super::*;
use winrust_common::a11y::{self, Act, Item, Role, Source, State as St};

const SOURCE: Source = Source { items, act };

pub(super) unsafe fn message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    a11y::message(h, msg, wp, lp, &SOURCE)
}

fn items(h: HWND) -> Option<Vec<Item>> {
    let mut r: RECT = unsafe { zeroed() };
    unsafe { GetClientRect(h, &mut r) };
    let open = wnd::open_part();
    ST.with(|s| s.try_borrow().ok().map(|s| {
        s.spans.iter().enumerate().map(|(i, &(p, (left, right)))| {
            let reading = s.content.status.iter().find(|x| x.0 == p).map_or("", |x| x.1.as_str());
            let (name, value) = match p {
                Part::Logo => ("WinRust", ""),
                Part::App => (s.content.name.as_str(), ""),
                Part::Menu(i) => (s.content.menus.get(i).map_or("", |m| m.text.as_str()), ""),
                Part::Go => (t!("Переход", "Go", pt: "Ir", es: "Ir", zh: "前往", tw: "前往"), ""),
                Part::Window => (t!("Окно", "Window", pt: "Janela", es: "Ventana", zh: "窗口", tw: "視窗"), ""),
                Part::Clock | Part::Meter(_) => (menus::part_name(p), reading),
                _ => (menus::part_name(p), ""), // its reading is a symbol
            };
            let state = if open == Some(p) { St::Selected(true) } else { St::None };
            Item::new(i as i32, Role::Button, name, RECT { left, right, ..r }).value(value).state(state)
        }).collect()
    }))
}

unsafe fn act(h: HWND, id: i32, act: Act) {
    let part = ST.with_borrow(|s| s.spans.get(id as usize).map(|s| s.0));
    if let (Some(p), Act::Press) = (part, act) { wnd::click(h, p); }
}
