//! App by app on the "Notifications" page: what each may show, and who always comes through (`winrust_common::notice_rules`).

use crate::*;
use winrust_common::notice_rules::{self as rules, App, Rule};

/// The apps in the order of the page: those with a rule of their own first, then by name.
fn sorted(mut apps: Vec<App>) -> Vec<App> {
    apps.sort_by_cached_key(|a| (a.rule == Rule::All, a.name.to_lowercase()));
    apps
}

pub(super) fn rows() -> Vec<Row> {
    let r = rules::load();
    let head = |s: &str| Row::Header(s.into());
    let who = if r.words.is_empty() {
        t!("Никто", "Nobody", pt: "Ninguém", es: "Nadie", zh: "无", tw: "無", ja: "なし", de: "Niemand", fr: "Personne", uk: "Ніхто", pl: "Nikt").to_string()
    } else { r.words_line() };
    let mut v = vec![
        head(t!("Важные люди и слова", "Important people and words", pt: "Pessoas e palavras importantes", es: "Personas y palabras importantes", zh: "重要的人和词语", tw: "重要的人與字詞", ja: "大切な人と言葉", de: "Wichtige Personen und Wörter", fr: "Personnes et mots importants", uk: "Важливі люди та слова", pl: "Ważne osoby i słowa")),
        Row::Hint(Box::new(Row::Item(t!("Всегда показывать", "Always show", pt: "Sempre avisar", es: "Avisar siempre", zh: "始终显示", tw: "一律顯示", ja: "常に表示", de: "Immer anzeigen", fr: "Toujours afficher", uk: "Завжди показувати", pl: "Zawsze pokazuj").into(), who, Cmd::NoticeWords)),
            t!("Видны даже в «Не беспокоить» и от отключённой программы", "Shown even in do not disturb and from a muted app", pt: "Aparece até no “não incomodar” e de um app silenciado", es: "Aparece incluso en no molestar y de una app silenciada", zh: "包含这些姓名或词语的通知即使在勿扰模式或应用已静音时也会显示", tw: "包含這些姓名或字詞的通知即使在勿擾模式或應用程式已靜音時也會顯示").into()),
        head(t!("По программам", "App by app", pt: "Por aplicativo", es: "Por aplicación", zh: "按应用", tw: "依應用程式", ja: "アプリごと", de: "Pro App", fr: "Par application", uk: "За програмами", pl: "Według aplikacji")),
    ];
    if r.apps.is_empty() {
        v.push(Row::Info(t!("Программа появится здесь после первого уведомления", "An app is listed here after its first notification", pt: "O app aparece aqui depois da primeira notificação dele", es: "La app aparece aquí después de su primera notificación", zh: "应用首次发送通知后会出现在这里", tw: "應用程式首次傳送通知後會出現在這裡").into(), String::new()));
    }
    v.extend(sorted(r.apps).into_iter().map(|a| Row::Item(a.name.clone(), a.rule.name().into(), Cmd::NoticeApp(a.id, a.name))));
    v
}

pub(crate) fn set_words(typed: &str) {
    rules::edit(|r| { r.set_words(typed); true });
    winrust_common::quiet::tell();
}

/// The four choices, at the pointer. True when one was picked.
pub(crate) unsafe fn ask(hwnd: HWND, id: &str, name: &str) -> bool {
    unsafe {
        let now = rules::load().rule(id);
        let m = CreatePopupMenu();
        for (i, r) in Rule::ALL.into_iter().enumerate() {
            AppendMenuW(m, MF_STRING | if r == now { MF_CHECKED } else { 0 }, i + 1, wide(r.name()).as_ptr());
        }
        let mut pt: POINT = std::mem::zeroed();
        GetCursorPos(&mut pt);
        winrust_common::style::menus();
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null()) as usize;
        DestroyMenu(m);
        let Some(&rule) = cmd.checked_sub(1).and_then(|i| Rule::ALL.get(i)) else { return false };
        rules::edit(|r| { r.set(id, name, rule); true });
        winrust_common::quiet::tell();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_with_a_rule_come_first() {
        let app = |n: &str, rule| App { id: n.into(), name: n.into(), rule };
        let names: Vec<String> = sorted(vec![app("b", Rule::All), app("z", Rule::Mute), app("A", Rule::All)]).into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["z", "A", "b"]);
    }
}
