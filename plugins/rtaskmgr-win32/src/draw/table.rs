use crate::{app::*, data::*, model::*, ui::*};
use super::{ROW_H, agg_text, agg_value, draw_vbar, level, severity};

fn has_icon(page: Page, row: &Row) -> bool {
    row.icon_path.is_some() || page == Page::Processes || (page == Page::Users && row.depth > 0)
}

/// Where the text of the first column starts, from the left edge of its cell: after the arrow of a group and the icon.
pub fn name_x(g: &G, page: Page, row: &Row) -> i32 {
    let arrow = if matches!(page, Page::Processes | Page::Users) { g.px(18.0) } else { 0 };
    let icon = if has_icon(page, row) { g.px(16.0) + g.px(8.0) } else { 0 };
    g.px(16.0) + row.depth as i32 * g.px(22.0) + arrow + icon
}

impl App {
    // ---------------- таблица ----------------
    pub fn draw_table(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        let page = ui.page;
        let cols = columns(page);
        let xs = &lay.col_x;
        let area = lay.rows_area;

        // шапка
        let sort = ui.sort_of(page);
        // the first column last and over the others: they slide under it (see `app::hscroll`)
        g.clip(R::new(lay.pin, lay.header.t, lay.header.r, lay.header.b));
        for (i, &n) in lay.cols.iter().enumerate().skip(1).chain(lay.cols.iter().enumerate().take(1)) {
            if i == 0 {
                g.unclip();
            }
            let c = &cols[n];
            let cell = R::new(xs[i], lay.header.t, if i == 0 { lay.pin } else { xs[i + 1] }, lay.header.b);
            if !g.shown(cell) {
                continue;
            }
            let sorted = sort.0 == n;
            g.fill(cell, th.bg);
            if ui.hit == Hit::Header(i) {
                g.round(R::new(cell.l + g.px(2.0), cell.t + g.px(3.0), cell.r - g.px(2.0), cell.b - g.px(4.0)), g.px(8.0), Some(th.hover), None);
            }
            let inner = R::new(cell.l + g.px(10.0) + if i == 0 { g.px(6.0) } else { 0 }, cell.t, cell.r - g.px(10.0), cell.b);
            // the name, with the arrow of the sorting beside it, and over it the load of the whole computer
            let mut name = inner;
            if let Some(m) = c.metric.filter(|_| page == Page::Processes) {
                let v = agg_value(d, m);
                g.text_right(R::new(inner.l - g.px(8.0), cell.t + g.px(7.0), inner.r, cell.t + g.px(31.0)), &agg_text(d, m), if m == Metric::Net { Font::Semibold } else { Font::Big }, th.text);
                g.meter(R::new(inner.l, cell.b - g.px(10.0), inner.r, cell.b - g.px(6.0)), v / 100.0, level(&th, v));
                name = R::new(inner.l, cell.t + g.px(31.0), inner.r, cell.t + g.px(49.0));
            } else if page == Page::Processes {
                name = R::new(inner.l, cell.t + g.px(31.0), inner.r, cell.t + g.px(49.0));
            }
            let tone = if sorted { th.accent.readable_on(th.bg, th.text) } else { th.dim };
            let font = if sorted { Font::Semibold } else { Font::Small };
            let arrow = if sorted { g.px(14.0) } else { 0 };
            let ch = if sort.1 { '\u{E70D}' } else { '\u{E70E}' };
            if c.align == Align::Right {
                g.text_right(name, c.title, font, tone);
                if sorted {
                    let x = (name.r - g.text_w(c.title, font) - g.px(4.0)).max(name.l + arrow);
                    g.glyph(R::new(x - arrow, name.t, x, name.b), ch, tone, true);
                }
            } else {
                g.text(R::new(name.l, name.t, name.r - arrow, name.b), c.title, font, tone);
                if sorted {
                    let x = (name.l + g.text_w(c.title, font) + g.px(4.0)).min(name.r - arrow);
                    g.glyph(R::new(x, name.t, x + arrow, name.b), ch, tone, true);
                }
            }
            if i > 0 {
                g.vline(cell.l, cell.t + g.px(12.0), cell.b - g.px(12.0), th.border);
            }
        }
        g.hline(lay.header.l, lay.header.r, lay.header.b - 1, th.border);
        // граница, под которой курсор (или которую тянут): тонкая линия акцентом
        g.unclip();
        if let Some(x) = match ui.hit { Hit::ColResize(i) => lay.border(i), _ => None } {
            g.vline(x - 1, lay.header.t, lay.header.b, th.accent);
        }
        // where the dragged column would land
        if let Some(x) = self.drop_line(ui, lay) {
            g.fill(R::new(x - g.px(2.0), lay.header.t, x + g.px(1.0), lay.header.b), th.accent);
        }

        // строки
        let row_h = g.px(ROW_H);
        // three times over the rows: what is behind the cells, the columns that slide, then the first column over them
        for (pass, i) in (0..3).flat_map(|p| looks::rows_shown(ui, area, row_h).map(move |i| (p, i))) {
            g.clip(match pass { 0 => area, 1 => R::new(lay.pin, area.t, area.r, area.b), _ => R::new(area.l, area.t, lay.pin, area.b) });
            let (row, y) = (&ui.rows[i], area.t + i as i32 * row_h - ui.scroll as i32);
            if !g.shown(R::new(area.l, y, area.r, y + row_h)) {
                continue;
            }
            if row.header && pass > 0 {
                continue;
            }
            if row.header {
                // a section heading: the name over the whole row, no cells
                g.fill(R::new(area.l, y, area.r, y + row_h), th.bg);
                g.text(R::new(xs[0] + g.px(16.0), y, area.r, y + row_h), row.cells.first().map_or("", String::as_str), Font::Semibold, th.dim);
                continue;
            }
            let selected = ui.sel.as_deref() == Some(row.key.as_str());
            let hovered = matches!(ui.hit, Hit::Row(j) | Hit::Chevron(j) if j == i);
            let base = if selected { th.sel } else if hovered { th.hover } else { th.bg };
            if pass == 0 {
                if base != th.bg {
                    g.round(R::new(area.l + g.px(6.0), y + 1, xs[lay.cols.len()].min(area.r) - g.px(6.0), y + row_h - 1), g.px(8.0), Some(base), None);
                }
                continue;
            }
            for (i, &ci) in lay.cols.iter().enumerate().filter(|x| (x.0 == 0) == (pass == 2)) {
                let c = &cols[ci];
                let cell = R::new(xs[i], y, if i == 0 { lay.pin } else { xs[i + 1] }, y + row_h);
                if !g.shown(cell) {
                    continue;
                }
                let mut tc = th.text;
                if let Some(Some((v, scale))) = row.heat.get(ci) {
                    if !busy(*v, *scale) {
                        tc = th.dim.readable_on(base, th.text);
                    } else {
                        g.round(R::new(cell.l + g.px(2.0), y + g.px(3.0), cell.r - g.px(2.0), y + row_h - g.px(3.0)), g.px(6.0), Some(heat(&th, base, *v, *scale)), None);
                    }
                }
                let text = row.cells.get(ci).map(String::as_str).unwrap_or("");
                let inner = R::new(cell.l + g.px(10.0), cell.t, cell.r - g.px(10.0), cell.b);
                if ci == 0 {
                    let mut x = cell.l + g.px(16.0) + row.depth as i32 * g.px(22.0);
                    if matches!(page, Page::Processes | Page::Users) {
                        if row.expandable {
                            g.glyph(R::new(x - g.px(4.0), y, x + g.px(14.0), y + row_h), if row.expanded { '\u{E70D}' } else { '\u{E76C}' }, th.dim, true);
                        }
                        x += g.px(18.0);
                    }
                    if has_icon(page, row) {
                        let sz = g.px(16.0);
                        let ico = row.icon_path.as_deref().map_or(0, |p| d.res.icon(p));
                        g.icon(if ico != 0 { ico } else { d.res.generic_icon }, x, y + (row_h - sz) / 2, sz);
                    }
                    g.text(R::new(cell.l + name_x(g, page, row), y, inner.r, y + row_h), text, Font::Ui, th.text);
                } else if page == Page::Processes && ci == cols.len() - 1 && row.sev > 0 {
                    let color = if row.sev == 1 { th.dim } else { severity(&th, row.sev).0 };
                    let back = base.lerp(color, 0.18);
                    let r = R::new(inner.l - g.px(4.0), y + g.px(4.0), (inner.l + g.text_w(text, Font::Small) + g.px(8.0)).min(cell.r - g.px(2.0)), y + row_h - g.px(4.0));
                    g.round(r, r.h() / 2, Some(back), None);
                    g.text(R::new(r.l + g.px(6.0), r.t, r.r - g.px(4.0), r.b), text, Font::Small, color.readable_on(back, th.text));
                } else if let Some(on) = crate::app::state_dot(d, page, row, ci) {
                    let (k, mid) = (g.px(4.0), y + row_h / 2);
                    g.round(R::new(inner.l, mid - k, inner.l + 2 * k, mid + k), k, Some(if on { severity(&th, 0).0 } else { th.dim.lerp(base, 0.45) }), None);
                    g.text(R::new(inner.l + 2 * k + g.px(8.0), y, inner.r, y + row_h), text, Font::Ui, if on { tc } else { th.dim.readable_on(base, th.text) });
                } else if c.align == Align::Right {
                    g.text_right(inner, text, Font::Ui, tc);
                } else {
                    g.text(inner, text, Font::Ui, tc);
                }
            }
        }
        g.unclip();

        if ui.rows.is_empty() {
            let ticks = if page == Page::Startup { u32::from(d.startup.is_some()) } else { d.ticks }; // it has a reading of its own
            let msg = empty_table_msg(page, ticks, &ui.search);
            g.text_center(R::new(area.l, area.t + g.px(30.0), area.r, area.t + g.px(70.0)), msg, Font::Ui, th.dim);
        }

        // полоса прокрутки
        draw_vbar(g, lay.vbar, ui.rows.len() as f64 * row_h as f64, ui.scroll, ui.drag.is_some() || ui.hit == Hit::VBar);
        crate::app::draw_bar(g, lay, ui.hscroll, ui.hdrag.is_some() || ui.hit == Hit::HBar);
    }

}

fn empty_table_msg(page: Page, ticks: u32, search: &str) -> &'static str {
    if !search.is_empty() {
        t!("Ничего не найдено", "Nothing found", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到任何内容", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Bir şey bulunamadı", tw: "找不到任何項目", ko: "검색 결과가 없습니다", uk: "Нічого не знайдено", ar: "لم يتم العثور على شيء", pl: "Nic nie znaleziono")
    } else if ticks == 0 && matches!(page, Page::Processes | Page::Users | Page::Details | Page::Services | Page::Startup) {
        t!("Загрузка…", "Loading…", ja: "読み込み中…", pt: "Carregando…", zh: "加载中…", cs: "Načítání…", es: "Cargando…", de: "Wird geladen…", fr: "Chargement…", tr: "Yükleniyor…", tw: "載入中…", ko: "불러오는 중…", uk: "Завантаження…", ar: "جارٍ التحميل…", pl: "Ładowanie…")
    } else {
        t!("Нет данных", "No data", ar: "لا توجد بيانات", ja: "データなし", pt: "Sem dados", zh: "无数据", es: "Sin datos", de: "Keine Daten", fr: "Aucune donnée", tr: "Veri yok", tw: "無資料", uk: "Немає даних", pl: "Brak danych")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_table_msg_shows_loading_only_before_first_tick_on_live_pages() {
        for page in [Page::Processes, Page::Users, Page::Details, Page::Services, Page::Startup] {
            assert_eq!(empty_table_msg(page, 0, ""), "Загрузка…");
            assert_eq!(empty_table_msg(page, 1, ""), "Нет данных");
            assert_eq!(empty_table_msg(page, 0, "abc"), "Ничего не найдено");
            assert_eq!(empty_table_msg(page, 1, "abc"), "Ничего не найдено");
        }
        for page in [Page::History, Page::Rules, Page::Boost] {
            assert_eq!(empty_table_msg(page, 0, ""), "Нет данных");
            assert_eq!(empty_table_msg(page, 1, ""), "Нет данных");
            assert_eq!(empty_table_msg(page, 0, "abc"), "Ничего не найдено");
        }
    }

    #[test]
    fn initial_frame_before_first_tick_builds_every_page_safely() {
        let d = Data::new(crate::store::Settings::default());
        assert_eq!(d.ticks, 0);
        let expanded = std::collections::HashSet::new();
        for page in [Page::Processes, Page::Users, Page::Details, Page::Services] {
            let ctx = BuildCtx { page, search: "", expanded: &expanded, sort: default_sort(page) };
            assert!(build_rows(&d, &ctx).is_empty(), "{page:?}");
        }
        let boost = BuildCtx { page: Page::Boost, search: "", expanded: &expanded, sort: default_sort(Page::Boost) };
        assert!(!build_rows(&d, &boost).is_empty());
        for page in [Page::Startup, Page::History, Page::Rules] {
            let ctx = BuildCtx { page, search: "", expanded: &expanded, sort: default_sort(page) };
            let _ = build_rows(&d, &ctx);
        }
        let items = crate::draw::perf_items(&d);
        assert!(items.len() >= 2);
        assert!(!d.hints().is_empty());
    }
}
