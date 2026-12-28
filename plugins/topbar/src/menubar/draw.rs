//! The menu bar's picture.

use super::*;
use super::skin::Skin;
use crate::paint::see;

thread_local! {
    static FONTS: RefCell<(u64, HashMap<(i32, i32), HFONT>)> = RefCell::default(); // by size and weight, for a scale and a face
}

/// The bar's own text sizes: the dock's grow with the dock, this strip's do not.
pub(super) unsafe fn font(px: i32, weight: i32) -> HFONT {
    let key = key_of((ui_face(), sc(100)));
    FONTS.with_borrow_mut(|(k, all)| {
        if *k != key || all.len() > 24 {
            for (_, f) in all.drain() { DeleteObject(f); }
            *k = key;
        }
        *all.entry((px, weight)).or_insert_with(|| CreateFontW(-sc(px), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr()))
    })
}

pub(super) unsafe fn paint(h: HWND, to: HDC) {
    let mut cr: RECT = zeroed();
    GetClientRect(h, &mut cr);
    let (w, tall) = (cr.right, cr.bottom);
    if w <= 0 || tall <= 0 { return; }
    let (content, hot, open) = ST.with_borrow(|s| (s.content.clone(), s.hot, wnd::open_part().or(meters::panel::shown().map(Part::Meter))));
    let (skin, a) = (Skin::now(), skin::alpha());
    let mut spans = Vec::new();
    if a == 255 {
        if see::forget(h) { crate::paint::layer(h, false); }
        let dc = CreateCompatibleDC(to);
        let bmp = CreateCompatibleBitmap(to, w, tall);
        let old = SelectObject(dc, bmp);
        spans = picture(dc, cr, &content, hot, open, &skin);
        BitBlt(to, 0, 0, w, tall, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
    } else {
        see::show(h, w, tall, |dc, px| spans = clear(dc, px, cr, &content, hot, open, &skin, a));
    }
    ST.with_borrow_mut(|s| s.spans = spans);
}

/// `picture` with an alpha for every pixel of `dc`, `px`; the background's is `a`.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn clear(dc: HDC, px: &mut [u32], cr: RECT, c: &Content, hot: Option<Part>, open: Option<Part>, skin: &Skin, a: u8) -> Vec<(Part, (i32, i32))> {
    picture(dc, cr, c, hot, open, &skin.over(rgb(255, 255, 255)));
    GdiFlush();
    let white = px.to_vec();
    let spans = picture(dc, cr, c, hot, open, &skin.over(rgb(0, 0, 0)));
    GdiFlush();
    let bg = see::dib(skin.on);
    for (p, w) in px.iter_mut().zip(white) { *p = see::matte(*p, w, bg, a); }
    spans
}

/// Paints `c` into `cr` and tells where each part stands.
pub(super) unsafe fn picture(dc: HDC, cr: RECT, c: &Content, hot: Option<Part>, open: Option<Part>, skin: &Skin) -> Vec<(Part, (i32, i32))> {
    let (plain, bold) = (font(13, 400), font(13, 600));
    let before = SelectObject(dc, plain);
    SetBkMode(dc, TRANSPARENT as i32);
    fill(dc, cr, skin.on, 0);
    if let Some(line) = skin.line { fill(dc, RECT { top: cr.bottom - 1, ..cr }, line, 0); }
    winrust_common::dwrite::begin_text_frame(dc, cr.right, cr.bottom);
    let wide_as = |s: &str, f: HFONT| {
        SelectObject(dc, f);
        winrust_common::dwrite::measure_text(dc, s, 0, DT_SINGLELINE | DT_NOPREFIX).0 + sc(20)
    };
    let window = t!("Окно", "Window", pt: "Janela", es: "Ventana", zh: "窗口", tw: "視窗");
    let go = t!("Переход", "Go", pt: "Ir", es: "Ir", zh: "前往", tw: "前往");
    let mut left = vec![(Part::Logo, sc(38)), (Part::App, wide_as(&c.name, bold).min(sc(260)))];
    if c.app == 0 {
        left.push((Part::Go, wide_as(go, plain)));
    } else {
        left.extend(c.menus.iter().enumerate().map(|(i, m)| (Part::Menu(i), wide_as(&m.text, plain))));
        left.push((Part::Window, wide_as(window, plain)));
    }
    let right: Vec<(Part, i32)> = c.status.iter().map(|(p, s)| (*p, match p {
        Part::Clock => wide_as(s, plain),
        Part::Meter(m) => meters::strip::width(dc, *m, cr.bottom),
        _ => sc(30),
    })).collect();
    let spans = model::place(cr.right, sc(6), &left, &right);
    for &(part, (from, to)) in &spans {
        let r = RECT { left: from, top: 0, right: to, bottom: cr.bottom - i32::from(skin.line.is_some()) };
        let lit = open == Some(part);
        if lit || hot == Some(part) {
            fill(dc, RECT { top: sc(3), bottom: cr.bottom - sc(4), ..r }, if lit { skin.active } else { skin.hover }, sc(10));
        }
        SelectObject(dc, if part == Part::App { bold } else { plain });
        match part {
            Part::Logo => mark(dc, r, skin.text),
            Part::App => text(dc, &c.name, RECT { left: from + sc(9), right: to - sc(8), ..r }, skin.text, DT_LEFT),
            Part::Menu(i) => if let Some(m) = c.menus.get(i) { text(dc, &m.text, r, skin.text, DT_CENTER) },
            Part::Go => text(dc, go, r, skin.text, DT_CENTER),
            Part::Window => text(dc, window, r, skin.text, DT_CENTER),
            _ => {
                let s = c.status.iter().find(|s| s.0 == part).map_or("", |s| s.1.as_str());
                if let Part::Meter(m) = part {
                    meters::strip::paint(dc, m, s, c.trails.iter().find(|t| t.0 == m).map_or(&[], |t| t.1.as_slice()), r, skin);
                } else if part == Part::Clock { text(dc, s, r, skin.text, DT_CENTER) } else { tray_grid::ink_glyph(dc, s, r, skin.text); }
            }
        }
    }
    winrust_common::dwrite::finish_text_frame();
    SelectObject(dc, before);
    spans
}

/// Four small panes in the text's colour: the bar's Start logo is sized for a button twice as tall.
unsafe fn mark(dc: HDC, r: RECT, color: u32) {
    let (pane, gap) = (sc(6), sc(2).max(1));
    let (x, y) = ((r.left + r.right - 2 * pane - gap) / 2, (r.top + r.bottom - 2 * pane - gap) / 2);
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (left, top) = (x + dx * (pane + gap), y + dy * (pane + gap));
        fill(dc, RECT { left, top, right: left + pane, bottom: top + pane }, color, sc(2));
    }
}
