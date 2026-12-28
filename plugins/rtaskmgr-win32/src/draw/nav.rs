//! The side bar with the pages and the strip with the page's name, the search and its buttons.
use crate::{app::*, data::*, model::*, ui::*};
use super::{NAV_W, severity};

/// The side of a page's coloured tile in the side bar and beside the page's name.
const TILE: f64 = 24.0;
const TILE_TITLE: f64 = 30.0;

fn page_color(p: Page) -> Rgb {
    match p {
        Page::Processes => Rgb(10, 132, 255),
        Page::Performance => Rgb(52, 199, 89),
        Page::History => Rgb(94, 92, 230),
        Page::Startup => Rgb(255, 149, 0),
        Page::Users => Rgb(48, 176, 199),
        Page::Details => Rgb(100, 116, 139),
        Page::Services => Rgb(175, 82, 222),
        Page::Insights => Rgb(255, 69, 58),
        Page::Rules => Rgb(162, 132, 94),
        Page::Boost => Rgb(255, 45, 85),
        Page::Faults => Rgb(191, 64, 64),
        Page::Settings => Rgb(142, 142, 147),
    }
}

impl App {
    pub fn draw_nav(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        if !g.shown(lay.nav) {
            return;
        }
        g.fill(lay.nav, th.nav);
        if ui.hit == Hit::NavToggle {
            g.round(lay.nav_toggle.inset(g.px(6.0)), g.px(8.0), Some(th.hover), None);
        }
        g.glyph(lay.nav_toggle, '\u{E700}', th.text, false);
        let named = lay.nav.w() > g.px(NAV_W);
        for (i, r) in lay.nav_items.iter().enumerate() {
            let (page, icon, label) = NAV[i];
            let sel = page == ui.page;
            let pill = R::new(r.l + g.px(8.0), r.t + g.px(1.0), r.r - g.px(8.0), r.b - g.px(1.0));
            if sel || ui.hit == Hit::Nav(i) {
                g.round(pill, g.px(8.0), Some(if sel { th.sel } else { th.hover }), None);
            }
            let side = g.px(TILE);
            let (x, y) = (r.l + (g.px(NAV_W) - side) / 2, r.t + (r.h() - side) / 2);
            g.tile(R::new(x, y, x + side, y + side), icon, page_color(page));
            if named {
                g.text(R::new(r.l + g.px(NAV_W), r.t, pill.r - g.px(8.0), r.b), label, if sel { Font::Semibold } else { Font::Ui }, th.text);
            }
            if page == Page::Insights {
                self.draw_badge(g, d, pill, (x + side, y), named);
            }
        }
        g.vline(lay.nav.r - 1, lay.nav.t, lay.nav.b, th.border);
    }

    /// How many things ask for attention: a number at the end of the name, a dot on the tile when there is no name.
    fn draw_badge(&self, g: &G, d: &Data, pill: R, corner: (i32, i32), named: bool) {
        let (n, worst) = d.alerts();
        if n == 0 {
            return;
        }
        let color = severity(&g.th, worst).0;
        if named {
            let (h, text) = (g.px(18.0), n.to_string());
            let w = (g.text_w(&text, Font::Small) + g.px(10.0)).max(h);
            let r = R::new(pill.r - g.px(8.0) - w, pill.t + (pill.h() - h) / 2, pill.r - g.px(8.0), pill.t + (pill.h() - h) / 2 + h);
            g.round(r, h / 2, Some(color), None);
            g.text_center(r, &text, Font::Small, g.th.on(color));
        } else {
            let k = g.px(5.0);
            g.round(R::new(corner.0 - k, corner.1 - k, corner.0 + k, corner.1 + k), k, Some(color), Some(g.th.nav));
        }
    }

    pub fn draw_band(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        if !g.shown(lay.band) {
            return;
        }
        g.fill(lay.band, th.bg);
        let side = g.px(TILE_TITLE);
        let top = lay.band.t + (lay.band.h() - side) / 2;
        let icon = NAV.iter().find(|n| n.0 == ui.page).map_or('\u{E9D9}', |n| n.1);
        g.tile(R::new(lay.title.l, top, lay.title.l + side, top + side), icon, page_color(ui.page));
        g.text(R::new(lay.title.l + side + g.px(12.0), lay.title.t, lay.title.r, lay.title.b), page_title(ui.page), Font::Title, th.text);
        if ui.page_has_search() {
            g.round(lay.search, g.px(9.0), Some(th.panel), Some(th.border));
            g.glyph(R::new(lay.search.l + g.px(4.0), lay.search.t, lay.search.l + g.px(32.0), lay.search.b), '\u{E721}', th.dim, true);
        }
        for (r, btn, label, glyph) in &lay.buttons {
            let enabled = self.btn_enabled(ui, d, *btn);
            let hov = enabled && ui.hit == Hit::Button(*btn);
            // the one that ends something is red as soon as it can
            let tone = match btn {
                Btn::EndTask | Btn::RuleDelete if enabled => Some(th.bad),
                Btn::Efficiency if enabled => Some(Rgb(48, 209, 88)),
                _ => None,
            };
            let back = match tone {
                Some(c) if *btn != Btn::Efficiency => th.bg.lerp(c, if hov { 0.26 } else { 0.14 }),
                _ if hov => th.hover.lerp(th.text, 0.04),
                _ if enabled => th.panel,
                _ => th.bg,
            };
            if enabled {
                g.round(*r, g.px(9.0), Some(back), Some(tone.filter(|_| *btn != Btn::Efficiency).map_or(th.border, |c| back.lerp(c, 0.25))));
            }
            let c = if !enabled { th.dim.lerp(th.bg, 0.35) } else if *btn == Btn::Efficiency { th.text } else { tone.map_or(th.text, |c| c.readable_on(back, th.text)) };
            let icon_only = r.w() <= g.px(ICON_BTN_W);
            let gr = if icon_only { *r } else { R::new(r.l + g.px(8.0), r.t, r.l + g.px(30.0), r.b) };
            g.glyph(gr, *glyph, tone.filter(|_| *btn == Btn::Efficiency).unwrap_or(c), true);
            if !icon_only {
                g.text(R::new(r.l + g.px(32.0), r.t, r.r - g.px(8.0), r.b), label, Font::Ui, c);
            }
        }
        g.hline(lay.band.l, lay.band.r, lay.band.b - 1, th.border);
    }
}
