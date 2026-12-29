//! Another program holds the search shortcut (Alt+Space is a popular one): what opens the search meanwhile, and saying so
//! once instead of at every start.
use crate::*;
use std::path::{Path, PathBuf};
use winrust_common::shortcuts::{self as sc, Action, Shortcut, Table};

const SPACE: u32 = 0x20;
/// Tried in this order.
const STAND_INS: [Shortcut; 3] = [
    Shortcut::new(sc::MOD_CONTROL | sc::MOD_ALT, SPACE),
    Shortcut::new(sc::MOD_CONTROL | sc::MOD_SHIFT, SPACE),
    Shortcut::new(sc::MOD_ALT | sc::MOD_SHIFT, SPACE),
];

/// The first stand-in that `register` gets and that is no shortcut of another action.
pub(super) fn stand_in(table: &Table, mut register: impl FnMut(Shortcut) -> bool) -> Option<Shortcut> {
    STAND_INS.into_iter().find(|&s| !table.contains(&s) && register(s))
}

fn told_file() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("WinRust").join("search-shortcut-taken.txt")
}

/// Whether this shortcut's trouble is news; it is not the next time.
fn first_time(file: &Path, key: &str) -> bool {
    if std::fs::read_to_string(file).is_ok_and(|t| t.trim() == key) { return false; }
    let _ = file.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(file, key);
    true
}

/// Says that the search shortcut belongs to another program, and what opens the search now.
pub(super) fn tell(stand_in: Option<Shortcut>) {
    let key = sc::get(Action::SearchOpen).display();
    if !first_time(&told_file(), &key) { return; }
    let now = stand_in.map(|s| s.display()).or_else(|| Some(sc::get(Action::SearchWinS)).filter(|s| !s.is_none()).map(|s| s.display()));
    let how = match now {
        Some(now) => winrust_common::tf!("Пока поиск открывается по {}.", "For now {} opens the search.", pt: "Por enquanto, {} abre a pesquisa.", es: "Por ahora, {} abre la búsqueda.", zh: "目前可用 {} 打开搜索。", tw: "目前可用 {} 開啟搜尋。", now),
        None => winrust_common::t!("Поиск открывается кнопкой на панели.", "The button on the bar opens the search.", pt: "O botão da barra abre a pesquisa.", es: "El botón de la barra abre la búsqueda.", zh: "可用任务栏上的按钮打开搜索。", tw: "可用工作列上的按鈕開啟搜尋。").to_string(),
    };
    let text = winrust_common::tf!(
        "Сочетание {} уже занято другой программой. {}\n\nДругое сочетание можно выбрать в «Параметрах WinRust», на странице «Горячие клавиши».",
        "{} is already used by another program. {}\n\nYou can pick another shortcut in WinRust Settings, on the Shortcuts page.",
        pt: "{} já é usado por outro programa. {}\n\nPara escolher outro atalho, abra as Configurações do WinRust, na página de atalhos.",
        es: "{} ya lo usa otro programa. {}\n\nPara elegir otro atajo, abre la configuración de WinRust, en la página de atajos.",
        zh: "{} 已被其他程序占用。{}\n\n可在 WinRust 设置的快捷键页面中选择其他快捷键。",
        tw: "{} 已被其他程式使用。{}\n\n可在 WinRust 設定的快速鍵頁面中選擇其他快速鍵。", key, how);
    std::thread::spawn(move || note(&text, MB_ICONINFORMATION));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_free_stand_in_is_used_and_never_another_actions_shortcut() {
        let mut t = sc::defaults();
        assert_eq!(stand_in(&t, |_| true), Some(STAND_INS[0]));
        assert_eq!(stand_in(&t, |s| s != STAND_INS[0]), Some(STAND_INS[1]));
        assert_eq!(stand_in(&t, |_| false), None);
        t[Action::SearchRun as usize] = STAND_INS[0];
        assert_eq!(stand_in(&t, |_| true), Some(STAND_INS[1]));
    }

    #[test]
    fn a_taken_shortcut_is_told_once() {
        let dir = std::env::temp_dir().join(format!("winrust-taken-{}", std::process::id()));
        let f = dir.join("told.txt");
        assert!(first_time(&f, "Alt+Space"));
        assert!(!first_time(&f, "Alt+Space"));
        assert!(first_time(&f, "Win+Q"), "another shortcut is news again");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
