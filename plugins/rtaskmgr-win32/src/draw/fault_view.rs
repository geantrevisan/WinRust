//! The page "Crashes and hangs". Where its parts are: `app::FaultLay`.
use crate::{app::*, data::*, faults::{self, Blame, Fault}, ui::*};
use super::{draw_vbar, severity};

fn kind_look(k: FaultKind) -> (&'static str, Rgb, char) {
    match k {
        FaultKind::Crash => (t!("Сбой", "Crash", pt: "Falha", es: "Fallo", zh: "崩溃", tw: "當機"), Rgb(255, 59, 48), '\u{E783}'),
        FaultKind::Hang => (t!("Зависание", "Freeze", pt: "Travamento", es: "Bloqueo", zh: "卡死", tw: "凍結"), Rgb(255, 149, 0), '\u{E916}'),
        FaultKind::Leak => (t!("Утечка", "Leak", pt: "Vazamento", es: "Fuga", zh: "泄漏", tw: "洩漏"), Rgb(175, 82, 222), '\u{E9D9}'),
        FaultKind::System => (t!("Компьютер", "Computer", pt: "Computador", es: "Equipo", zh: "电脑", tw: "電腦"), Rgb(94, 92, 230), '\u{E7F8}'),
    }
}

/// The name of a program without what every one of them has.
fn name_of(f: &Fault) -> String {
    if f.app.is_empty() {
        return kind_look(FaultKind::System).0.into();
    }
    match f.app.to_lowercase().find(".exe") {
        Some(i) if i > 0 => format!("{}{}", &f.app[..i], &f.app[i + 4..]).replace('_', " · "),
        _ => f.app.clone(),
    }
}

/// The time on this computer's clock: only the hour when it was today.
fn when(utc: &str) -> String {
    let local = |t: &str| t.get(..16).and_then(crate::startup::local_time);
    let Some(at) = local(utc) else { return utc.into() };
    let (day, hour) = at.split_at(10);
    if local(&faults::utc_now()).is_some_and(|n| n.starts_with(day)) {
        return format!("{},{hour}", t!("Сегодня", "Today", pt: "Hoje", es: "Hoy", zh: "今天", tw: "今天"));
    }
    let p: Vec<&str> = day.split('-').collect();
    use winrust_common::Lang::*;
    match (p.as_slice(), lang!()) {
        ([y, m, d], Pt | Es | Fr) => format!("{d}/{m}/{y}{hour}"),
        ([y, m, d], Ru | Uk | De | Pl | Cs | Tr) => format!("{d}.{m}.{y}{hour}"),
        _ => at,
    }
}

impl App {
    pub fn draw_faults(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        let l = &lay.faults;
        let card = |r: R| g.round(r, g.px(12.0), Some(th.panel), Some(th.border));
        let all = d.faults.as_deref().unwrap_or_default();
        card(l.strip);
        self.draw_fault_strip(g, l.strip, all);
        if all.is_empty() {
            let body = R::new(l.list.l, l.list.t, l.detail.r, l.list.t + g.px(120.0));
            card(body);
            let text = if d.faults.is_none() {
                t!("Читаю журнал Windows…", "Reading the event log of Windows…", pt: "Lendo o registro do Windows…", es: "Leyendo el registro de Windows…", zh: "正在读取 Windows 事件日志…", tw: "正在讀取 Windows 事件記錄…")
            } else {
                t!("Ни сбоев, ни зависаний: в журнале Windows пусто.", "No crashes and no freezes: the event log of Windows has none.", pt: "Nenhuma falha e nenhum travamento registrado no Windows.", es: "Ningún fallo ni bloqueo registrado en Windows.", zh: "没有崩溃或卡死：Windows 事件日志中没有记录。", tw: "沒有當機或凍結：Windows 事件記錄中沒有紀錄。")
            };
            return g.text_center(body, text, Font::Ui, th.dim);
        }
        card(l.list);
        card(l.detail);
        let sel = picked(all, ui.fault_sel.as_deref()).map(|p| p.0);
        g.with_round_clip(l.list.inset(1), g.px(12.0), || {
            for (i, (r, f)) in l.rows.iter().zip(all).enumerate() {
                let r = R::new(r.l, r.t - ui.scroll as i32, r.r, r.b - ui.scroll as i32);
                if r.b > l.list.t && r.t < l.list.b {
                    self.draw_fault_row(g, d, r, f, sel == Some(i), ui.hit == Hit::Fault(i));
                }
            }
        });
        draw_vbar(g, l.list.inset(g.px(3.0)), l.list_height as f64, ui.scroll, false);
        if let Some(f) = sel.and_then(|i| all.get(i)) {
            g.with_round_clip(l.detail.inset(1), g.px(12.0), || self.draw_fault(g, ui, d, l, f));
        }
        draw_vbar(g, l.detail.inset(g.px(3.0)), l.detail_h as f64, ui.fault_scroll, false);
    }

    /// How many of each kind, and a bar for each of the last days.
    fn draw_fault_strip(&self, g: &G, r: R, all: &[Fault]) {
        let th = g.th;
        let cell = g.px(112.0).min(r.w() / 8);
        for (i, k) in FaultKind::ALL.into_iter().enumerate() {
            let color = kind_look(k).1;
            let label = match k {
                FaultKind::Crash => t!("Сбои", "Crashes", pt: "Falhas", es: "Fallos", zh: "崩溃", tw: "當機"),
                FaultKind::Hang => t!("Зависания", "Freezes", pt: "Travamentos", es: "Bloqueos", zh: "卡死", tw: "凍結"),
                FaultKind::Leak => t!("Утечки", "Leaks", pt: "Vazamentos", es: "Fugas", zh: "泄漏", tw: "洩漏"),
                FaultKind::System => kind_look(k).0,
            };
            let n: usize = all.iter().filter(|f| FaultKind::of(f) == k).map(|f| f.times.len()).sum();
            let x = r.l + g.px(18.0) + i as i32 * cell;
            g.text(R::new(x, r.t + g.px(18.0), x + cell - g.px(6.0), r.t + g.px(48.0)), &n.to_string(), Font::Huge, if n == 0 { th.dim } else { color.readable_on(th.panel, th.text) });
            g.text(R::new(x, r.t + g.px(54.0), x + cell - g.px(6.0), r.t + g.px(74.0)), label, Font::Small, th.dim);
        }
        let days = faults::per_day(all, &faults::utc_now(), DAYS);
        let area = R::new(r.l + g.px(30.0) + 4 * cell, r.t + g.px(14.0), r.r - g.px(18.0), r.b - g.px(28.0));
        let most = days.iter().copied().max().unwrap_or(0).max(3);
        let step = area.w() as f64 / DAYS as f64;
        for (i, &n) in days.iter().enumerate() {
            let x = area.l + (i as f64 * step) as i32;
            let w = (step as i32 - g.px(3.0)).max(2);
            let h = if n == 0 { g.px(3.0) } else { (area.h() * n as i32 / most as i32).max(g.px(6.0)) };
            g.round(R::new(x, area.b - h, x + w, area.b), g.px(2.0).min(h / 2), Some(if n == 0 { th.panel.lerp(th.text, 0.12) } else { th.accent }), None);
        }
        let below = R::new(area.l, area.b + g.px(4.0), area.r, r.b - g.px(6.0));
        g.text(below, &tf!("{DAYS} дней", "{DAYS} days", pt: "Últimos {DAYS} dias", es: "Últimos {DAYS} días", zh: "最近 {DAYS} 天", tw: "最近 {DAYS} 天"), Font::Small, th.dim);
        g.text_right(below, t!("Сегодня", "Today", pt: "Hoje", es: "Hoy", zh: "今天", tw: "今天"), Font::Small, th.dim);
    }

    fn fault_icon(&self, g: &G, d: &Data, f: &Fault, r: R) {
        let ico = if f.path.is_empty() { 0 } else { d.res.icon(&f.path) };
        if ico != 0 {
            return g.icon(ico, r.l, r.t, r.w());
        }
        let (_, color, glyph) = kind_look(FaultKind::of(f));
        g.tile(r, glyph, color);
    }

    fn draw_fault_row(&self, g: &G, d: &Data, r: R, f: &Fault, sel: bool, hot: bool) {
        let th = g.th;
        let back = if sel { th.sel } else if hot { th.hover } else { th.panel };
        if sel || hot {
            g.round(R::new(r.l, r.t + 1, r.r, r.b - 1), g.px(8.0), Some(back), None);
        }
        let side = g.px(24.0);
        self.fault_icon(g, d, f, R::new(r.l + g.px(10.0), r.t + (r.h() - side) / 2, r.l + g.px(10.0) + side, r.t + (r.h() + side) / 2));
        let (x, right) = (r.l + side + g.px(22.0), r.r - g.px(10.0));
        let mut name_r = right;
        if f.times.len() > 1 {
            let text = format!("{}×", f.times.len());
            let w = g.text_w(&text, Font::Small) + g.px(12.0);
            let c = R::new(right - w, r.t + g.px(10.0), right, r.t + g.px(28.0));
            g.round(c, c.h() / 2, Some(back.lerp(th.text, 0.12)), None);
            g.text_center(c, &text, Font::Small, th.text);
            name_r = c.l - g.px(6.0);
        }
        g.text(R::new(x, r.t + g.px(9.0), name_r, r.t + g.px(29.0)), &name_of(f), if sel { Font::Semibold } else { Font::Ui }, th.text);
        let (label, color, _) = kind_look(FaultKind::of(f));
        let (dot, y) = (g.px(4.0), r.t + g.px(39.0));
        g.round(R::new(x, y - dot, x + 2 * dot, y + dot), dot, Some(color), None);
        g.text(R::new(x + g.px(14.0), y - g.px(9.0), right, y + g.px(9.0)), &format!("{label} · {}", when(&f.utc)), Font::Small, th.dim.readable_on(back, th.text));
    }

    fn draw_fault(&self, g: &G, ui: &Ui, d: &Data, l: &FaultLay, f: &Fault) {
        let th = g.th;
        let dy = ui.fault_scroll as i32;
        let up = |r: R| R::new(r.l, r.t - dy, r.r, r.b - dy);
        let top = l.detail.t - dy;
        let (x, side) = (l.copy.l, g.px(32.0));
        self.fault_icon(g, d, f, R::new(x, top + g.px(16.0), x + side, top + g.px(16.0) + side));
        let right = l.facts_card.r;
        let tx = x + side + g.px(12.0);
        let mut line = when(&f.utc);
        if f.times.len() > 1 {
            line += " · ";
            line += &tf!("всего раз: {}", "{} times", pt: "{} vezes", es: "{} veces", zh: "共 {} 次", tw: "共 {} 次", f.times.len());
        }
        let Some(story) = &l.story else { return };
        // whose fault it is stands at the right of the name
        let (label, sev) = (faults::blame_text(story.blame), match story.blame { Blame::Code | Blame::Driver => 3, Blame::Unknown => 1, _ => 2 });
        let color = if sev == 1 { th.dim } else { severity(&th, sev).0 };
        let back = th.panel.lerp(color, 0.18);
        let w = g.text_w(label, Font::Small) + g.px(20.0);
        let chip = R::new(right - w, top + g.px(20.0), right, top + g.px(44.0));
        g.round(chip, chip.h() / 2, Some(back), None);
        g.text_center(chip, label, Font::Small, color.readable_on(back, th.text));
        g.text(R::new(tx, top + g.px(12.0), chip.l - g.px(10.0), top + g.px(36.0)), &name_of(f), Font::Big, th.text);
        g.text(R::new(tx, top + g.px(36.0), chip.l - g.px(10.0), top + g.px(54.0)), &line, Font::Small, th.dim);
        for (r, glyph, text, hit) in [(l.copy, '\u{E8C8}', copy_text(), Hit::FaultCopy), (l.folder, '\u{E8B7}', folder_text(), Hit::FaultFolder)] {
            if r.w() <= 0 {
                continue;
            }
            let r = up(r);
            g.round(r, g.px(9.0), Some(if ui.hit == hit { th.hover.lerp(th.text, 0.04) } else { th.panel.lerp(th.text, 0.06) }), Some(th.border));
            g.glyph(R::new(r.l + g.px(8.0), r.t, r.l + g.px(30.0), r.b), glyph, th.text, true);
            g.text(R::new(r.l + g.px(34.0), r.t, r.r, r.b), text, Font::Ui, th.text);
        }
        let inner = th.panel.lerp(th.text, 0.035);
        for b in &l.blocks {
            let r = up(b.r);
            g.round(r, g.px(10.0), Some(inner), None);
            g.text(R::new(r.l + g.px(14.0), r.t + g.px(10.0), r.r - g.px(14.0), r.t + g.px(30.0)), b.head, Font::Semibold, th.dim);
            g.text_wrapped(R::new(r.l + g.px(14.0), r.t + g.px(34.0), r.r - g.px(14.0), r.b), &b.text, Font::Ui, th.text);
        }
        g.round(up(l.facts_card), g.px(10.0), Some(inner), None);
        for (r, k, v) in &l.facts {
            let r = up(*r);
            g.text(R::new(r.l, r.t, r.l + g.px(90.0), r.t + g.px(16.0)), k, Font::Small, th.dim);
            g.text_wrapped(R::new(r.l + g.px(96.0), r.t, r.r, r.b), v, Font::Small, th.text);
        }
        for (r, s) in &l.stack {
            g.text_wrapped(up(*r), s, Font::Small, th.dim);
        }
    }
}
