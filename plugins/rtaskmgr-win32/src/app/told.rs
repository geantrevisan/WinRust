//! What a screen reader is told about the window (see `winrust_common::a11y`): the pages at the side, the buttons on top and
//! what the open page shows. The two input fields are Windows' own and speak for themselves. A press is the mouse's click.
use super::*;
use crate::faults;
use std::rc::Weak;
use winapi::shared::windef::HWND;
use winrust_common::a11y::{self, Act as Ask, Item, Role, Source, State};
use windows_sys::Win32::Foundation::RECT;

const TITLE: i32 = 1;
const TOGGLE: i32 = 2;
const TOAST: i32 = 3;
const RUN: i32 = 10;
const PAGE: i32 = 100;
const BUTTON: i32 = 200;
const HEAD: i32 = 300;
const PART: i32 = 1_000; // the parts of a page without a table
const FACT: i32 = 5_000; // texts, not to be pressed
const TOP: i32 = 10_000; // + 100 for each list
const LINE: i32 = 100_000;

const SOURCE: Source = Source { items, act };

thread_local! {
    static APP: RefCell<Weak<App>> = const { RefCell::new(Weak::new()) };
    static LINES: RefCell<HashMap<String, i32>> = RefCell::new(HashMap::new()); // rows change places: an id goes with the key
}

pub fn begin(app: &Rc<App>) { APP.set(Rc::downgrade(app)); }

pub fn message(h: HWND, m: u32, w: usize, l: isize) -> Option<isize> {
    unsafe { a11y::message(h.cast(), m, w, l, &SOURCE) }
}

fn line_id(key: &str) -> i32 {
    LINES.with_borrow_mut(|m| {
        let next = LINE + m.len() as i32;
        *m.entry(key.to_string()).or_insert(next)
    })
}

fn rect(r: R) -> RECT { RECT { left: r.l, top: r.t, right: r.r, bottom: r.b } }
fn up(r: R, by: f64) -> RECT { RECT { left: r.l, top: r.t - by as i32, right: r.r, bottom: r.b - by as i32 } }

fn items(_: windows_sys::Win32::Foundation::HWND) -> Option<Vec<Item>> {
    let app = APP.with_borrow(Weak::upgrade)?;
    let (ui, d) = (app.ui.try_borrow().ok()?, app.data.try_borrow().ok()?);
    let lay = ui.lay.as_ref()?;
    if ui.run { return Some(run_items(lay)); }
    let mut v = vec![Item::new(TOGGLE, Role::Button, t!("Показать или скрыть названия", "Show or hide the names", pt: "Mostrar ou ocultar os nomes",
        es: "Mostrar u ocultar los nombres", zh: "显示或隐藏名称", tw: "顯示或隱藏名稱"), rect(lay.nav_toggle))];
    v.extend(NAV.iter().zip(&lay.nav_items).enumerate()
        .map(|(i, (n, r))| Item::new(PAGE + i as i32, Role::Tab, n.2, rect(*r)).state(State::Selected(n.0 == ui.page))));
    v.push(Item::new(TITLE, Role::Heading, page_title(ui.page), rect(lay.title)));
    v.extend(lay.buttons.iter().enumerate().filter(|(_, b)| mouse::enabled(&ui, &d, b.1)).map(|(i, b)| {
        let name = if b.2.is_empty() { t!("Ещё", "More", pt: "Mais", es: "Más", zh: "更多", tw: "更多") } else { b.2 };
        Item::new(BUTTON + i as i32, Role::Button, name, rect(b.0))
    }));
    match ui.page {
        Page::Performance => performance(&ui, &d, lay, &mut v),
        Page::Insights => insights(&ui, &d, lay, &mut v),
        Page::Faults => fault_items(&ui, &d, lay, &mut v),
        Page::Settings => v.extend(lay.setting_cards.iter().enumerate().map(|(i, (r, id))| {
            let (name, help) = setting_text(*id);
            let it = Item::new(PART + i as i32, if *id == SettingId::Theme { Role::Text } else { Role::Switch }, name, rect(*r)).help(help);
            if *id == SettingId::Theme { it } else { it.state(State::On(setting_on(*id, &d))) }
        })),
        _ => table(&ui, lay, (ROW_H * app.scale).round(), &mut v),
    }
    if let Some((t, _)) = &ui.toast { v.push(Item::new(TOAST, Role::Text, t.as_str(), rect(lay.title))); }
    Some(v)
}

fn run_items(lay: &Lay) -> Vec<Item> {
    [
        (lay.run_ok, t!("ОК", "OK", pt: "OK", es: "Aceptar", zh: "确定", tw: "確定")),
        (lay.run_cancel, t!("Отмена", "Cancel", pt: "Cancelar", es: "Cancelar", zh: "取消", tw: "取消")),
        (lay.run_browse, t!("Обзор…", "Browse…", pt: "Procurar…", es: "Examinar…", zh: "浏览…", tw: "瀏覽…")),
    ].into_iter().enumerate().map(|(i, (r, name))| Item::new(RUN + i as i32, Role::Button, name, rect(r))).collect()
}

/// A row in one sentence: "CPU 3%, Memory 120 MB", without the empty cells and the name.
fn cells(row: &Row, cols: &[Col], shown: &[usize]) -> String {
    let said = shown.iter().filter(|&&c| c != 0).filter_map(|&c| {
        let text = row.cells.get(c).filter(|t| !t.is_empty())?;
        Some(format!("{} {text}", cols.get(c)?.title))
    });
    said.collect::<Vec<_>>().join(", ")
}

fn table(ui: &Ui, lay: &Lay, row_h: f64, v: &mut Vec<Item>) {
    let cols = columns(ui.page);
    let (by, down) = ui.sort_of(ui.page);
    v.extend(lay.cols.iter().enumerate().filter_map(|(i, &c)| {
        let r = RECT { left: *lay.col_x.get(i)?, right: *lay.col_x.get(i)? + *lay.col_w.get(i)?, top: lay.header.t, bottom: lay.header.b };
        let sorted = match (c == by, down) {
            (false, _) => "",
            (_, true) => t!("по убыванию", "descending", pt: "ordem decrescente", es: "descendente", zh: "降序", tw: "遞減"),
            _ => t!("по возрастанию", "ascending", pt: "ordem crescente", es: "ascendente", zh: "升序", tw: "遞增"),
        };
        Some(Item::new(HEAD + i as i32, Role::Button, cols.get(c)?.title, r).value(sorted))
    }));
    let a = lay.rows_area;
    v.extend(ui.rows.iter().enumerate().map(|(i, row)| {
        let top = a.t + (i as f64 * row_h - ui.scroll) as i32;
        let r = RECT { left: a.l, top, right: a.r, bottom: top + row_h as i32 };
        let on = ui.sel.as_ref() == Some(&row.key);
        let name = row.cells.first().map_or("", |s| s.as_str());
        if row.header { return Item::new(line_id(&row.key), Role::Heading, name, r); }
        Item::new(line_id(&row.key), Role::Line, name, r).value(cells(row, &cols, &lay.cols)).help(row.tip.as_str()).state(State::Selected(on)).focused(on)
    }));
}

fn performance(ui: &Ui, d: &Data, lay: &Lay, v: &mut Vec<Item>) {
    let all = perf_items_for(d, Some(ui.perf_sel));
    v.extend(all.iter().zip(&lay.perf_items).enumerate().map(|(i, (p, r))| {
        let value = [p.line1.as_str(), p.line2.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        Item::new(PART + i as i32, Role::Tab, p.title.as_str(), rect(*r)).value(value).state(State::Selected(p.kind == ui.perf_sel))
    }));
    if let Some(p) = all.iter().find(|p| p.kind == ui.perf_sel) {
        let m = lay.perf_main;
        v.push(Item::new(FACT, Role::Heading, p.big_title.as_str(), rect(R::new(m.l, m.t, m.r, m.t + 40.min(m.h())))).value(p.device.as_str()));
        v.extend(p.stats.iter().chain(&p.facts).enumerate().map(|(i, (k, x))| Item::new(FACT + 1 + i as i32, Role::Text, k.as_str(), rect(m)).value(x.as_str())));
    }
}

fn insights(ui: &Ui, d: &Data, lay: &Lay, v: &mut Vec<Item>) {
    let l = &lay.insights;
    v.extend(l.health.iter().enumerate().map(|(i, (r, m))| {
        Item::new(PART + i as i32, Role::Button, columns(Page::Processes)[metric_col(*m)].title, up(*r, ui.scroll)).value(agg_text(d, *m))
    }));
    v.extend(l.advice.iter().enumerate().map(|(i, (r, a))| {
        let (id, role) = if a.go.is_some() { (PART + 100, Role::Button) } else { (FACT, Role::Text) };
        Item::new(id + i as i32, role, a.text.as_str(), up(*r, ui.scroll))
    }));
    for (c, t) in l.tops.iter().enumerate() {
        v.push(Item::new(FACT + 100 + c as i32, Role::Heading, columns(Page::Processes)[metric_col(t.metric)].title, up(t.card, ui.scroll)));
        v.extend(t.rows.iter().enumerate()
            .map(|(i, (r, x))| Item::new(TOP + 100 * c as i32 + i as i32, Role::Line, x.name.as_str(), up(*r, ui.scroll)).value(x.text.as_str())));
    }
}

fn fault_items(ui: &Ui, d: &Data, lay: &Lay, v: &mut Vec<Item>) {
    let (all, l) = (d.faults.as_deref().unwrap_or_default(), &lay.faults);
    let Some((at, _)) = picked(all, ui.fault_sel.as_deref()) else { return };
    v.extend(all.iter().zip(&l.rows).enumerate().map(|(i, (f, r))| {
        Item::new(PART + i as i32, Role::Line, f.app.as_str(), up(*r, ui.scroll)).value(faults::story(f).what).state(State::Selected(i == at))
    }));
    let by = ui.fault_scroll;
    v.push(Item::new(PART - 1, Role::Button, copy_text(), up(l.copy, by)));
    if l.folder.w() > 0 { v.push(Item::new(PART - 2, Role::Button, folder_text(), up(l.folder, by))); }
    v.extend(l.blocks.iter().enumerate().map(|(i, b)| Item::new(FACT + i as i32, Role::Text, b.head, up(b.r, by)).value(b.text.as_str())));
    v.extend(l.facts.iter().enumerate().map(|(i, (r, k, x))| Item::new(FACT + 100 + i as i32, Role::Text, k.as_str(), up(*r, by)).value(x.as_str())));
}

unsafe fn act(h: windows_sys::Win32::Foundation::HWND, id: i32, ask: Ask) {
    let Some(app) = APP.with_borrow(Weak::upgrade) else { return };
    let h: HWND = h.cast();
    if id >= LINE {
        let row = LINES.with_borrow(|m| m.iter().find(|x| *x.1 == id).map(|x| x.0.clone()))
            .and_then(|k| { let ui = app.ui.borrow(); ui.rows.iter().position(|r| r.key == k && !r.header).map(|i| (i, ui.sel.as_ref() == Some(&k) && ui.rows[i].expandable, k)) });
        if let Some((i, open, key)) = row {
            // the first press selects, one more opens or closes its children, as a double click does
            if open && ask == Ask::Press { app.toggle_expand(&key) } else { app.select_row(i) }
            app.invalidate();
        }
        return;
    }
    if ask != Ask::Press || (FACT..TOP).contains(&id) { return; }
    let Some(r) = items(h.cast()).and_then(|v| v.into_iter().find(|i| i.id == id)).map(|i| i.rect) else { return };
    let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    app.on_lbutton_down(h, x, y);
    app.on_lbutton_up();
}

/// The keyboard may have gone to another row: the reader says it.
pub fn follow(app: &App, h: HWND) {
    thread_local! { static LAST: RefCell<Option<String>> = const { RefCell::new(None) }; }
    let Some(sel) = app.ui.try_borrow().ok().map(|u| u.sel.clone()) else { return };
    if LAST.with_borrow(|l| *l == sel) { return; }
    if let Some(k) = &sel { a11y::focus_moved(h.cast(), line_id(k)); }
    LAST.set(sel);
}

#[test]
fn a_row_is_one_sentence_and_keeps_its_id() {
    let cols = columns(Page::Processes);
    let mut cell = vec![String::new(); cols.len()];
    cell[0] = "a.exe".into();
    let at = cols.iter().position(|c| c.metric == Some(Metric::Cpu)).unwrap();
    cell[at] = "3%".into();
    let row = Row { cells: cell, ..Default::default() };
    assert_eq!(cells(&row, &cols, &(0..cols.len()).collect::<Vec<_>>()), format!("{} 3%", cols[at].title));
    let id = line_id("p:1");
    assert!(id != line_id("p:2") && id == line_id("p:1"));
}
