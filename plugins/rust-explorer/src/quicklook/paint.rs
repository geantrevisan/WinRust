//! How the quick look is laid out and painted.
use super::*;
use crate::ui::{fill, glow, kept_font, mix, pal, rc, sc, text, ui_face};

pub(super) const HEAD: i32 = 44;
pub(super) const BAR: i32 = 48;
pub(super) const LINE: i32 = 19;
const KEYS: i32 = 7400; // hover easing keys of the buttons

/// Where the buttons are in a window `w` x `h`: only those the content has.
pub(super) fn parts(show: &Show, (w, h): (i32, i32)) -> Vec<(Part, RECT)> {
    let top = (sc(HEAD) - sc(32)) / 2;
    let mut x = w - sc(8);
    let mut v: Vec<(Part, RECT)> = [Part::Close, Part::Full, Part::Open].into_iter().map(|p| { x -= sc(34); (p, rc(x, top, x + sc(32), top + sc(32))) }).collect();
    match show {
        Show::Page(_, _, n) if *n > 1 => {
            x -= sc(8);
            for p in [Part::After, Part::Before] {
                x -= sc(32);
                v.push((p, rc(x, top, x + sc(32), top + sc(32))));
                if p == Part::After { x -= sc(64); } // the number between them
            }
        }
        Show::Media { .. } => {
            let y = h - sc(BAR) + sc(8);
            v.push((Part::Play, rc(sc(12), y, sc(44), y + sc(32))));
            v.push((Part::Sound, rc(w - sc(44), y, w - sc(12), y + sc(32))));
            v.push((Part::Seek, rc(sc(56), y, w - sc(156), y + sc(32))));
        }
        _ => {}
    }
    v
}

fn find(parts: &[(Part, RECT)], p: Part) -> Option<RECT> { parts.iter().find(|x| x.0 == p).map(|x| x.1) }

/// The room of the content in a window `w` x `h`.
pub(super) fn body(show: &Show, (w, h): (i32, i32)) -> RECT { rc(0, sc(HEAD), w, h - if matches!(show, Show::Media { .. }) { sc(BAR) } else { 0 }) }

/// How many lines of text fit.
pub(super) fn visible(h: i32) -> usize { ((h - sc(HEAD) - sc(20)) / sc(LINE)).max(1) as usize }

fn glyph(p: Part, q: &Quick) -> &'static str {
    match p {
        Part::Open => "\u{E8A7}",
        Part::Full => if q.full { "\u{E73F}" } else { "\u{E740}" },
        Part::Close => "\u{E711}",
        Part::Before => "\u{E76B}",
        Part::After => "\u{E76C}",
        Part::Play => if q.player.as_ref().is_some_and(|p| p.playing) { "\u{E769}" } else { "\u{E768}" },
        Part::Sound => if q.player.as_ref().is_some_and(|p| p.mute) { "\u{E74F}" } else { "\u{E767}" },
        Part::Seek | Part::None => "",
    }
}

/// Size and date next to the name.
fn about(t: &Target) -> String {
    let mut v = vec![];
    if !t.dir && t.size != SIZE_UNKNOWN { v.push(size_text(t.size)); }
    v.push(date_text(t.time));
    v.retain(|s| !s.is_empty());
    v.join("  ·  ")
}

pub(super) unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(h, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    thread_local!(static PICTURE: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });
    let dc = PICTURE.with(|p| p.get(wdc, cr.right, cr.bottom));
    if !dc.is_null() {
        ui::frame_begin();
        let old = SelectObject(dc, kept_font(13, 400, ui_face()) as HFONT);
        with(|q| draw(dc, q, cr));
        SelectObject(dc, old);
        PICTURE.with(|p| p.show(wdc, &cr));
        ui::frame_end(h);
    }
    EndPaint(h, &ps);
}

unsafe fn draw(dc: HDC, q: &Quick, cr: RECT) {
    SetBkMode(dc, TRANSPARENT as _);
    let (pal, size) = (pal(), (cr.right, cr.bottom));
    let ground = mix(pal.bg, pal.text, 0.03);
    fill(dc, cr, ground, 0);
    let parts = parts(&q.show, size);
    let room = body(&q.show, size);
    match &q.show {
        Show::Waiting => {}
        Show::Picture(p) => picture(dc, p, room),
        Show::Page(p, ..) => { fill(dc, room, mix(pal.bg, pal.text, 0.10), 0); picture(dc, p, room); }
        Show::Text { lines, cut, top } => written(dc, lines, *cut, *top, room, ground),
        Show::Media { film: true } => {}
        Show::Media { film: false } => glyph_in(dc, "\u{E8D6}", 56, room, pal.dim),
        Show::Card(p, n) => card(dc, q, p.as_ref(), *n, room),
    }
    head(dc, q, &parts, ground);
    if let (Show::Media { .. }, Some(player)) = (&q.show, &q.player) { controls(dc, player, &parts, ground); }
}

unsafe fn glyph_in(dc: HDC, g: &str, px: i32, r: RECT, c: u32) {
    let old = SelectObject(dc, kept_font(px, 400, winrust_common::style::icon_face()) as HFONT);
    text(dc, g, r, c, DT_CENTER);
    SelectObject(dc, old);
}

unsafe fn head(dc: HDC, q: &Quick, parts: &[(Part, RECT)], ground: u32) {
    let pal = pal();
    let left = parts.iter().filter(|(_, r)| r.top < sc(HEAD)).map(|(_, r)| r.left).min().unwrap_or(0) - sc(10);
    let name = rc(sc(16), 0, left, sc(HEAD));
    let bold = kept_font(13, 600, ui_face()) as HFONT;
    let old = SelectObject(dc, bold);
    let wide: Vec<u16> = q.target.name.encode_utf16().collect();
    let mut s: SIZE = std::mem::zeroed();
    GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut s);
    text(dc, &q.target.name, name, pal.text, DT_LEFT);
    SelectObject(dc, old);
    let next = name.left + s.cx + sc(12);
    if next + sc(60) < left { text(dc, &about(&q.target), rc(next, 0, left, sc(HEAD)), pal.dim, DT_LEFT); }
    if let (Show::Page(_, n, of), Some(a), Some(b)) = (&q.show, find(parts, Part::Before), find(parts, Part::After)) {
        text(dc, &format!("{} / {of}", n + 1), rc(a.right, 0, b.left, sc(HEAD)), pal.text, DT_CENTER);
    }
    for (p, r) in parts.iter().filter(|(p, _)| *p != Part::Seek) {
        glow(dc, KEYS + *p as i32, *r, ground, mix(ground, pal.text, 0.12), sc(8), q.hot == *p);
        glyph_in(dc, glyph(*p, q), if matches!(p, Part::Play | Part::Sound) { 16 } else { 12 }, *r, pal.text);
    }
}

unsafe fn controls(dc: HDC, player: &film::Player, parts: &[(Part, RECT)], ground: u32) {
    let pal = pal();
    let Some(r) = find(parts, Part::Seek) else { return };
    let (at, all) = player.times();
    let part = if all > 0 { (at as f64 / all as f64).clamp(0.0, 1.0) } else { 0.0 };
    let (mid, x) = ((r.top + r.bottom) / 2, r.left + (f64::from(r.right - r.left) * part) as i32);
    fill(dc, rc(r.left, mid - sc(2), r.right, mid + sc(2)), mix(ground, pal.text, 0.22), sc(4));
    if x > r.left { fill(dc, rc(r.left, mid - sc(2), x, mid + sc(2)), pal.accent, sc(4)); }
    fill(dc, rc(x - sc(6), mid - sc(6), x + sc(6), mid + sc(6)), pal.accent, sc(12));
    text(dc, &player.label(), rc(r.right + sc(8), r.top, r.right + sc(108), r.bottom), pal.dim, DT_CENTER);
}

unsafe fn picture(dc: HDC, p: &Pic, r: RECT) { details::paint_image(dc, p.bmp as HBITMAP, r.left, r.top, r.right - r.left, r.bottom - r.top); }

unsafe fn written(dc: HDC, lines: &[String], cut: bool, top: usize, r: RECT, ground: u32) {
    let pal = pal();
    if lines.is_empty() { return text(dc, t!("Файл пуст", "The file is empty", ar: "الملف فارغ", ja: "ファイルは空です", pt: "O arquivo está vazio", zh: "文件为空", es: "El archivo está vacío", de: "Die Datei ist leer", fr: "Le fichier est vide", ko: "파일이 비어 있습니다", tw: "檔案是空的"), r, pal.dim, DT_CENTER); }
    let old = SelectObject(dc, kept_font(13, 400, "Consolas") as HFONT);
    let many = visible(r.bottom);
    let y = |i: usize| r.top + sc(8) + i as i32 * sc(LINE);
    for (i, l) in lines.iter().skip(top).take(many).enumerate() { text(dc, l, rc(sc(18), y(i), r.right - sc(20), y(i + 1)), pal.text, DT_LEFT); }
    SelectObject(dc, old);
    if cut && top + many >= lines.len() {
        let note = rc(0, r.bottom - sc(28), r.right, r.bottom);
        fill(dc, note, ground, 0);
        text(dc, t!("Здесь только начало файла", "Only the start of the file is shown", ar: "يظهر بداية الملف فقط", ja: "ファイルの先頭のみ表示しています", pt: "Só o começo do arquivo aparece aqui", zh: "仅显示文件开头", es: "Solo se muestra el principio del archivo", de: "Nur der Anfang der Datei", fr: "Seul le début du fichier est affiché", ko: "파일의 앞부분만 표시됩니다", tw: "僅顯示檔案開頭"), note, pal.dim, DT_CENTER);
    }
    if lines.len() > many {
        let (track, len) = (r.bottom - r.top - sc(16), lines.len() as i64);
        let size = (i64::from(track) * many as i64 / len).max(i64::from(sc(28))) as i32;
        let at = r.top + sc(8) + (i64::from(track - size) * top as i64 / (len - many as i64).max(1)) as i32;
        fill(dc, rc(r.right - sc(10), at, r.right - sc(6), at + size), mix(ground, pal.text, 0.35), sc(4));
    }
}

unsafe fn card(dc: HDC, q: &Quick, p: Option<&Pic>, n: Option<usize>, r: RECT) {
    let (pal, t) = (pal(), &q.target);
    let side = sc(128);
    let (x, y) = (r.left + sc(28), r.top + (r.bottom - r.top - side) / 2);
    match p {
        Some(p) => picture(dc, p, rc(x, y, x + side, y + side)),
        None => details::paint_icon(dc, t.icon, x + sc(16), y + sc(16), side - sc(32)),
    }
    let left = x + side + sc(24);
    let mut rows = vec![(t.name.clone(), true), (type_text(&t.path.to_string_lossy(), t.dir), false)];
    if let Some(n) = n { rows.push((tf!("Элементов: {}", "{} items", ar: "العناصر: {}", ja: "{} 個の項目", pt: "{} itens", zh: "{} 个项目", es: "{} elementos", de: "{} Elemente", fr: "{} éléments", ko: "항목 {}개", tw: "{} 個項目", n), false)); }
    if !t.dir && t.size != SIZE_UNKNOWN { rows.push((size_text(t.size), false)); }
    if t.time != 0 { rows.push((date_text(t.time), false)); }
    if t.readable && !t.dir && preview::here(&t.path) != Some(true) {
        rows.push((t!("Файл только в облаке", "Only in the cloud", ar: "في السحابة فقط", ja: "クラウドのみ", pt: "Só na nuvem", zh: "仅在云端", es: "Solo en la nube", de: "Nur in der Cloud", fr: "Uniquement dans le cloud", ko: "클라우드에만 있음", tw: "僅在雲端").to_string(), false));
    }
    let mut y = r.top + (r.bottom - r.top - rows.len() as i32 * sc(24)) / 2;
    for (s, strong) in rows {
        let old = SelectObject(dc, kept_font(if strong { 15 } else { 13 }, if strong { 600 } else { 400 }, ui_face()) as HFONT);
        text(dc, &s, rc(left, y, r.right - sc(20), y + sc(24)), if strong { pal.text } else { pal.dim }, DT_LEFT);
        SelectObject(dc, old);
        y += sc(24);
    }
}
