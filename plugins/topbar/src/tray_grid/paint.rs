//! Horizontal and vertical system status group painting on the shared tray grid.

use super::*;

/// The group on a horizontal bar: the label or symbol of each item, and a battery's percent beside it.
pub(crate) unsafe fn paint_system_h(dc: HDC, l: &Layout, hot: i32, top: i32, bot: i32, f_txt: HFONT, f_bold: HFONT) {
    paint_system(dc, l.sys, hot, |x, len| RECT { left: x, top, right: x + len, bottom: bot }, false, f_txt, f_bold);
}

/// The group on a side bar: the percent stands under its battery, and the connected devices have no room.
pub(crate) unsafe fn paint_system_v(dc: HDC, sys: (i32, i32), hot: i32, lft: i32, rgt: i32, f_small: HFONT, f_bold: HFONT) {
    paint_system(dc, sys, hot, |y, len| RECT { left: lft, top: y, right: rgt, bottom: y + len }, true, f_small, f_bold);
}

/// Every item except the language opens the same panel, so neighbours among them light up as one pill.
unsafe fn paint_system(dc: HDC, sys: (i32, i32), hot: i32, cell: impl Fn(i32, i32) -> RECT, upright: bool, f_pct: HFONT, f_bold: HFONT) {
    let g = metrics();
    let items = system_symbols_drawn();
    let (tg, pg) = (
        hv(SYS_GRP, matches!(hot, WIFI_I | VOL_I | BAT_I | DEV_I) || matches!(fly::open_kind(), Some(fly::Kind::Quick | fly::Kind::Volume | fly::Kind::Mixer | fly::Kind::Wifi))),
        press_t(WIFI_I).max(press_t(VOL_I)).max(press_t(BAT_I)),
    );
    if tg > 0.01 || pg > 0.0 {
        let places = system_symbols(); // where they belong: the pill stands still while an item is dragged over it
        for run in places.split(|s| s.0 == LANG).filter(|r| !r.is_empty()) {
            let after_lang = run[0].1 > 0;
            let from = sys.0 + run[0].1 + if after_lang { sc(2) } else { 0 };
            let last = run[run.len() - 1];
            let to = if Some(&last) == places.last() { sys.1 } else { sys.0 + last.1 + last.2 };
            fill(dc, cell(from, (to - from).max(0)), mix(mix(pal().bg, tray::hover::color(), tg), pal().accent, 0.5 * pg), sc(8));
        }
    }
    let themed = opt(Opt::SystemIcons) != 0;
    let side = glyph_px_for_dpi(display_scale(), g.icon);
    let middle = |r: RECT| ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let (slot, gap, pct_w) = (sc(g.slot), sc(g.gap), sc(g.pct));
    let percent = |at: i32, pct: i32, color: u32| {
        SelectObject(dc, f_pct);
        let (r, align) = if upright { (cell(at + slot, sc(VERT_BAT_PCT_H)), DT_CENTER) } else { (cell(at + slot + gap, pct_w), DT_LEFT) };
        ink_text(dc, &format!("{pct}%"), r, color, align);
    };
    for (key, at, len) in items {
        let r = cell(sys.0 + at, len);
        let (cx, cy) = middle(r);
        match key {
            LANG => {
                glow(dc, LANG, hot == LANG, r, pal().bg, pal().hover, sc(8));
                SelectObject(dc, f_bold);
                paint_language(dc, r, pal().text);
            }
            WIFI_I => {
                if !(themed && crate::status::themes::network(dc, cx, cy, side, pal().text)) {
                    let (glyph, color) = net_glyph(net());
                    ink_glyph(dc, glyph, r, color.unwrap_or(pal().text));
                }
            }
            VOL_I => {
                if !(themed && crate::status::themes::speaker(dc, cx, cy, side, pal().text)) {
                    let (vol, muted) = VOL.get();
                    ink_glyph(dc, vol_glyph(vol, muted), r, if muted { BAD } else { pal().text });
                }
            }
            BAT_I => {
                let (pct, ac) = BAT.get();
                let color = battery_color(pct, ac, SAVER.load(Relaxed), pal().text);
                let r = cell(sys.0 + at, slot);
                let (cx, cy) = middle(r);
                if !(themed && crate::status::themes::battery(dc, cx, cy, side, color)) {
                    ink_glyph(dc, bat_glyph(pct, ac), r, color);
                }
                if opt(Opt::NoBatteryPct) == 0 { percent(sys.0 + at, pct, pal().text); }
            }
            _ => {
                for (i, d) in crate::devbat::list().iter().enumerate() {
                    let x = sys.0 + at + i as i32 * sc(g.dev);
                    ink_glyph(dc, d.glyph, cell(x, slot), pal().text);
                    percent(x, d.pct as i32, if d.pct <= 15 { BAD } else { pal().text });
                }
            }
        }
    }
}
