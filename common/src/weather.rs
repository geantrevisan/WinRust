//! The weather of one place, off until the user names a city: `%APPDATA%\WinRust\weather.txt`. The city's name goes to
//! geocoding-api.open-meteo.com once, and only its coordinates, cut to about a kilometre, to api.open-meteo.com. No key, no account,
//! no position of the computer.

use crate::mods::parts::Icon;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub name: String, pub lat: f64, pub lon: f64, pub fahrenheit: bool }

/// A day of the forecast: its date, the kind of weather, the highest and lowest temperature.
#[derive(Clone, Debug, PartialEq)]
pub struct Day { pub date: (i32, i32, i32), pub code: u32, pub high: i32, pub low: i32 }

#[derive(Clone, Debug, PartialEq)]
pub struct Report { pub now: i32, pub code: u32, pub night: bool, pub days: Vec<Day> }

fn file() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"WinRust\weather.txt")) }

impl Place {
    fn parse(text: &str) -> Option<Place> {
        let get = |k: &str| text.lines().find_map(|l| l.split_once('=').filter(|(n, _)| n.trim() == k)).map(|(_, v)| v.trim());
        let (lat, lon) = (get("lat")?.parse::<f64>().ok()?, get("lon")?.parse::<f64>().ok()?);
        ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon))
            .then(|| Place { name: get("city").unwrap_or_default().chars().filter(|c| !c.is_control()).take(60).collect(), lat, lon, fahrenheit: get("unit") == Some("f") })
    }

    fn text(&self) -> String {
        format!("city={}\nlat={:.2}\nlon={:.2}\nunit={}\n", self.name.replace(['\r', '\n'], " "), self.lat, self.lon, if self.fahrenheit { "f" } else { "c" })
    }

    fn url(&self) -> String {
        format!("https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=5&temperature_unit={}",
            self.lat, self.lon, if self.fahrenheit { "fahrenheit" } else { "celsius" })
    }
}

/// The chosen place; None: the weather is off.
pub fn place() -> Option<Place> { Place::parse(&std::fs::read_to_string(file()?).ok()?) }

pub fn set_place(p: Option<&Place>) -> std::io::Result<()> {
    let f = file().ok_or(std::io::ErrorKind::NotFound)?;
    match p {
        Some(p) => crate::style::write_atomic_bytes(&f, p.text().as_bytes()),
        None => match std::fs::remove_file(f) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) },
    }
}

fn escaped(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Looks a city up by what the user typed, "Santos" or "Santos, SP": the place, and the state and country it is in. Ok(None): there
/// is none of that name. Waits for the network: not on a window's thread.
pub fn find(typed: &str) -> Result<Option<(Place, String)>, String> {
    let (city, region) = typed.split_once(',').unwrap_or((typed, ""));
    let language = crate::t!("ru", "en", pt: "pt", es: "es", de: "de", fr: "fr", tr: "tr", ja: "ja", zh: "zh", tw: "zh");
    look_up(city.trim(), region, language)
}

fn look_up(city: &str, region: &str, language: &str) -> Result<Option<(Place, String)>, String> {
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=20&format=json&language={language}", escaped(city));
    Ok(found(&ask(&url)?, city, region))
}

/// The largest of the cities of that name (the service knows them by other names too), in `region` when one was typed: a state,
/// its initials or a country. Not every state's short name is known: without a match it is left out, and the answer says where it is.
fn found(v: &serde_json::Value, city: &str, region: &str) -> Option<(Place, String)> {
    let region = region.trim().to_lowercase();
    let word = |r: &serde_json::Value, k: &str| r[k].as_str().unwrap_or_default().to_string();
    let initials = |s: &str| s.split_whitespace().filter(|w| w.chars().count() > 2).filter_map(|w| w.chars().next()).collect::<String>();
    let inside = |r: &serde_json::Value| !region.is_empty() && ["admin1", "country", "country_code", "admin2"].iter().any(|k| {
        let w = word(r, k).to_lowercase();
        w.starts_with(&region) || initials(&w) == region
    });
    // of two as large the first: the service sorts by how well the name fits
    let named = |r: &serde_json::Value| word(r, "name").to_lowercase() == city.to_lowercase();
    let r = v["results"].as_array()?.iter().rev().max_by_key(|r| (inside(r), named(r), r["population"].as_u64().unwrap_or(0)))?;
    let place = Place { name: r["name"].as_str()?.to_string(), lat: r["latitude"].as_f64()?, lon: r["longitude"].as_f64()?, fahrenheit: r["country_code"] == "US" };
    let mut whole = place.name.clone();
    for w in [word(r, "admin1"), word(r, "country")] { if !w.is_empty() && w != place.name { whole = format!("{whole}, {w}"); } }
    Some((place, whole))
}

/// Asks for the weather now and the next days. Waits for the network.
pub fn read(p: &Place) -> Option<Report> { report(&ask(&p.url()).ok()?) }

fn report(v: &serde_json::Value) -> Option<Report> {
    let (c, d) = (&v["current"], &v["daily"]);
    let whole = |v: &serde_json::Value| v.as_f64().filter(|t| t.abs() < 200.0).map(|t| t.round() as i32);
    let days = d["time"].as_array()?.iter().enumerate().take(5).filter_map(|(i, t)| {
        let mut n = t.as_str()?.split('-').map(|p| p.parse::<i32>());
        let date = (n.next()?.ok()?, n.next()?.ok()?, n.next()?.ok()?);
        Some(Day { date, code: d["weather_code"][i].as_u64()? as u32, high: whole(&d["temperature_2m_max"][i])?, low: whole(&d["temperature_2m_min"][i])? })
    }).collect();
    Some(Report { now: whole(&c["temperature_2m"])?, code: c["weather_code"].as_u64()? as u32, night: c["is_day"] == 0, days })
}

fn ask(url: &str) -> Result<serde_json::Value, String> {
    let body = crate::dev_updates::winhttp::get(url, 256 * 1024).map_err(|e| format!("{e:?}"))?;
    serde_json::from_slice(&body).map_err(|e| e.to_string())
}

/// The picture of a WMO weather code.
pub fn icon(code: u32, night: bool) -> Icon {
    match code {
        0 | 1 => if night { Icon::Moon } else { Icon::Sun },
        2 => if night { Icon::Cloud } else { Icon::Partly },
        45 | 48 => Icon::Fog,
        51..=67 | 80..=82 => Icon::Rain,
        71..=77 | 85 | 86 => Icon::Snow,
        95..=99 => Icon::Storm,
        _ => Icon::Cloud,
    }
}

pub fn words(code: u32) -> &'static str {
    match icon(code, false) {
        Icon::Sun => crate::t!("Ясно", "Clear", ar: "صافٍ", ja: "晴れ", pt: "Céu limpo", zh: "晴", es: "Despejado", de: "Klar", fr: "Dégagé", tr: "Açık", tw: "晴", ko: "맑음", uk: "Ясно", pl: "Bezchmurnie"),
        Icon::Partly => crate::t!("Переменная облачность", "Partly cloudy", ar: "غائم جزئيًا", ja: "晴れ時々曇り", pt: "Parcialmente nublado", zh: "多云", es: "Parcialmente nublado", de: "Teils bewölkt", fr: "Partiellement nuageux", tr: "Parçalı bulutlu", tw: "多雲", ko: "구름 조금", uk: "Мінлива хмарність", pl: "Częściowe zachmurzenie"),
        Icon::Fog => crate::t!("Туман", "Fog", ar: "ضباب", ja: "霧", pt: "Neblina", zh: "雾", es: "Niebla", de: "Nebel", fr: "Brouillard", tr: "Sis", tw: "霧", ko: "안개", uk: "Туман", pl: "Mgła"),
        Icon::Rain => crate::t!("Дождь", "Rain", ar: "مطر", ja: "雨", pt: "Chuva", zh: "雨", es: "Lluvia", de: "Regen", fr: "Pluie", tr: "Yağmur", tw: "雨", ko: "비", uk: "Дощ", pl: "Deszcz"),
        Icon::Snow => crate::t!("Снег", "Snow", ar: "ثلج", ja: "雪", pt: "Neve", zh: "雪", es: "Nieve", de: "Schnee", fr: "Neige", tr: "Kar", tw: "雪", ko: "눈", uk: "Сніг", pl: "Śnieg"),
        Icon::Storm => crate::t!("Гроза", "Thunderstorm", ar: "عاصفة رعدية", ja: "雷雨", pt: "Tempestade", zh: "雷雨", es: "Tormenta", de: "Gewitter", fr: "Orage", tr: "Fırtına", tw: "雷雨", ko: "뇌우", uk: "Гроза", pl: "Burza"),
        _ => crate::t!("Облачно", "Cloudy", ar: "غائم", ja: "曇り", pt: "Nublado", zh: "阴", es: "Nublado", de: "Bewölkt", fr: "Nuageux", tr: "Bulutlu", tw: "陰", ko: "흐림", uk: "Хмарно", pl: "Pochmurno"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_again_and_nonsense_is_off() {
        let p = Place { name: "São Paulo".into(), lat: -23.55, lon: -46.64, fahrenheit: false };
        assert_eq!(Place::parse(&p.text()), Some(p.clone()));
        for bad in ["", "city=x", "lat=1", "lat=91\nlon=0", "lat=nan\nlon=0", "lat=1\nlon=x"] { assert_eq!(Place::parse(bad), None, "{bad}"); }
        assert!(p.url().contains("latitude=-23.55&longitude=-46.64") && !p.url().contains("Paulo"));
        assert_eq!(escaped("São Tomé&x=1"), "S%C3%A3o%20Tom%C3%A9%26x%3D1");
    }

    #[test]
    fn the_answers_are_understood() {
        let v = serde_json::from_str(r#"{"current":{"temperature_2m":23.6,"weather_code":2,"is_day":0},"daily":{"time":["2026-12-29","2026-12-30","x"],
            "weather_code":[61,0,1],"temperature_2m_max":[27.4,30.0,1],"temperature_2m_min":[-0.6,19.5,1]}}"#).unwrap();
        let r = report(&v).unwrap();
        assert_eq!((r.now, r.code, r.night, r.days.len()), (24, 2, true, 2));
        assert_eq!(r.days[0], Day { date: (2026, 12, 29), code: 61, high: 27, low: -1 });
        assert_eq!(report(&serde_json::json!({"error": true})), None);
        let v = serde_json::json!({"results": [{"name": "Austin", "latitude": 30.26, "longitude": -97.74, "country_code": "US"}]});
        assert_eq!(found(&v, "Austin", "").map(|p| (p.0.name, p.0.fahrenheit, p.1)), Some(("Austin".into(), true, "Austin".into())));
        assert_eq!(found(&serde_json::json!({"generationtime_ms": 0.5}), "x", ""), None);
    }

    #[test]
    fn the_largest_city_of_a_name_is_meant_unless_a_region_is_typed() {
        let at = |state: &str, country: &str, code: &str, people: u32| serde_json::json!({"name": "Santos", "latitude": people, "longitude": 1.0, "admin1": state, "country": country, "country_code": code, "population": people});
        let v = serde_json::json!({"results": [at("", "Moçambique", "MZ", 0), at("São Paulo", "Brasil", "BR", 80), at("Rio Grande do Sul", "Brasil", "BR", 7), at("Madri", "Espanha", "ES", 9)]});
        let of = |region: &str| found(&v, "santos", region).map(|p| p.1);
        assert_eq!(of(""), Some("Santos, São Paulo, Brasil".into()));
        assert_eq!(of(" espanha"), Some("Santos, Madri, Espanha".into()));
        assert_eq!((of("RGS"), of("mz")), (Some("Santos, Rio Grande do Sul, Brasil".into()), Some("Santos, Moçambique".into())));
        assert_eq!(of("sp"), Some("Santos, São Paulo, Brasil".into()));
        assert_eq!(of("Japão"), Some("Santos, São Paulo, Brasil".into()));
        let v = serde_json::json!({"results": [at("Paraná", "Brasil", "BR", 5), {"name": "Santópolis", "latitude": 1.0, "longitude": 1.0, "population": 900}]});
        assert_eq!(found(&v, "Santos", "").map(|p| p.0.name), Some("Santos".into()), "another name of a larger city");
    }

    #[test]
    fn every_code_has_a_picture() {
        assert_eq!([0, 2, 3, 45, 63, 75, 96, 1234].map(|c| icon(c, false)), [Icon::Sun, Icon::Partly, Icon::Cloud, Icon::Fog, Icon::Rain, Icon::Snow, Icon::Storm, Icon::Cloud]);
        assert_eq!(icon(1, true), Icon::Moon);
    }

    /// Asks the real service: run by hand.
    #[test]
    #[ignore]
    fn the_service_answers() {
        for (city, region) in [("Lisboa", ""), ("Lisboa", " MZ"), ("Santos", " SP"), ("Campinas", "")] { println!("{city}{region}: {}", look_up(city, region, "pt").unwrap().unwrap().1); }
        println!("{:?}", read(&look_up("Lisboa", "", "pt").unwrap().unwrap().0).unwrap());
    }
}
