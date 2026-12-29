//! What a screen reader is told about the window (see `winrust_common::a11y`): the side list, the page's title and the
//! overview's parts, the cards or the rows, in reading order. A press is the click the mouse would make.

use super::*;
use winrust_common::a11y::{self, Act as Ask, Item, Role, Source, State as St};

/// Where the ids of each kind begin. Below NAV: the fixed things of the sidebar and the top.
const LOGO: i32 = 1;
const MINI: i32 = 2;
const SEARCH: i32 = 3;
const USER: i32 = 4;
const BACK: i32 = 5;
const TITLE: i32 = 6;
const NOTE: i32 = 7;
const NAV: i32 = 100;
const PART: i32 = 1000;
const PICKED: i32 = 1_000_000;

const SOURCE: Source = Source { items, act };

pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    unsafe { a11y::message(hwnd, msg, wp, lp, &SOURCE) }
}

/// Tab went to item `i` of the page.
pub(super) fn focused(hwnd: HWND, i: usize) { a11y::focus_moved(hwnd, PART + i as i32) }

fn client(hwnd: HWND) -> (i32, i32) {
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    (rc.right, rc.bottom)
}

fn items(hwnd: HWND) -> Option<Vec<Item>> {
    if mini::active() { return Some(vec![]); } // the small window has its own proportions
    let (cw, ch) = client(hwnd);
    APP.with(|a| a.try_borrow().ok().map(|a| list(&a, cw, ch)))
}

fn list(a: &App, cw: i32, ch: i32) -> Vec<Item> {
    let mut v = sidebar::told(a, ch, [LOGO, MINI, SEARCH, USER, NAV]);
    let p = |x: i32| x * a.dpi / 96;
    if show_back(a) {
        v.push(Item::new(BACK, Role::Button, t!("Назад", "Back", pt: "Voltar", zh: "返回", es: "Atrás", de: "Zurück", fr: "Retour", tw: "返回"), back_rect(cw, a.dpi)));
    }
    let (left, right) = col(cw, a.dpi);
    let title = if a.home {
        t!("Обзор системы", "System overview", pt: "Visão geral do sistema", zh: "系统概览", es: "Resumen del sistema", tw: "系統概覽").to_string()
    } else {
        let card = if topbar_opts::has_cards(a.page) { topbar_opts::page_title(a.page) } else { String::new() };
        if card.is_empty() { a.pages.get(a.page).map_or(String::new(), |p| p.title.clone()) } else { card }
    };
    v.push(Item::new(TITLE, Role::Heading, title, RECT { left, top: p(20), right, bottom: p(64) }));
    let scroll = a.scroll * a.dpi / 96;
    if a.home {
        v.extend(overview::told(a, cw, scroll, PART));
    } else if a.page == SECURITY_PAGE && security::is_home() {
        v.extend((0..security::card_count()).filter_map(|i| {
            let (name, sub) = security::card_text(i)?;
            Some(Item::new(PART + i as i32, Role::Button, name, security::card_rect(i, cw, a.dpi, scroll)).help(sub))
        }));
    } else if topbar_opts::is_home(a.page) {
        v.extend((0..topbar_opts::card_count(a.page)).map(|i| {
            let (name, sub) = topbar_opts::card_text(a.page, i);
            Item::new(PART + i as i32, Role::Button, name, topbar_opts::card_rect(a.page, i, cw, a.dpi, scroll)).help(sub)
        }));
    } else if let Some(page) = a.pages.get(a.page) {
        v.extend(page.rows.iter().enumerate().filter_map(|(i, row)| {
            let top = p(ROWS_TOP + row_top(&page.rows, i)) - scroll;
            row_item(row, PART + i as i32, RECT { left, top, right, bottom: top + p(row_height(row)) })
        }));
    }
    for i in v.iter_mut().filter(|i| (PART..PICKED).contains(&i.id)) {
        i.focused = a.keyed.is_some_and(|k| a.keyed == a.hover && k as i32 + PART == i.id);
    }
    if let Some(m) = &a.msg {
        v.push(Item::new(NOTE, Role::Text, m.as_str(), bar(cw, ch, a.dpi).0));
    }
    // an open list of values stands over the rest
    if let (Some(pk), Some((r, n, _))) = (&a.pick, pick_geom(a, cw, ch)) {
        let h = p(PICK_ROW);
        v.extend(pk.items.iter().enumerate().skip(pk.top).take(n).map(|(i, name)| {
            let top = r.top + p(6) + h * (i - pk.top) as i32;
            Item::new(PICKED + i as i32, Role::Line, name.as_str(), RECT { top, bottom: top + h, ..r }).state(St::Selected(pk.cur == Some(i))).focused(pk.hover == Some(i))
        }));
    }
    v
}

/// A row as it is read out; None for the pictures, which only say something to the eye.
pub(super) fn row_item(row: &Row, id: i32, r: RECT) -> Option<Item> {
    let of = |role, name: &str| Item::new(id, role, name, r);
    let said = |name: &str, value: &str| of(Role::Text, &if value.is_empty() { name.to_string() } else { format!("{name}: {value}") });
    let switch = |name: &str, on: Option<bool>| match on {
        Some(on) => of(Role::Switch, name).state(St::On(on)),
        None => of(Role::Text, name), // no such device
    };
    Some(match row {
        Row::Hint(inner, h) => row_item(inner, id, r)?.help(h.as_str()),
        Row::Header(s) => of(Role::Heading, s),
        Row::Info(l, v) | Row::State(l, v, _) => said(l, v),
        Row::Toggle { label, key, name, on_when, default } => switch(label, Some(is_on(sys::dword(HKEY_CURRENT_USER, key, name), *on_when, *default))),
        Row::Switch(l, f, _) => switch(l, f()),
        Row::Menu(e) => switch(&e.name, Some(e.on)).help(e.subtitle.as_str()),
        Row::Optional(_, title, on) => switch(title, Some(*on)),
        Row::Cycle(l, f, Op::Nop) => said(l, &f()),
        Row::Cycle(l, f, op) => of(if listed(*op) { Role::Choice } else { Role::Button }, l).value(f()),
        Row::Item(l, v, _) => of(Role::Button, l).value(v.as_str()),
        Row::Slider(l, d, _) => match d.level() {
            Some(v) => of(Role::Slider, l).state(St::Level(v as f64)),
            None => of(Role::Text, l),
        },
        Row::Meter(l, v, share) => of(Role::Meter, l).value(v.as_str()).state(St::Level(*share as f64)),
        Row::Progress(l, n) => of(Role::Meter, l).state(St::Level(*n as f64 / 100.0)),
        Row::Wifi(n, s) => of(Role::Button, &n.ssid).value(s.as_str()),
        Row::Adapter(ad, _) => of(Role::Button, &ad.name),
        Row::Detail(menu::Detail::Info(l, v)) => said(l, v),
        Row::Detail(menu::Detail::File { label, path }) => of(Role::Button, label).value(path.as_str()),
        Row::Arrange(_) | Row::Styles(_) | Row::Walls(..) | Row::Swatches(_) | Row::Preview(_) | Row::BarPreview(..) | Row::BarPosition(_)
        | Row::PowerOrder | Row::CornerOrder(_) | Row::BarMenuItem(..) => return None,
    })
}

/// The place in `r` a click goes to: the switch at the right end, elsewhere the middle.
fn spot(row: Option<&Row>, r: RECT, dpi: i32) -> (i32, i32) {
    let x = if matches!(row, Some(Row::Menu(_))) { r.right - 38 * dpi / 96 } else { (r.left + r.right) / 2 };
    (x, (r.top + r.bottom) / 2)
}

unsafe fn act(hwnd: HWND, id: i32, ask: Ask) {
    let (cw, ch) = client(hwnd);
    let press = |x: i32, y: i32| unsafe { _ = on_lbuttondown(hwnd, (y << 16 | x & 0xFFFF) as isize) };
    unsafe {
        if id >= PICKED {
            if ask == Ask::Press && let Some(pk) = APP.with_borrow_mut(|a| a.pick.take()) {
                choose(hwnd, pk.op, (id - PICKED) as usize);
            }
        } else if id >= PART {
            let i = (id - PART) as usize;
            let Some((r, part)) = APP.with_borrow_mut(|a| {
                let r = keys::stand_on(a, cw, ch, i)?;
                Some((r, a.home.then(|| overview::parts(cw, a.dpi, a.scroll * a.dpi / 96).get(i).copied()).flatten()))
            }) else { return };
            match (ask, part) {
                (Ask::Focus, _) => { SetFocus(hwnd); focused(hwnd, i) }
                (Ask::Level(v), _) => if let Some(d) = keys::dial(i) { d.set(v as f32); stale() },
                (Ask::Press, Some((part, r))) => overview::press(hwnd, i, part, r, (r.left + r.right) / 2),
                (Ask::Press, None) => {
                    let (x, y) = APP.with_borrow(|a| spot(a.pages.get(a.page).and_then(|p| p.rows.get(i)), r, a.dpi));
                    press(x, y);
                }
            }
        } else if ask == Ask::Press {
            if id >= NAV { sidebar::open(hwnd, (id - NAV) as usize) }
            else if let Some(r) = APP.with_borrow(|a| list(a, cw, ch).iter().find(|i| i.id == id).map(|i| i.rect)) { press((r.left + r.right) / 2, (r.top + r.bottom) / 2) }
        }
        InvalidateRect(hwnd, null(), 0);
        a11y::changed(hwnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: RECT = RECT { left: 0, top: 0, right: 100, bottom: 40 };

    #[test]
    fn a_row_says_its_name_its_value_and_its_explanation() {
        let i = row_item(&Row::Hint(Box::new(Row::Item("Диск".into(), "C:".into(), Cmd::Check)), "Память".into()), 7, R).unwrap();
        assert_eq!((i.id, i.role, i.name.as_str(), i.value.as_str(), i.help.as_str()), (7, Role::Button, "Диск", "C:", "Память"));
        assert_eq!(row_item(&Row::Info("Имя".into(), "ПК".into()), 1, R).unwrap().name, "Имя: ПК");
        assert_eq!(row_item(&Row::Header("Звук".into()), 1, R).unwrap().role, Role::Heading);
    }

    #[test]
    fn a_switch_is_on_off_or_only_a_text_without_its_device() {
        let state = |f| row_item(&Row::Switch("x".into(), f, Op::Nop), 1, R).map(|i| (i.role, i.state)).unwrap();
        assert_eq!(state(|| Some(true)), (Role::Switch, St::On(true)));
        assert_eq!(state(|| Some(false)), (Role::Switch, St::On(false)));
        assert_eq!(state(|| None), (Role::Text, St::None));
    }

    #[test]
    fn a_menu_entry_is_pressed_on_its_switch() {
        assert_eq!(spot(None, R, 96), (50, 20));
        let e = menu::Entry { name: String::new(), subtitle: String::new(), clsid: String::new(), on: true, system: false, details: vec![] };
        assert_eq!(spot(Some(&Row::Menu(e)), R, 96), (62, 20));
    }
}
