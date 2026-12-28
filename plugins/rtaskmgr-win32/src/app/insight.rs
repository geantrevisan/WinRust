//! The page "What's slow": how loaded each part of the computer is, what deserves attention, and who uses the most.
//! Where everything is; the painting is in `draw::insights`.
use super::*;

/// The most rows in a list of the biggest users.
const TOP_ROWS: usize = 5;
const METERS: [Metric; 5] = [Metric::Cpu, Metric::Mem, Metric::Disk, Metric::Net, Metric::Gpu];

#[derive(Clone)]
pub struct TopRow {
    pub key: String,
    pub name: String,
    pub icon: Option<String>,
    pub text: String,
    /// Its part of what the first one uses.
    pub share: f64,
}

/// The processes that use the most of one thing.
#[derive(Clone)]
pub struct Top {
    pub card: R,
    pub metric: Metric,
    pub rows: Vec<(R, TopRow)>,
}

/// Before scrolling, in the window's pixels.
#[derive(Clone, Default)]
pub struct InsightLay {
    pub health: Vec<(R, Metric)>,
    pub advice: Vec<(R, Advice)>,
    pub tops: Vec<Top>,
    pub height: i32,
}

/// `n` boxes `h` high from the point `at` in rows across `w`, each `least` wide or more. With the lower edge of the last.
fn grid(at: (i32, i32), w: i32, n: usize, least: i32, gap: i32, h: i32) -> (Vec<R>, i32) {
    let fit = ((w + gap) / (least + gap)).clamp(1, n.max(1) as i32);
    // no lonely box on the last line when the boxes can share the lines better
    let cols = (1..=fit).rev().find(|c| n as i32 % c == 0 || n as i32 % c > c / 2).unwrap_or(fit);
    let bw = (w - gap * (cols - 1)) / cols;
    let boxes: Vec<R> = (0..n as i32).map(|i| {
        let (x, y) = (at.0 + (i % cols) * (bw + gap), at.1 + (i / cols) * (h + gap));
        R::new(x, y, if i % cols == cols - 1 { at.0 + w } else { x + bw }, y + h)
    }).collect();
    let bottom = boxes.last().map_or(at.1, |r| r.b);
    (boxes, bottom)
}

/// The column of the page "Processes" with this metric.
pub fn metric_col(m: Metric) -> usize {
    columns(Page::Processes).iter().position(|c| c.metric == Some(m)).unwrap_or(0)
}

fn top_rows(d: &Data, m: Metric) -> Vec<TopRow> {
    let col = metric_col(m);
    let closed = HashSet::new();
    let mut rows = build_rows(d, &BuildCtx { page: Page::Processes, search: "", expanded: &closed, sort: (col, true) });
    let of = |r: &Row| r.heat.get(col).copied().flatten().map_or(0.0, |h| h.0);
    rows.retain(|r| !r.header && of(r) > 0.0);
    rows.sort_by(|a, b| of(b).total_cmp(&of(a)));
    let most = rows.first().map_or(1.0, of);
    rows.into_iter().take(TOP_ROWS).map(|mut r| TopRow { share: of(&r) / most, text: r.cells.swap_remove(col), name: r.cells.swap_remove(0), icon: r.icon_path, key: r.key }).collect()
}

impl InsightLay {
    pub(super) fn new(g: &G, d: &Data, body: R) -> InsightLay {
        let (pad, gap) = (g.px(24.0), g.px(12.0));
        let w = (body.w() - 2 * pad).min(g.px(1180.0));
        let left = body.l + pad;
        let (boxes, bottom) = grid((left, body.t + g.px(20.0)), w, METERS.len(), g.px(150.0), gap, g.px(98.0));
        let health = boxes.into_iter().zip(METERS).collect();
        let mut y = bottom + g.px(18.0);
        let advice = d.hints().into_iter().map(|a| {
            let h = (g.wrap_h(&a.text, Font::Ui, w - g.px(100.0)) + g.px(24.0)).max(g.px(52.0));
            let r = R::new(left, y, left + w, y + h);
            y += h + g.px(8.0);
            (r, a)
        }).collect();
        y += g.px(10.0);
        let (row_h, head) = (g.px(32.0), g.px(46.0));
        let (boxes, bottom) = grid((left, y), w, 2, g.px(360.0), gap, head + row_h * TOP_ROWS as i32 + g.px(10.0));
        let tops = boxes.into_iter().zip([Metric::Cpu, Metric::Mem]).map(|(card, metric)| Top {
            card,
            metric,
            rows: top_rows(d, metric).into_iter().enumerate().map(|(i, t)| (R::new(card.l + g.px(8.0), card.t + head + i as i32 * row_h, card.r - g.px(8.0), card.t + head + (i as i32 + 1) * row_h), t)).collect(),
        }).collect();
        InsightLay { health, advice, tops, height: bottom + g.px(20.0) - body.t }
    }

    /// What is at this point, `y` already with the scrolling.
    pub(super) fn hit(&self, x: i32, y: i32) -> Hit {
        if let Some(i) = self.health.iter().position(|h| h.0.contains(x, y)) {
            return Hit::Health(i);
        }
        if let Some(i) = self.advice.iter().position(|a| a.1.go.is_some() && a.0.contains(x, y)) {
            return Hit::Advice(i);
        }
        self.tops.iter().enumerate().find_map(|(c, t)| Some(Hit::Top(c, t.rows.iter().position(|r| r.0.contains(x, y))?))).unwrap_or(Hit::None)
    }
}

impl App {
    /// A click on this page leads to where the thing can be looked at or changed.
    pub(super) fn on_insight(&self, hit: Hit) {
        let Some(lay) = self.ui.borrow().lay.as_ref().map(|l| l.insights.clone()) else { return };
        match hit {
            Hit::Health(i) => {
                let Some(m) = lay.health.get(i).map(|h| h.1) else { return };
                let kind = perf_kinds(&self.data.borrow()).into_iter().find(|k| matches!((m, k), (Metric::Cpu, PerfKind::Cpu) | (Metric::Mem, PerfKind::Mem)
                    | (Metric::Disk, PerfKind::Disk(_)) | (Metric::Net, PerfKind::Nic(_)) | (Metric::Gpu, PerfKind::Gpu(_))));
                self.go_page(Page::Performance);
                if let Some(k) = kind {
                    self.ui.borrow_mut().perf_sel = k;
                    self.data.borrow_mut().want_gpu_temp = matches!(k, PerfKind::Gpu(_));
                }
            }
            Hit::Advice(i) => match lay.advice.get(i).and_then(|a| a.1.go) {
                Some(Go::Page(p)) => self.go_page(p),
                Some(Go::Pid(pid)) => self.go_details(&[pid]),
                Some(Go::Column(c)) => {
                    self.ui.borrow_mut().sorts.insert(Page::Processes, (c, true));
                    self.go_page(Page::Processes);
                }
                None => {}
            },
            Hit::Top(c, r) => {
                let Some((metric, key)) = lay.tops.get(c).and_then(|t| Some((t.metric, t.rows.get(r)?.1.key.clone()))) else { return };
                self.ui.borrow_mut().sorts.insert(Page::Processes, (metric_col(metric), true));
                self.go_page(Page::Processes);
                let Some(t) = self.ui.borrow().rows.iter().position(|r| r.key == key) else { return };
                self.select_row(t);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_fill_the_width_and_leave_no_lonely_one() {
        let (r, bottom) = grid((10, 20), 800, 5, 150, 10, 90);
        assert_eq!((r.len(), r[0].l, r[4].r, bottom), (5, 10, 810, 110));
        // four would fit, but three and two look better than four and one
        let (r, bottom) = grid((0, 0), 640, 5, 150, 10, 90);
        assert_eq!((r[2].r, r[3].l, r[3].t, bottom), (640, 0, 100, 190));
        assert_eq!(grid((0, 0), 100, 2, 360, 10, 50).1, 110, "narrow: one under the other");
    }

    #[test]
    fn every_meter_has_its_column() {
        assert_eq!(METERS.map(metric_col), [2, 3, 4, 5, 6]);
    }
}
