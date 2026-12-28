//! The page "What's slow". Where its cards are: `app::InsightLay`.
use crate::{app::*, data::*, model::*, ui::*};
use super::{agg_text, agg_value, draw_vbar, level, series_color, severity};

/// The glyph and the colour index of a part of the computer, as on the page "Performance".
fn part(m: Metric) -> (char, usize) {
    match m {
        Metric::Cpu => ('\u{E950}', 0),
        Metric::Mem => ('\u{E964}', 1),
        Metric::Disk => ('\u{EDA2}', 2),
        Metric::Net => ('\u{E968}', 3),
        Metric::Gpu => ('\u{E7F4}', 4),
    }
}

fn title(m: Metric) -> &'static str {
    columns(Page::Processes)[metric_col(m)].title
}

impl App {
    pub fn draw_insights(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        let dy = ui.scroll as i32;
        let up = |r: R| R::new(r.l, r.t - dy, r.r, r.b - dy);
        let card = |r: R, hot: bool| g.round(r, g.px(12.0), Some(if hot { th.panel.lerp(th.text, 0.05) } else { th.panel }), Some(th.border));
        g.clip(lay.body);
        for (i, (r, m)) in lay.insights.health.iter().enumerate() {
            let r = up(*r);
            card(r, ui.hit == Hit::Health(i));
            let (glyph, color) = part(*m);
            let side = g.px(24.0);
            let (l, t, right) = (r.l + g.px(14.0), r.t + g.px(12.0), r.r - g.px(14.0));
            g.tile(R::new(l, t, l + side, t + side), glyph, series_color(color, th.dark));
            g.text(R::new(l + side + g.px(10.0), t, right, t + side), title(*m), Font::Ui, th.dim);
            g.text(R::new(l, t + g.px(28.0), right, t + g.px(58.0)), &agg_text(d, *m), Font::Big, th.text);
            let v = agg_value(d, *m);
            g.meter(R::new(l, r.b - g.px(18.0), right, r.b - g.px(12.0)), v / 100.0, level(&th, v));
        }
        for (i, (r, a)) in lay.insights.advice.iter().enumerate() {
            let r = up(*r);
            card(r, ui.hit == Hit::Advice(i));
            let (color, glyph) = severity(&th, a.sev);
            let side = g.px(28.0);
            let (l, t) = (r.l + g.px(14.0), r.t + (r.h() - side) / 2);
            g.tile(R::new(l, t, l + side, t + side), glyph, color);
            let h = g.wrap_h(&a.text, Font::Ui, r.w() - g.px(100.0));
            let top = r.t + (r.h() - h) / 2;
            g.text_wrapped(R::new(l + side + g.px(14.0), top, r.r - g.px(44.0), top + h), &a.text, Font::Ui, th.text);
            if a.go.is_some() {
                g.glyph(R::new(r.r - g.px(40.0), r.t, r.r - g.px(12.0), r.b), '\u{E76C}', th.dim, true);
            }
        }
        for (c, top) in lay.insights.tops.iter().enumerate() {
            let r = up(top.card);
            card(r, false);
            let (glyph, color) = part(top.metric);
            let (l, t, side) = (r.l + g.px(14.0), r.t + g.px(12.0), g.px(24.0));
            let color = series_color(color, th.dark);
            g.tile(R::new(l, t, l + side, t + side), glyph, color);
            g.text(R::new(l + side + g.px(10.0), t, r.r - g.px(14.0), t + side), title(top.metric), Font::Semibold, th.text);
            for (i, (rr, row)) in top.rows.iter().enumerate() {
                let rr = up(*rr);
                if ui.hit == Hit::Top(c, i) {
                    g.round(rr, g.px(8.0), Some(th.hover), None);
                }
                let (sz, x) = (g.px(16.0), rr.l + g.px(8.0));
                let ico = row.icon.as_deref().map_or(0, |p| d.res.icon(p));
                g.icon(if ico != 0 { ico } else { d.res.generic_icon }, x, rr.t + (rr.h() - sz) / 2, sz);
                let value_l = rr.r - g.px(88.0);
                let bar_l = value_l - (rr.w() / 4).min(g.px(140.0));
                g.text(R::new(x + sz + g.px(10.0), rr.t, bar_l - g.px(12.0), rr.b), &row.name, Font::Ui, th.text);
                let mid = rr.t + rr.h() / 2;
                g.meter(R::new(bar_l, mid - g.px(2.5), value_l, mid + g.px(2.5)), row.share, color);
                g.text_right(R::new(value_l, rr.t, rr.r - g.px(8.0), rr.b), &row.text, Font::Ui, th.text);
            }
        }
        g.unclip();
        draw_vbar(g, lay.body, lay.insights.height as f64, ui.scroll, false);
    }
}
