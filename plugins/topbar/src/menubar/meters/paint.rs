//! What a meter's panel looks like: the name and the number, the last minute, the apps, the way to the Task Manager.

use super::*;

const PAD: i32 = 16;
const GRAPH: (i32, i32) = (66, 122); // top and bottom
const LIST: i32 = 134;
const ROW: i32 = 32;
const LAST: i32 = LIST + ROW * worker::ROWS as i32 + 8;
pub(super) const HEIGHT: i32 = LAST + 36;

pub(super) fn on_last_row(y: i32) -> bool {
    y >= sc(LAST)
}

pub(super) unsafe fn window(h: HWND, to: HDC, meter: Meter, hot: bool) {
    let mut cr: RECT = zeroed();
    GetClientRect(h, &mut cr);
    if cr.right <= 0 || cr.bottom <= 0 { return; }
    let dc = CreateCompatibleDC(to);
    let bmp = CreateCompatibleBitmap(to, cr.right, cr.bottom);
    let old = SelectObject(dc, bmp);
    picture(dc, cr, meter, worker::found(meter).as_ref(), hot);
    crate::paint::see::blit(h, to, dc, cr.right, cr.bottom);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}

pub(super) unsafe fn picture(dc: HDC, cr: RECT, meter: Meter, found: Option<&worker::Found>, hot: bool) {
    let p = pal();
    let fonts = [(26, 600), (13, 600), (13, 400), (12, 400)].map(|(px, weight)| font(px, weight));
    let [big, bold, plain, small] = fonts;
    let before = SelectObject(dc, plain);
    SetBkMode(dc, TRANSPARENT as i32);
    fill(dc, cr, p.bg, 0);
    winrust_common::dwrite::begin_text_frame(dc, cr.right, cr.bottom);
    let line = |top: i32, bottom: i32| RECT { left: sc(PAD), top: sc(top), right: cr.right - sc(PAD), bottom: sc(bottom) };
    let say = |f: HFONT, s: &str, r: RECT, c: u32, flags: u32| { SelectObject(dc, f); text(dc, s, r, c, flags); };
    let value = if meter == Meter::Traffic { model::speed(PAST.with_borrow(|p| p.traffic.0 + p.traffic.1) as f64) } else { reading(meter) };
    say(bold, name(meter), line(8, 40), p.text, DT_LEFT);
    say(big, &value, line(8, 40), p.text, DT_RIGHT);
    say(small, &detail(meter), line(40, 58), p.dim, DT_LEFT);
    graph(dc, line(GRAPH.0, GRAPH.1), &trail(meter, model::HISTORY));
    match found {
        Some(f) if !f.apps.is_empty() => {
            let most = f.apps[0].value.max(f64::MIN_POSITIVE);
            for (i, a) in f.apps.iter().enumerate() { app(dc, line(LIST + ROW * i as i32, LIST + ROW * (i as i32 + 1)), meter, a, (a.value / most) as f32, [plain, small]); }
        }
        other => {
            let s = match other {
                Some(f) if f.blocked => t!("Какие программы используют сеть, Windows сообщает только администратору", "Windows tells which apps use the network only to an administrator", pt: "O Windows só informa quais apps usam a rede a um administrador", es: "Windows solo indica a un administrador qué aplicaciones usan la red", zh: "只有管理员才能查看哪些应用在使用网络", tw: "只有系統管理員才能查看哪些應用程式在使用網路"),
                Some(_) => t!("Сейчас никто не использует", "Nothing uses it right now", pt: "Nada está usando agora", es: "Nada lo usa ahora", zh: "当前没有应用使用", tw: "目前沒有應用程式使用"),
                None => t!("Смотрю, кто использует…", "Looking at what uses it…", pt: "Vendo quem está usando…", es: "Viendo qué lo usa…", zh: "正在查看占用情况…", tw: "正在查看使用情況…"),
            };
            SelectObject(dc, small);
            let r = line(LIST + 8, LIST + ROW * 3);
            winrust_common::dwrite::draw_text(dc, s, r, p.dim, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX);
        }
    }
    fill(dc, RECT { bottom: sc(LAST) + 1, ..line(LAST, LAST) }, p.line, 0);
    if hot { fill(dc, RECT { left: sc(6), top: sc(LAST + 4), right: cr.right - sc(6), bottom: cr.bottom - sc(4) }, p.hover, sc(10)); }
    say(plain, t!("Открыть диспетчер задач", "Open Task Manager", pt: "Abrir o Gerenciador de Tarefas", es: "Abrir el Administrador de tareas", zh: "打开任务管理器", tw: "開啟工作管理員"), line(LAST, HEIGHT), p.accent, DT_LEFT);
    winrust_common::dwrite::finish_text_frame();
    SelectObject(dc, before);
    for f in fonts { DeleteObject(f); }
}

unsafe fn font(px: i32, weight: i32) -> HFONT {
    CreateFontW(-sc(px), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr())
}

/// The last minute as bars that touch, the newest at the right.
unsafe fn graph(dc: HDC, r: RECT, heights: &[u8]) {
    let p = pal();
    fill(dc, r, mix(p.bg, p.text, 0.05), sc(8));
    let (w, h) = (r.right - r.left - sc(8), r.bottom - r.top - sc(10));
    let n = model::HISTORY as i32;
    let first = n - heights.len() as i32;
    for (i, &v) in heights.iter().enumerate() {
        let at = |i: i32| r.left + sc(4) + w * i / n;
        let (left, right) = (at(first + i as i32), at(first + i as i32 + 1));
        let tall = (h * v as i32 / 100).max(1);
        let bottom = r.bottom - sc(5);
        fill(dc, RECT { left, right, top: bottom - tall, bottom }, mix(p.bg, p.accent, 0.35), 0);
        fill(dc, RECT { left, right, top: bottom - tall, bottom: bottom - tall + sc(2).max(1) }, p.accent, 0);
    }
}

unsafe fn app(dc: HDC, r: RECT, meter: Meter, a: &worker::AppRow, share: f32, [plain, small]: [HFONT; 2]) {
    let p = pal();
    let mid = (r.top + r.bottom) / 2 - sc(2);
    let side = sc(18);
    if a.icon != 0 {
        DrawIconEx(dc, r.left, mid - side / 2, a.icon as HICON, side, side, 0, null_mut(), DI_NORMAL);
    } else {
        fill(dc, RECT { left: r.left + sc(2), top: mid - sc(7), right: r.left + sc(16), bottom: mid + sc(7) }, p.active, sc(4));
    }
    let value = match meter {
        Meter::Cpu | Meter::Gpu => model::share(a.value),
        Meter::Memory => model::size(a.value),
        Meter::Disk | Meter::Traffic => model::speed(a.value),
    };
    SelectObject(dc, plain);
    let vw = winrust_common::dwrite::measure_text(dc, &value, 0, DT_SINGLELINE | DT_NOPREFIX).0;
    let row = RECT { left: r.left + sc(28), top: mid - sc(10), right: r.right, bottom: mid + sc(10) };
    text(dc, &value, row, p.text, DT_RIGHT);
    let room = row.right - row.left - vw - sc(12);
    let count = if a.count > 1 { format!("×{}", a.count) } else { String::new() };
    let nw = winrust_common::dwrite::measure_text(dc, &a.name, 0, DT_SINGLELINE | DT_NOPREFIX).0.min(room - if count.is_empty() { 0 } else { sc(30) });
    text(dc, &a.name, RECT { right: row.left + nw + sc(1), ..row }, p.text, DT_LEFT);
    if !count.is_empty() {
        SelectObject(dc, small);
        text(dc, &count, RECT { left: row.left + nw + sc(6), right: row.left + room, ..row }, p.dim, DT_LEFT);
    }
    let track = RECT { left: row.left, top: r.bottom - sc(5), right: r.right, bottom: r.bottom - sc(3) };
    fill(dc, track, mix(p.bg, p.text, 0.08), sc(2));
    let long = ((track.right - track.left) as f32 * share.clamp(0.0, 1.0)) as i32;
    if long > 0 { fill(dc, RECT { right: track.left + long, ..track }, p.accent, sc(2)); }
}
