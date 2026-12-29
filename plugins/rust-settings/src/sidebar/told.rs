//! The side list for a screen reader (see reader.rs).

use super::*;
use winrust_common::a11y::{Item, Role, State as St};

/// The logo, the search, the pages (with their group read before the first of them) and the user; `ids` in that order, with
/// the small-window button after the logo and the pages counted from the last.
pub(in crate::sidebar) fn build(a: &App, ch: i32, [logo, mini, search, user, nav]: [i32; 5], small: bool) -> Vec<Item> {
    let p = |v: i32| v * a.dpi / 96;
    let (lg, mn) = header(a.dpi, small);
    let mut v = vec![Item::new(logo, Role::Button, t!("Обзор системы", "System overview", pt: "Visão geral do sistema", zh: "系统概览", es: "Resumen del sistema", tw: "系統概覽"), lg)];
    if let Some(r) = mn {
        v.push(Item::new(mini, Role::Button, t!("Маленькое окно", "Small window", pt: "Janela pequena", zh: "小窗口", es: "Ventana pequeña", tw: "小視窗"), r));
    }
    v.push(Item::new(search, Role::Button, search_placeholder_for(winrust_common::lang()), search_pill(a.dpi)));
    let list = entries(&a.pages, &a.nav_query);
    let tops = entry_tops(&list);
    let scroll = p(a.nav_scroll.clamp(0, max_scroll(&list, ch * 96 / a.dpi.max(1))));
    for (i, e) in list.iter().enumerate() {
        let r = RECT { left: p(16), top: p(nav_top() + tops[i]) - scroll, right: p(SIDE - 16), bottom: p(nav_top() + tops[i + 1]) - scroll };
        v.push(match e {
            Entry::Group(g) => Item::new(nav + i as i32, Role::Heading, g.title(), r),
            Entry::Item(h) => Item::new(nav + i as i32, Role::Line, line_text(h, &list, &a.pages), r)
                .state(St::Selected(!a.home && h.page == a.page && h.name.is_empty()))
                .focused(a.nav_hover == Some(Nav::Item(i)) && !a.nav_query.is_empty()),
        });
    }
    v.push(Item::new(user, Role::Button, user_name(), user_pill(ch, a.dpi)));
    v
}

pub(crate) fn told(a: &App, ch: i32, ids: [i32; 5]) -> Vec<Item> { build(a, ch, ids, mini::button_visible()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_told_once_and_the_open_one_is_selected() {
        let pages = ["A", "B", "C"].map(|t| Page { title: t.into(), rows: vec![] }).into();
        let a = App { pages, page: 1, dpi: 96, ..App::default() };
        let v = build(&a, 900, [1, 2, 3, 4, 100], false);
        let lines: Vec<_> = v.iter().filter(|i| i.role == Role::Line).map(|i| (i.name.as_str(), i.state)).collect();
        assert!(lines.contains(&("B", St::Selected(true))) && lines.contains(&("A", St::Selected(false))), "{lines:?}");
        let mut ids: Vec<i32> = v.iter().map(|i| i.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), v.len());
    }
}
