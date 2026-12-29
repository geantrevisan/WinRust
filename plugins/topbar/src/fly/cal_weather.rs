//! The weather over the month in the clock's panel, when a city is chosen (`winrust_common::weather`). It is asked for when the panel
//! opens and the last answer is older than half an hour; without the panel nothing is sent.

use super::*;
use winrust_common::weather::{self, Place, Report};

pub(super) const HEIGHT: i32 = 88;
const FRESH_MS: u64 = 30 * 60 * 1000;
const AGAIN_MS: u64 = 60 * 1000; // after an answer that did not come

struct Known { place: Place, report: Option<Report>, at: u64 }
static KNOWN: std::sync::Mutex<Option<Known>> = std::sync::Mutex::new(None);
static ASKING: AtomicBool = AtomicBool::new(false);

fn known() -> std::sync::MutexGuard<'static, Option<Known>> { KNOWN.lock().unwrap_or_else(|e| e.into_inner()) }

/// Room for it in a panel that is not the small month.
pub(super) fn height(mini: bool) -> i32 { if !mini && known().is_some() { HEIGHT } else { 0 } }

fn stale(k: &Known, now: u64) -> bool { now.saturating_sub(k.at) >= if k.report.is_some() { FRESH_MS } else { AGAIN_MS } }

/// The panel is about to open: reads which city it is, and asks for its weather when it is time.
pub(super) fn opened() {
    let place = weather::place();
    let mut k = known();
    let Some(place) = place else { *k = None; return };
    if k.as_ref().is_none_or(|k| k.place != place) { *k = Some(Known { place: place.clone(), report: None, at: 0 }); }
    if PREVIEW.load(Relaxed) {
        if let Some(k) = k.as_mut() { k.report = Some(example()); }
        return;
    }
    if k.as_ref().is_none_or(|k| k.at != 0 && !stale(k, unsafe { crate::now_ms() })) || ASKING.swap(true, std::sync::atomic::Ordering::AcqRel) { return; }
    drop(k);
    std::thread::spawn(move || {
        let report = weather::read(&place);
        if let Some(k) = known().as_mut().filter(|k| k.place == place) {
            k.at = unsafe { crate::now_ms() }.max(1);
            if report.is_some() { k.report = report; }
        }
        ASKING.store(false, Release);
        unsafe { PostMessageW(BAR.load(Relaxed) as HWND, crate::WEATHER, 0, 0) };
    });
}

/// WEATHER: an answer arrived.
pub(crate) unsafe fn arrived() {
    if is_open(Kind::Cal) { InvalidateRect(FH.get(), null(), 0); }
}

fn example() -> Report {
    let day = |d, code, high, low| weather::Day { date: if d > 28 { (2026, 12, d) } else { (2027, 1, d) }, code, high, low };
    Report { now: 27, code: 2, night: false, days: vec![day(29, 2, 30, 21), day(30, 61, 26, 20), day(31, 95, 25, 19), day(1, 0, 31, 20), day(2, 3, 28, 21)] }
}

/// The strip from `top` down, in a panel `w` wide: now at the left, the next days at the right.
pub(super) unsafe fn paint(dc: HDC, w: i32, top: i32, f_big: HFONT, f_small: HFONT) {
    let k = known();
    let Some(k) = k.as_ref() else { return };
    fill(dc, r(16, top + HEIGHT - 2, w - 16, top + HEIGHT - 1), pal().line, 0);
    let Some(rep) = &k.report else {
        SelectObject(dc, f_small);
        let why = if k.at == 0 { t!("Узнаю погоду…", "Asking for the weather…", pt: "Buscando o clima…", es: "Consultando el tiempo…", zh: "正在获取天气…", tw: "正在取得天氣…") }
            else { t!("Погода недоступна: нет ответа из сети", "No weather: the network does not answer", pt: "Sem clima agora: a internet não respondeu", es: "Sin datos del tiempo: la red no responde", zh: "无法获取天气：网络无响应", tw: "無法取得天氣：網路沒有回應") };
        text(dc, &format!("{} · {why}", k.place.name), r(18, top, w - 18, top + HEIGHT - 4), pal().dim, DT_LEFT | DT_END_ELLIPSIS);
        return;
    };
    let picture = |code, night, x: i32, y: i32, size: i32| crate::widgets::picture(dc, weather::icon(code, night), sc(x) as f32, sc(y) as f32, sc(size) as f32, pal().accent, pal().bg);
    let top = top + 4;
    picture(rep.code, rep.night, 18, top + 24, 34);
    SelectObject(dc, f_big);
    text(dc, &format!("{}°", rep.now), r(60, top + 4, 136, top + 44), pal().text, DT_LEFT);
    SelectObject(dc, f_small);
    text(dc, weather::words(rep.code), r(18, top + 43, 174, top + 59), pal().text, DT_LEFT | DT_END_ELLIPSIS);
    text(dc, &k.place.name, r(18, top + 58, 174, top + 74), pal().dim, DT_LEFT | DT_END_ELLIPSIS);
    // the first day is today: its highest and lowest stand with the others
    let (left, step) = (176, (w - 16 - 176) / 4);
    let names = weekday_initials();
    for (i, d) in rep.days.iter().take(4).enumerate() {
        let (l, r_) = (left + step * i as i32, left + step * (i as i32 + 1));
        let column = (crate::lunar::days_from_civil(d.date.0, d.date.1 as u32, d.date.2 as u32) + 3).rem_euclid(7) as usize;
        text(dc, names[column], r(l, top + 4, r_, top + 20), pal().dim, DT_CENTER);
        picture(d.code, false, (l + r_) / 2 - 9, top + 32, 18);
        text(dc, &format!("{}°", d.high), r(l, top + 42, r_, top + 58), pal().text, DT_CENTER);
        text(dc, &format!("{}°", d.low), r(l, top + 57, r_, top + 73), pal().dim, DT_CENTER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_holds_half_an_hour_and_a_failure_a_minute() {
        let place = Place { name: "x".into(), lat: 0.0, lon: 0.0, fahrenheit: false };
        let mut k = Known { place, report: Some(example()), at: 1000 };
        assert!(!stale(&k, 1000 + FRESH_MS - 1) && stale(&k, 1000 + FRESH_MS));
        k.report = None;
        assert!(!stale(&k, 1000 + AGAIN_MS - 1) && stale(&k, 1000 + AGAIN_MS));
    }

    #[test]
    fn the_first_column_of_the_week_is_monday() {
        // 28 December 2026 is a Monday
        assert_eq!((crate::lunar::days_from_civil(2026, 12, 28) + 3).rem_euclid(7), 0);
    }
}
