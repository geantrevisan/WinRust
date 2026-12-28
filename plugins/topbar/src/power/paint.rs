use super::*;

pub(crate) const SEARCH_GLYPH: &str = "\u{E721}";

/// Draws the power buttons; `cell(start, len)` is the button's rectangle along the bar.
pub(crate) unsafe fn paint_power(dc: HDC, l: &Layout, hot: i32, f_glyph: HFONT, cell: impl Fn(i32, i32) -> RECT) {
    SelectObject(dc, f_glyph);
    // they stand among the tray icons and have their size, unless the user chose one
    let own = cell(0, sc(32));
    let size = if crate::paint::navigation_px(own).is_some() { mark_px(own) } else { mark_px(own).min(sc(crate::tray::tray_px())) };
    for (i, &k) in power_keys().iter().enumerate() {
        let rc = cell(l.power.0 + i as i32 * sc(32), sc(32));
        if style().glass() {
            // the Oxid bar is glass: a solid pill hides the blur, so use the same soft hover wash as the other dock buttons (#1074)
            let lit = hv(k, hot == k) * 0.1 + press_t(k) * 0.07;
            crate::mac::wash(dc, rc, lit, sc(8));
        } else {
            // No resting pill: every other bar button stays clear at rest, so translucent bars never show an opaque backdrop or dark AA corners (#2637).
            glow(dc, k, hot == k, rc, pal().bg, mix(pal().hover, pal().accent, 0.35), sc(8));
        }
        let glyph = match k { POW_R => "\u{E777}", POW_S => "\u{E7E8}", POW_H => hibernate_glyph(), _ => "\u{E765}" };
        if mac_dock() { text(dc, glyph, rc, icon_ink(), DT_CENTER); } else { symbol(dc, glyph, rc, icon_ink(), size); }
    }
    SelectObject(dc, f_glyph);
}

/// The tools in the Win7 dropdown, in order: the ones switched on in the settings (Search, Task View, Recycle Bin, gear).
pub(crate) fn tools_keys() -> Vec<i32> {
    let mut v = Vec::new();
    if opt(Opt::NoSearch) == 0 { v.push(SEARCH); }
    if opt(Opt::NoTaskView) == 0 { v.push(TASKVIEW); }
    if opt(Opt::RecycleBin) != 0 { v.push(TRASH); }
    if opt(Opt::NoGear) == 0 { v.push(GEAR); }
    v
}

/// The slots Search takes in the main bar's row: none while the menu bar shows it instead.
pub(crate) fn search_slots() -> usize {
    if menubar::instead(menubar::Part::Search) { 0 } else { search_slots_anywhere() }
}

/// The slots Search takes in a row of buttons: the wide field takes four (#228); Windows 7 has no wide field.
pub(crate) fn search_slots_anywhere() -> usize {
    match opt(Opt::NoSearch) {
        0 if opt(Opt::SearchPill) != 0 && !vert() && !win7() => 4,
        0 => 1,
        _ => 0,
    }
}

/// The `glyph` of a one-slot button in `cell`, over its highlight.
pub(crate) unsafe fn lead_icon(dc: HDC, glyph: &str, cell: RECT, hot: bool, f_glyph: HFONT) {
    symbol(dc, glyph, cell, if hot { icon_ink() } else { mix(pal().dim, icon_ink(), 0.7) }, mark_px(cell));
    SelectObject(dc, f_glyph);
}

/// `glyph` in the middle of `cell`, its ink filling a box `size` px wide: every system symbol comes out equally large.
unsafe fn symbol(dc: HDC, glyph: &str, cell: RECT, ink: u32, size: i32) {
    tray_grid::ink_glyph_in(dc, glyph, cell, ink, (size, size), size);
}

/// The wide search field in `rc`, over its highlight: the glass, then what is typed into Start or the field's name (#228).
pub(crate) unsafe fn search_field(dc: HDC, rc: RECT, f_glyph: HFONT) {
    let glass = RECT { right: rc.left + sc(36), ..rc };
    symbol(dc, SEARCH_GLYPH, glass, pal().dim, mark_px(glass) * 8 / 9);
    SelectObject(dc, bar_fonts()[0]);
    let at = RECT { left: rc.left + sc(38), right: rc.right - sc(8), ..rc };
    match fly::typed().filter(|q| !q.is_empty()) {
        Some(q) => text(dc, &pill_text(&q), at, pal().text, DT_LEFT),
        None => text(dc, t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisar", zh: "搜索", es: "Buscar", de: "Suche", fr: "Recherche", tr: "Ara", tw: "搜尋", ko: "검색", uk: "Пошук", pl: "Szukaj"), at, pal().dim, DT_LEFT),
    }
    SelectObject(dc, f_glyph);
}

/// The gear, Search, Task View and Recycle Bin, but for the one the pointer holds (`paint_held`); `cell(start, len)` is a
/// button's rectangle along the bar.
pub(crate) unsafe fn paint_lead(dc: HDC, l: &Layout, hot: i32, f_glyph: HFONT, cell: impl Fn(i32, i32) -> RECT) {
    if let Some(at) = l.lead_pos(TOOLS) {
        // Windows 7 tools dropdown: one chevron next to Start, turned over while its strip is open.
        let rc = cell(at, l.bw);
        let open = fly::is_open(fly::Kind::Tools);
        glow(dc, TOOLS, hot == TOOLS || open, rc, mix(pal().bg, pal().hover, 0.5), pal().hover, sc(8));
        let turn = hv(900_001, open);
        let deg = if at_top() { 180.0 } else { 0.0 } + 180.0 * turn;
        let ink = mix(mix(pal().dim, icon_ink(), 0.6), pal().accent, turn);
        chevron(dc, (rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2, icon_sc(5), deg, ink);
        SelectObject(dc, f_glyph);
    }
    for (k, glyph) in LEAD {
        let Some(target) = l.lead_pos(k) else { continue };
        let (at, held) = drawn_at(l, k, target);
        if held {
            free_slot(dc, cell(target, lead_len(l, k)), false);
        } else {
            lead_button(dc, l, k, glyph, at, hot == k, f_glyph, &cell);
        }
    }
}

const LEAD: [(i32, &str); 4] = [(GEAR, "\u{E713}"), (SEARCH, SEARCH_GLYPH), (TASKVIEW, "\u{E7C4}"), (TRASH, "\u{E74D}")];

/// A lead button's length: the wide search field takes several slots.
fn lead_len(l: &Layout, key: i32) -> i32 {
    lead_keys().iter().filter(|&&k| k == key).count() as i32 * (l.bw + l.gap) - l.gap
}

#[allow(clippy::too_many_arguments)]
unsafe fn lead_button(dc: HDC, l: &Layout, k: i32, glyph: &str, at: i32, hot: bool, f_glyph: HFONT, cell: &impl Fn(i32, i32) -> RECT) {
    let len = lead_len(l, k);
    let rc = cell(at, len);
    if len > l.bw {
        glow(dc, k, hot, rc, mix(pal().bg, pal().hover, 0.7), pal().hover, sc(16));
        search_field(dc, rc, f_glyph);
    } else {
        glow(dc, k, hot, rc, pal().bg, pal().hover, sc(8));
        lead_icon(dc, glyph, rc, hot, f_glyph);
    }
}

/// The system item under the pointer that holds it, over everything else in the row.
pub(crate) unsafe fn paint_held(dc: HDC, l: &Layout, f_glyph: HFONT, cell: impl Fn(i32, i32) -> RECT) {
    for (k, glyph) in LEAD {
        let Some(target) = l.lead_pos(k) else { continue };
        let (at, held) = drawn_at(l, k, target);
        if !held { continue; }
        lifted(dc, cell(at, lead_len(l, k)));
        lead_button(dc, l, k, glyph, at, true, f_glyph, &cell);
    }
}

/// The slot a held button would drop into; in the accent colour when the drop pins it.
pub(crate) unsafe fn free_slot(dc: HDC, r: RECT, pins: bool) {
    fill(dc, r, if pins { mix(pal().bg, pal().accent, 0.32) } else { mix(pal().bg, pal().text, 0.07) }, bar_btn_rad());
}

/// The rim of a button lifted off the bar.
pub(crate) unsafe fn lifted(dc: HDC, r: RECT) {
    let d = sc(1).max(1);
    fill(dc, RECT { left: r.left - d, top: r.top - d, right: r.right + d, bottom: r.bottom + d }, mix(pal().hover, pal().text, 0.22), bar_btn_rad() + d);
}
