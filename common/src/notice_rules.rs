//! What may notify, app by app: everything, only who wrote, nothing, or even while "Do not disturb" is on; and the people
//! and words that always come through. `%APPDATA%\WinRust\notice-apps.txt`, a line each: `app<TAB>rule<TAB>id<TAB>name` or
//! `word<TAB>text`. The bar adds an app when it first notifies, WinRust Settings and the card's menu change the rule.

use std::path::PathBuf;

/// The list keeps this many apps; the oldest without a rule of its own goes first.
const MAX_APPS: usize = 64;
const MAX_WORDS: usize = 32;
/// The id of a program that notifies from the tray, which has only a name.
pub const TRAY: &str = "tray:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    #[default]
    All,
    Title,
    Mute,
    Always,
}

impl Rule {
    pub const ALL: [Rule; 4] = [Rule::All, Rule::Title, Rule::Mute, Rule::Always];

    fn key(self) -> &'static str {
        match self { Rule::All => "all", Rule::Title => "title", Rule::Mute => "mute", Rule::Always => "always" }
    }

    fn read(s: &str) -> Rule {
        Rule::ALL.into_iter().find(|r| r.key() == s.trim()).unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Rule::All => crate::t!("Обычно", "Normal", pt: "Normal", es: "Normal", zh: "正常", tw: "正常", ja: "標準", de: "Normal", fr: "Normal", uk: "Звичайно", pl: "Normalnie"),
            Rule::Title => crate::t!("Только кто пишет", "Only who wrote", pt: "Só quem mandou", es: "Solo quién escribe", zh: "仅显示发送者", tw: "僅顯示傳送者", ja: "送信者のみ", de: "Nur wer schreibt", fr: "Seulement l’expéditeur", uk: "Лише хто пише", pl: "Tylko kto pisze"),
            Rule::Mute => crate::t!("Не показывать", "Muted", pt: "Silenciado", es: "Silenciado", zh: "不显示", tw: "不顯示", ja: "表示しない", de: "Stumm", fr: "Muet", uk: "Не показувати", pl: "Wyciszone"),
            Rule::Always => crate::t!("Всегда, даже в «Не беспокоить»", "Always, even in do not disturb", pt: "Sempre, até no não incomodar", es: "Siempre, incluso en no molestar", zh: "始终显示，包括勿扰时", tw: "一律顯示，包括勿擾時", ja: "応答不可でも常に表示", de: "Immer, auch bei „Nicht stören“", fr: "Toujours, même en « Ne pas déranger »", uk: "Завжди, навіть у «Не турбувати»", pl: "Zawsze, nawet w „Nie przeszkadzać”"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub rule: Rule,
}

/// What is shown of one notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub text: bool,
    /// It comes while "Do not disturb" is on too.
    pub through: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub apps: Vec<App>,
    /// People and words, as typed.
    pub words: Vec<String>,
}

/// One line, one field: the file's own separators do not get into it.
fn field(s: &str) -> String {
    s.split(|c: char| c.is_control()).map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// `word` stands in `text` as a word of its own ("Ana" is not in "banana"), in any case.
fn says(text: &str, word: &str) -> bool {
    let (text, word) = (text.to_lowercase(), word.to_lowercase());
    // Chinese and Japanese put no spaces between words
    let spaced = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() || !(c.is_ascii() || ('\u{80}'..'\u{2E80}').contains(&c)));
    !word.is_empty() && text.match_indices(&word).any(|(i, m)| spaced(text[..i].chars().next_back()) && spaced(text[i + m.len()..].chars().next()))
}

impl Rules {
    pub fn parse(text: &str) -> Rules {
        let mut r = Rules::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let mut f = line.split('\t');
            match (f.next(), f.next(), f.next()) {
                (Some("app"), Some(rule), Some(id)) if !id.is_empty() && r.apps.len() < MAX_APPS && r.at(id).is_none() => {
                    r.apps.push(App { id: id.into(), name: f.next().unwrap_or(id).into(), rule: Rule::read(rule) });
                }
                (Some("word"), Some(w), None) => r.add_word(w),
                _ => {}
            }
        }
        r
    }

    pub fn encode(&self) -> String {
        let apps = self.apps.iter().map(|a| format!("app\t{}\t{}\t{}\r\n", a.rule.key(), a.id, a.name));
        apps.chain(self.words.iter().map(|w| format!("word\t{w}\r\n"))).collect()
    }

    fn at(&self, id: &str) -> Option<usize> { self.apps.iter().position(|a| a.id.eq_ignore_ascii_case(id)) }

    pub fn rule(&self, id: &str) -> Rule { self.at(id).map_or(Rule::All, |i| self.apps[i].rule) }

    /// An app that notified is on the list from now on. True when that is new.
    pub fn meet(&mut self, id: &str, name: &str) -> bool {
        let (id, name) = (field(id), field(name));
        if id.is_empty() || self.at(&id).is_some() { return false; }
        if self.apps.len() >= MAX_APPS {
            let Some(old) = self.apps.iter().position(|a| a.rule == Rule::All) else { return false };
            self.apps.remove(old);
        }
        self.apps.push(App { name: if name.is_empty() { id.clone() } else { name }, id, rule: Rule::All });
        true
    }

    pub fn set(&mut self, id: &str, name: &str, rule: Rule) {
        self.meet(id, name);
        if let Some(i) = self.at(&field(id)) { self.apps[i].rule = rule; }
    }

    pub fn add_word(&mut self, w: &str) {
        let w = field(w);
        if !w.is_empty() && self.words.len() < MAX_WORDS && !self.words.iter().any(|x| x.to_lowercase() == w.to_lowercase()) { self.words.push(w); }
    }

    /// The words of a field where commas stand between them.
    pub fn set_words(&mut self, typed: &str) {
        self.words.clear();
        typed.split([',', ';', '，', '、']).for_each(|w| self.add_word(w));
    }

    pub fn words_line(&self) -> String { self.words.join(", ") }

    /// Something may come while "Do not disturb" is on.
    pub fn any_through(&self) -> bool { !self.words.is_empty() || self.apps.iter().any(|a| a.rule == Rule::Always) }

    /// What to show of a notification; None = nothing. A person or word on the list wins over the app's rule.
    pub fn decide(&self, id: &str, title: &str, body: &str, quiet: bool) -> Option<Shown> {
        if self.words.iter().any(|w| says(title, w) || says(body, w)) { return Some(Shown { text: true, through: true }); }
        match self.rule(id) {
            Rule::Always => Some(Shown { text: true, through: true }),
            _ if quiet => None,
            Rule::All => Some(Shown { text: true, through: false }),
            Rule::Title => Some(Shown { text: false, through: false }),
            Rule::Mute => None,
        }
    }
}

pub fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"WinRust\notice-apps.txt"))
}

pub fn load() -> Rules {
    path().and_then(|p| std::fs::read_to_string(p).ok()).map(|s| Rules::parse(&s)).unwrap_or_default()
}

/// Reads the list, changes it and writes it back in one piece, so that a reader never sees half of it. `change` says
/// whether there is something to write.
pub fn edit(change: impl FnOnce(&mut Rules) -> bool) -> Rules {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(p) = path() else { return Rules::default() };
    let mut r = match std::fs::read_to_string(&p) {
        Ok(s) => Rules::parse(&s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Rules::default(),
        Err(_) => return Rules::default(), // it cannot be read now: writing would lose what it holds
    };
    if change(&mut r) {
        let _ = p.parent().map(std::fs::create_dir_all);
        let new = p.with_extension(format!("{}.new", std::process::id()));
        if std::fs::write(&new, r.encode()).and_then(|_| std::fs::rename(&new, &p)).is_err() { let _ = std::fs::remove_file(&new); }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_goes_through_the_file() {
        let mut r = Rules::default();
        assert!(r.meet("App!1", "Chat\tteam\r\n"));
        assert!(!r.meet("app!1", "again"));
        r.set("App!1", "", Rule::Always);
        r.set("Mail", "Mail", Rule::Mute);
        r.set_words("Ana, , ana; chefe");
        assert_eq!((r.apps[0].name.as_str(), r.words_line().as_str()), ("Chat team", "Ana, chefe"));
        assert_eq!(Rules::parse(&r.encode()), r);
        assert_eq!(Rules::parse("app\tnew rule\tX\nbroken\nword\n").apps, [App { id: "X".into(), name: "X".into(), rule: Rule::All }]);
    }

    #[test]
    fn the_rule_and_the_important_people_decide() {
        let mut r = Rules::default();
        r.set("mute", "", Rule::Mute);
        r.set("title", "", Rule::Title);
        r.set("always", "", Rule::Always);
        let (full, plain, title) = (Shown { text: true, through: true }, Shown { text: true, through: false }, Shown { text: false, through: false });
        for (id, by_day, quiet) in [("new", Some(plain), None), ("mute", None, None), ("title", Some(title), None), ("always", Some(full), Some(full))] {
            assert_eq!((r.decide(id, "Ana", "oi", false), r.decide(id, "Ana", "oi", true)), (by_day, quiet), "{id}");
        }
        r.add_word("ana");
        assert_eq!(r.decide("mute", "Ana Lima", "oi", true), Some(full));
        assert_eq!(r.decide("mute", "Banana", "semana", true), None);
        assert_eq!(r.decide("mute", "Equipe", "a ANA: chegou", true), Some(full));
    }

    #[test]
    fn a_name_is_found_as_a_word() {
        assert!(says("José: olá", "josé") && says("王小明发来消息", "王小明") && !says("joséfa", "josé"));
    }

    #[test]
    fn a_full_list_drops_an_app_without_a_rule() {
        let mut r = Rules::default();
        r.set("keep", "", Rule::Mute);
        for i in 0..MAX_APPS { r.meet(&format!("a{i}"), ""); }
        assert_eq!((r.apps.len(), r.rule("keep"), r.at("a0"), r.at("a63").is_some()), (MAX_APPS, Rule::Mute, None, true));
    }
}
