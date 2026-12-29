//! The weather of the clock's panel: the city, asked for by name, and the unit. No city: it is off and nothing is sent.

use super::sections::sw;
use super::reload_topbar;
use crate::*;
use winrust_common::weather;

pub(super) const FAHRENHEIT: u8 = 140;

pub(super) fn rows() -> Vec<Row> {
    let place = weather::place();
    let off = t!("Выключено", "Off", ar: "إيقاف", ja: "オフ", pt: "Desligado", zh: "关闭", es: "Desactivado", de: "Aus", fr: "Désactivé", tr: "Kapalı", tw: "關閉", ko: "끔", uk: "Вимкнено", pl: "Wyłączone");
    let mut v = vec![
        Row::Header(t!("Погода", "Weather", ar: "الطقس", ja: "天気", pt: "Clima", zh: "天气", es: "Tiempo", de: "Wetter", fr: "Météo", tr: "Hava durumu", tw: "天氣", ko: "날씨", uk: "Погода", pl: "Pogoda").into()),
        Row::Hint(Box::new(Row::Item(t!("Город…", "City…", ar: "المدينة…", ja: "都市…", pt: "Cidade…", zh: "城市…", es: "Ciudad…", de: "Ort…", fr: "Ville…", tr: "Şehir…", tw: "城市…", ko: "도시…", uk: "Місто…", pl: "Miasto…").into(),
            place.as_ref().map_or_else(|| off.to_string(), |p| p.name.clone()), Cmd::WeatherCity)),
            t!("Над календарём, при открытии часов. Нужен интернет: open-meteo.com узнаёт только этот город", "Above the calendar when you open the clock. Needs the internet: open-meteo.com learns only this city", pt: "Em cima do calendário, ao abrir o relógio. Usa a internet: o open-meteo.com só fica sabendo desta cidade", es: "Sobre el calendario al abrir el reloj. Usa internet: open-meteo.com solo conoce esta ciudad", zh: "打开时钟时显示在日历上方。需要联网：open-meteo.com 只会得知这个城市", tw: "開啟時鐘時顯示在行事曆上方。需要網路：open-meteo.com 只會得知這個城市").into()),
    ];
    if place.is_some() {
        v.push(sw::<FAHRENHEIT>(t!("Градусы Фаренгейта", "Degrees Fahrenheit", ar: "درجات فهرنهايت", ja: "華氏", pt: "Graus Fahrenheit", zh: "华氏度", es: "Grados Fahrenheit", de: "Grad Fahrenheit", fr: "Degrés Fahrenheit", tr: "Fahrenheit derece", tw: "華氏度", ko: "화씨", uk: "Градуси Фаренгейта", pl: "Stopnie Fahrenheita")));
    }
    v
}

pub(super) fn fahrenheit() -> bool { weather::place().is_some_and(|p| p.fahrenheit) }

pub(super) fn toggle() {
    if let Some(mut p) = weather::place() {
        p.fahrenheit = !p.fahrenheit;
        let _ = weather::set_place(Some(&p));
    }
}

/// What was typed as the city: nothing turns the weather off, a name is looked up in a thread.
pub(crate) fn set_city(typed: &str) {
    let typed = typed.trim().to_string();
    if typed.is_empty() {
        let _ = weather::set_place(None);
        return reload_topbar(0);
    }
    std::thread::spawn(move || note(match weather::find(&typed) {
        Ok(Some((p, whole))) => match weather::set_place(Some(&p)) {
            Ok(()) => tf!("Погода: {}", "Weather: {}", pt: "Clima: {}", es: "Tiempo: {}", zh: "天气：{}", tw: "天氣：{}", whole),
            Err(e) => e.to_string(),
        },
        Ok(None) => tf!("Город «{}» не найден", "No city named \"{}\" was found", pt: "Não achei a cidade \"{}\"", es: "No se encontró la ciudad \"{}\"", zh: "找不到城市“{}”", tw: "找不到城市「{}」", typed),
        Err(_) => t!("Нет ответа из сети: город не изменён", "The network does not answer: the city stays as it was", pt: "A internet não respondeu: a cidade continua como estava", es: "La red no responde: la ciudad sigue como estaba", zh: "网络无响应：城市未更改", tw: "網路沒有回應：城市未變更").into(),
    }));
}
