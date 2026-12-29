//! Which notifications come up as a card, app by app and person by person (`winrust_common::notice_rules`), and the menu of
//! a card (right button) where that is chosen.

use super::*;
use winrust_common::notice_rules::{self as rules, Rule, Shown};

/// What to show of a notification of `id` now; None = nothing.
pub(crate) fn decide(id: &str, title: &str, body: &str) -> Option<Shown> {
    rules::load().decide(id, title, body, quiet::on())
}

/// New notifications: their apps go on the list, and the ones to show are given back.
pub(crate) fn sift(new: Vec<notif::Note>) -> Vec<notif::Note> {
    if new.is_empty() { return new; }
    let r = rules::edit(|r| new.iter().fold(false, |any, n| r.meet(&n.aumid, &n.app) | any));
    let quiet = quiet::on();
    new.into_iter().filter(|n| {
        let (title, body) = notify_ui::toast_texts(n.id);
        r.decide(&n.aumid, &title, &body, quiet).is_some()
    }).collect()
}

/// The id a program has that notifies from its tray icon.
pub(crate) fn tray_id(app: &str) -> String { format!("{}{app}", rules::TRAY) }

/// A card of a tray icon, by the rule of its program; None = it does not come up.
pub(crate) fn from_tray(mut card: notify_ui::ToastCard) -> Option<notify_ui::ToastCard> {
    let id = tray_id(&card.app);
    let r = rules::edit(|r| r.meet(&id, &card.app));
    let shown = r.decide(&id, &card.title, &card.body, quiet::on())?;
    if !shown.text { card.body.clear(); }
    card.through = shown.through;
    Some(card)
}

const FROM: usize = 20;
const LIST: usize = 21;

/// The menu of a card of the app `id`: its rule, and whether who wrote always comes through.
pub(crate) unsafe fn menu(hw: HWND, id: &str, app: &str, title: &str) {
    let r = rules::load();
    let now = r.rule(id);
    let menu = CreatePopupMenu();
    if menu.is_null() { return; }
    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide(app).as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    for (i, rule) in Rule::ALL.into_iter().enumerate() {
        AppendMenuW(menu, MF_STRING | if rule == now { MF_CHECKED } else { 0 }, i + 1, wide(rule.name()).as_ptr());
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let who = who(title);
    let known = !who.is_empty() && r.words.iter().any(|w| w.eq_ignore_ascii_case(&who));
    if !who.is_empty() && !who.eq_ignore_ascii_case(app) {
        let label = tf!("Всегда показывать от «{}»", "Always show from \"{}\"", pt: "Sempre avisar de “{}”", es: "Avisar siempre de «{}»", zh: "始终显示来自“{}”的通知", tw: "一律顯示來自「{}」的通知", ja: "「{}」からは常に表示", de: "Immer anzeigen von „{}“", fr: "Toujours afficher de « {} »", uk: "Завжди показувати від «{}»", pl: "Zawsze pokazuj od „{}”", who);
        AppendMenuW(menu, MF_STRING | if known { MF_CHECKED } else { 0 }, FROM, wide(&label).as_ptr());
    }
    AppendMenuW(menu, MF_STRING, LIST, wide(t!("Все программы…", "All apps…", pt: "Todos os apps…", es: "Todas las apps…", zh: "所有应用…", tw: "所有應用程式…", ja: "すべてのアプリ…", de: "Alle Apps…", fr: "Toutes les applications…", uk: "Усі програми…", pl: "Wszystkie aplikacje…")).as_ptr());
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    i18n::style::menus();
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hw, null()) as usize;
    DestroyMenu(menu);
    match cmd {
        0 => return,
        FROM => _ = rules::edit(|r| {
            if known { r.words.retain(|w| !w.eq_ignore_ascii_case(&who)) } else { r.add_word(&who) }
            true
        }),
        LIST => return open_list(),
        i => if let Some(&rule) = Rule::ALL.get(i - 1) { _ = rules::edit(|r| { r.set(id, app, rule); true }); },
    }
    winrust_common::quiet::tell();
}

/// The person of a title such as "Ana (Team)" or "Ana • 2 messages": the part before what stands in brackets or after a dot.
fn who(title: &str) -> String {
    title.split(['(', '[', '•', '·', '|', ':', ',', ';']).next().unwrap_or_default().trim().chars().take(40).collect()
}

/// WinRust Settings at the page with all of them.
fn open_list() {
    if let Some(exe) = winrust_settings() { i18n::launch::executable_args(&exe, &["topbar", "notices"]); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_person_is_the_start_of_the_title() {
        assert_eq!(["Ana", "Ana Lima (Equipe)", "Ana • 2 mensagens", "Equipe: Ana", "(3) Chat"].map(who), ["Ana", "Ana Lima", "Ana", "Equipe", ""].map(String::from));
    }
}
