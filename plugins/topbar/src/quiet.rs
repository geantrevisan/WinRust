//! "Do not disturb" in the bar (#1645): while it is on, nothing of the bar comes up or blinks by itself. New
//! notifications still arrive in the calendar's list, and a reminder that falls due waits until it is off. It may end by
//! itself at a chosen time (the bar shows what is left), and the user chooses who still comes through (`notice_rules`).

use super::*;
use std::sync::atomic::{AtomicU8, AtomicU64};
use winrust_common::{notice_rules, quiet::{self as switch, State}};

static ON: AtomicU8 = AtomicU8::new(u8::MAX); // the switch as last read; MAX = not read yet
static UNTIL: AtomicU64 = AtomicU64::new(0); // when it ends by itself, 0 = it does not
static THROUGH: AtomicBool = AtomicBool::new(false); // somebody may notify all the same

pub(crate) fn on() -> bool {
    match ON.load(Relaxed) {
        u8::MAX => {
            read();
            ON.load(Relaxed) == 1
        }
        v => v != 0,
    }
}

/// Nothing at all may come: not even the apps and people chosen to.
pub(crate) fn closed() -> bool { on() && !THROUGH.load(Relaxed) }

fn read() {
    let state = switch::state();
    UNTIL.store(if let State::Until(t) = state { t } else { 0 }, Relaxed);
    THROUGH.store(notice_rules::load().any_through(), Relaxed);
    ON.store((state != State::Off) as u8, Relaxed);
}

/// The quick settings tile.
pub(crate) unsafe fn toggle() {
    switch::set(!on());
    reload();
}

/// Reads the switch again: the tile, the notification centre or its own end turned it.
pub(crate) unsafe fn reload() {
    let was = (ON.load(Relaxed), UNTIL.load(Relaxed));
    read();
    if was != (ON.load(Relaxed), UNTIL.load(Relaxed)) {
        sync_attention(BAR.load(Relaxed) as HWND); // the marks go, or come back for what still asks
        fly::invalidate();
    }
}

/// Once a second: ends it when its time is over, and says so.
pub(crate) unsafe fn tick() {
    let until = UNTIL.load(Relaxed);
    if until == 0 || switch::now() < until { return; }
    if switch::state() == State::Off { switch::set(false); } // nobody turned it anew meanwhile
    reload();
    if on() { return; }
    notify_ui::enqueue(notify_ui::ToastCard::new(notify_ui::ToastSource::Reminder, name().into(),
        t!("Время тишины закончилось", "Quiet time is over", pt: "O tempo de silêncio acabou", es: "Terminó el tiempo de silencio", zh: "勿扰时间已结束", tw: "勿擾時間已結束", ja: "応答不可の時間が終わりました", de: "Die Ruhezeit ist vorbei", fr: "Le temps de silence est terminé", uk: "Час тиші завершився", pl: "Czas ciszy minął").into(),
        t!("Уведомления снова появляются. Пришедшие за это время ждут под календарём", "Notifications show again. The ones that came meanwhile are under the calendar", pt: "As notificações voltam a aparecer. As que chegaram nesse tempo estão no calendário", es: "Las notificaciones vuelven a aparecer. Las que llegaron están bajo el calendario", zh: "通知将重新显示。期间收到的通知在日历下方", tw: "通知會重新顯示。期間收到的通知在日曆下方").into(),
        clock::short_time_now(), notify_ui::model::DEFAULT_TIMEOUT_MS));
    PostMessageW(BAR.load(Relaxed) as HWND, TOAST, 0, 0);
}

pub(crate) fn name() -> &'static str {
    t!("Не беспокоить", "Do not disturb", ar: "عدم الإزعاج", ja: "応答不可", pt: "Não incomodar", zh: "勿扰", cs: "Nerušit", es: "No molestar", de: "Nicht stören", fr: "Ne pas déranger", tr: "Rahatsız etmeyin", tw: "勿擾模式", ko: "방해 금지", uk: "Не турбувати", pl: "Nie przeszkadzać")
}

/// What is left as the bar shows it: whole minutes, rounded up; the seconds of the last minute.
fn left(secs: u64) -> String {
    match secs {
        0..60 => format!("0:{secs:02}"),
        60..3600 => tf!("{} мин", "{} min", zh: "{} 分钟", tw: "{} 分鐘", secs.div_ceil(60)),
        _ => { let m = secs.div_ceil(60); format!("{}:{:02} h", m / 60, m % 60) }
    }
}

/// The time left, for the pill on the bar; None while it is off or has no end.
pub(crate) fn countdown() -> Option<String> {
    let until = UNTIL.load(Relaxed);
    if !on() || until == 0 { return None; }
    Some(left(until.saturating_sub(switch::now())))
}

/// "until 15:40", for the tile; empty without an end.
pub(crate) fn end_text() -> String {
    let until = UNTIL.load(Relaxed);
    if !on() || until == 0 { return String::new(); }
    let ft = (until + 11_644_473_600) * 10_000_000; // seconds since 1970 to a FILETIME
    let time = notify_ui::filetime_hms(ft as i64);
    tf!("до {}", "Until {}", pt: "Até {}", es: "Hasta {}", zh: "直到 {}", tw: "直到 {}", ja: "{} まで", de: "Bis {}", fr: "Jusqu’à {}", uk: "До {}", pl: "Do {}", time)
}

const MORNING: u64 = 8 * 3600;

/// Seconds from this second of the day to the next morning.
fn to_morning(of_day: u64) -> u64 { if of_day < MORNING { MORNING - of_day } else { 24 * 3600 - of_day + MORNING } }

fn second_of_day() -> u64 {
    let mut t: SYSTEMTIME = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut t) };
    t.wHour as u64 * 3600 + t.wMinute as u64 * 60 + t.wSecond as u64
}

/// The choices of the menu: off, for a while, until the morning, until it is turned off.
pub(crate) fn choices() -> Vec<fly::MItem> {
    let hours = |n: u64| tf!("На {} ч", "For {} h", pt: "Por {} h", es: "Durante {} h", zh: "{} 小时", tw: "{} 小時", ja: "{} 時間", de: "{} Std.", fr: "Pendant {} h", uk: "На {} год", pl: "Na {} godz.", n);
    let mut v = vec![
        fly::MItem::new(t!("Выключить", "Turn off", pt: "Desligar", es: "Desactivar", zh: "关闭", tw: "關閉", ja: "オフにする", de: "Ausschalten", fr: "Désactiver", uk: "Вимкнути", pl: "Wyłącz")).on(!on()),
        fly::MItem::new(tf!("На {} мин", "For {} min", pt: "Por {} min", es: "Durante {} min", zh: "{} 分钟", tw: "{} 分鐘", ja: "{} 分", de: "{} Min.", fr: "Pendant {} min", uk: "На {} хв", pl: "Na {} min", 30)),
        fly::MItem::new(hours(1)),
        fly::MItem::new(hours(2)),
        fly::MItem::new(t!("До 8:00 утра", "Until 8:00 in the morning", pt: "Até as 8:00 da manhã", es: "Hasta las 8:00 de la mañana", zh: "直到早上 8:00", tw: "直到早上 8:00", ja: "朝 8:00 まで", de: "Bis 8:00 Uhr morgens", fr: "Jusqu’à 8 h du matin", uk: "До 8:00 ранку", pl: "Do 8:00 rano")),
        fly::MItem::new(t!("Пока не выключу", "Until I turn it off", pt: "Até eu desligar", es: "Hasta que lo desactive", zh: "直到我关闭", tw: "直到我關閉", ja: "オフにするまで", de: "Bis ich es ausschalte", fr: "Jusqu’à ce que je le désactive", uk: "Доки не вимкну", pl: "Aż wyłączę")).on(on() && UNTIL.load(Relaxed) == 0),
    ];
    v[1].sep = true;
    v
}

pub(crate) unsafe fn choose(i: usize) {
    let now = switch::now();
    switch::put(match i {
        0 => State::Off,
        1 => State::Until(now + 30 * 60),
        2 => State::Until(now + 3600),
        3 => State::Until(now + 2 * 3600),
        4 => State::Until(now + to_morning(second_of_day())),
        _ => State::On,
    });
    reload();
}

/// The menu over the pill on the bar.
pub(crate) unsafe fn menu(cx: i32) {
    fly::menu(cx, None, choices(), |i| choose(i));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_is_short_and_never_says_zero_minutes() {
        assert_eq!([0, 59, 60, 61, 3599, 3600, 5401].map(left), ["0:00", "0:59", "1 мин", "2 мин", "60 мин", "1:00 h", "1:31 h"].map(String::from));
    }

    #[test]
    fn the_morning_is_the_next_one() {
        assert_eq!((to_morning(7 * 3600), to_morning(8 * 3600), to_morning(23 * 3600)), (3600, 24 * 3600, 9 * 3600));
        assert_eq!(choices().len(), 6);
    }
}
