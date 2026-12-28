//! A meter on the strip, as the user wants it (`winrust_common::meter_look`): its name, a graph of one of five kinds, the number.

use super::*;
use crate::menubar::draw::font;
use crate::menubar::skin::Skin;
use windows_sys::Win32::Graphics::GdiPlus::*;
use winrust_common::meter_look::{self, AUTO, Field, Looks};

const BAR: i32 = 2;
const SPACE: i32 = 6; // between the name, the graph and the number

thread_local! { static LOOKS: RefCell<Option<Looks>> = const { RefCell::new(None) }; }

pub(crate) fn looks() -> Looks {
    LOOKS.with_borrow_mut(|l| l.get_or_insert_with(|| {
        Looks::parse(&std::fs::read_to_string(options::appdata_file(meter_look::FILE)).unwrap_or_default())
    }).clone())
}

pub(crate) fn save(l: Looks) {
    let file = options::appdata_file(meter_look::FILE);
    let _ = if l.is_default() { std::fs::remove_file(file) } else { std::fs::write(file, l.text()) };
    LOOKS.set(Some(l));
}

/// `--preview menubar`: these looks, and no file.
pub(crate) fn pretend(l: Looks) {
    LOOKS.set(Some(l));
}

pub(crate) fn reload() {
    LOOKS.set(None);
}

fn get(m: Meter, f: Field) -> u32 {
    LOOKS.with_borrow(|l| l.as_ref().map(|l| l.get(Some(m as usize), f))).unwrap_or_else(|| looks().get(Some(m as usize), f))
}

/// How many readings the graph shows; none without one.
pub(crate) fn readings(m: Meter) -> usize {
    if get(m, Field::Show) == 0 { return 0; }
    match get(m, Field::Kind) {
        3 | 4 => 1,
        _ => (get(m, Field::Width) as i32 / BAR) as usize,
    }
}

unsafe fn text_font(m: Meter) -> HFONT {
    font(13 * get(m, Field::Text) as i32 / 100, if get(m, Field::Bold) != 0 { 600 } else { 400 })
}

fn graph_size(m: Meter, strip: i32) -> (i32, i32) {
    let tall = (strip * get(m, Field::Height) as i32 / 100).max(sc(6));
    let wide = sc(get(m, Field::Width) as i32);
    (match get(m, Field::Kind) { 3 => tall, 4 => (wide / 4).max(sc(4)), _ => wide }, tall)
}

/// Its parts: the name's width, the graph's, the number's; 0 for one that is not there.
unsafe fn parts(dc: HDC, m: Meter, strip: i32) -> [i32; 3] {
    let before = SelectObject(dc, text_font(m));
    let wide = |s: &str| if s.is_empty() { 0 } else { winrust_common::dwrite::measure_text(dc, s, 0, DT_SINGLELINE | DT_NOPREFIX).0 + 1 };
    let show = get(m, Field::Show);
    let all = [
        if get(m, Field::Tag) != 0 { wide(tag(m)) } else { 0 },
        if show == 0 { 0 } else { graph_size(m, strip).0 },
        if show == 1 { 0 } else { wide(widest(m)) },
    ];
    SelectObject(dc, before);
    all
}

pub(crate) unsafe fn width(dc: HDC, m: Meter, strip: i32) -> i32 {
    let there: Vec<i32> = parts(dc, m, strip).into_iter().filter(|&w| w > 0).collect();
    there.iter().sum::<i32>() + sc(SPACE) * (there.len() as i32 - 1).max(0) + 2 * sc(get(m, Field::Gap) as i32)
}

/// The load that turns a meter amber, and red.
fn alarm(m: Meter, level: u8) -> Option<u32> {
    if m == Meter::Traffic || get(m, Field::Alarm) == 0 { return None; }
    match level { 90.. => Some(BAD), 75.. => Some(WARN), _ => None }
}

pub(crate) unsafe fn paint(dc: HDC, m: Meter, value: &str, heights: &[u8], r: RECT, skin: &Skin) {
    let [name, graph, number] = parts(dc, m, r.bottom - r.top);
    let level = value.trim_end_matches('%').parse::<u8>().unwrap_or(0);
    let picked = |f: Field, own: u32| match get(m, f) { AUTO => own, c => c };
    let ink = alarm(m, level).filter(|_| graph == 0).unwrap_or(picked(Field::Ink, skin.text));
    let before = SelectObject(dc, text_font(m));
    let mut x = r.left + sc(get(m, Field::Gap) as i32);
    if name > 0 {
        text(dc, tag(m), RECT { left: x, right: x + name, ..r }, if get(m, Field::Ink) == AUTO { skin.dim } else { ink }, DT_LEFT);
        x += name + sc(SPACE);
    }
    if graph > 0 {
        let (_, tall) = graph_size(m, r.bottom - r.top);
        let top = (r.top + r.bottom - tall) / 2;
        let area = RECT { left: x, top, right: x + graph, bottom: top + tall };
        draw(dc, get(m, Field::Kind), heights, area, alarm(m, level).unwrap_or(picked(Field::Color, skin.accent)), skin.track);
        x += graph + sc(SPACE);
    }
    if number > 0 { text(dc, value, RECT { left: x, right: x + number, ..r }, ink, DT_RIGHT); }
    SelectObject(dc, before);
}

unsafe fn draw(dc: HDC, kind: u32, heights: &[u8], r: RECT, color: u32, track: u32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let last = heights.last().copied().unwrap_or(0) as i32;
    match kind {
        3 => ring(dc, r, last, color, track),
        4 => {
            fill(dc, r, track, w.min(sc(4)));
            let tall = (h * last / 100).max(sc(2));
            fill(dc, RECT { top: r.bottom - tall, ..r }, color, w.min(sc(4)));
        }
        0 => {
            fill(dc, r, track, 0);
            let bars = w / sc(BAR).max(1);
            for (i, &v) in heights.iter().rev().take(bars as usize).enumerate() {
                let right = r.right - i as i32 * sc(BAR);
                fill(dc, RECT { left: (right - sc(BAR)).max(r.left), right, top: r.bottom - (h * v as i32 / 100).max(1), bottom: r.bottom }, color, 0);
            }
        }
        _ => curve(dc, r, heights, color, kind == 2),
    }
}

fn argb(c: u32, a: u32) -> u32 {
    a << 24 | crate::paint::see::dib(c)
}

unsafe fn smooth(dc: HDC, f: impl FnOnce(*mut GpGraphics)) {
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() { return; }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    f(g);
    GdipDeleteGraphics(g);
}

unsafe fn pen(g: *mut GpGraphics, color: u32, width: f32, f: impl FnOnce(*mut GpGraphics, *mut GpPen)) {
    let mut p: *mut GpPen = null_mut();
    if GdipCreatePen1(color, width, UnitPixel, &mut p) == 0 && !p.is_null() {
        f(g, p);
        GdipDeletePen(p);
    }
}

unsafe fn ring(dc: HDC, r: RECT, level: i32, color: u32, track: u32) {
    let thick = ((r.bottom - r.top) as f32 / 5.0).max(1.5);
    let (x, y, d) = (r.left as f32 + thick / 2.0, r.top as f32 + thick / 2.0, (r.bottom - r.top) as f32 - thick - 1.0);
    smooth(dc, |g| {
        pen(g, argb(track, 255), thick, |g, p| { GdipDrawEllipse(g, p, x, y, d, d); });
        pen(g, argb(color, 255), thick, |g, p| { GdipDrawArc(g, p, x, y, d, d, -90.0, 3.6 * level as f32); });
    });
}

unsafe fn curve(dc: HDC, r: RECT, heights: &[u8], color: u32, filled: bool) {
    let step = sc(BAR).max(1) as f32;
    let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32 - 1.5);
    let mut points: Vec<PointF> = heights.iter().rev().enumerate().map(|(i, &v)| PointF { X: r.right as f32 - 1.0 - i as f32 * step, Y: r.bottom as f32 - 0.5 - h * v as f32 / 100.0 })
        .take_while(|p| p.X >= r.right as f32 - 1.0 - w).collect();
    if points.len() < 2 { return; }
    smooth(dc, |g| {
        if filled {
            let line = points.len();
            points.push(PointF { X: points[line - 1].X, Y: r.bottom as f32 });
            points.push(PointF { X: points[0].X, Y: r.bottom as f32 });
            let mut b: *mut GpSolidFill = null_mut();
            if GdipCreateSolidFill(argb(color, 90), &mut b) == 0 && !b.is_null() {
                GdipFillPolygon(g, b as *mut GpBrush, points.as_ptr(), points.len() as i32, FillModeAlternate);
                GdipDeleteBrush(b as *mut GpBrush);
            }
            points.truncate(line);
        }
        pen(g, argb(color, 255), sc(3) as f32 / 2.0, |g, p| { GdipDrawLines(g, p, points.as_ptr(), points.len() as i32); });
    });
}
