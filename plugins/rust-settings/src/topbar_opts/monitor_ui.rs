//! Two choices that only the bar's own settings window had: where an app clicked on a bar opens, and the theme of the system icons.

use super::sections::ch;
use super::{read_opt, write_opt};
use crate::*;

const HERE_FILE: &str = "topbar-open-here.txt"; // 0 as usual, 1 opens on that bar's monitor, 2 brings a running app there too
const ICONS_FILE: &str = "topbar-system-icons.txt"; // its place in ICONS
const ICONS: [&str; 6] = ["Classic", "Lucide", "Fluent", "Rounded", "ItsHover", "Compact"]; // in the order of topbar's status/themes.rs

pub(super) fn here_row() -> Row {
    ch::<150>(t!("Приложение на панели", "Clicking an app on a monitor's bar", ar: "النقر على تطبيق", ja: "バーのアプリをクリック", pt: "Clicar num app da barra", zh: "点击某显示器任务栏上的应用", cs: "Kliknutí na aplikaci na liště", es: "Clic en una app de la barra", de: "Klick auf eine App der Leiste", fr: "Clic sur une app d'une barre", tr: "Çubukta uygulamaya tıklama", tw: "按一下某顯示器工作列上的應用程式", ko: "표시줄에서 앱 클릭", uk: "Клік по програмі на панелі", pl: "Kliknięcie aplikacji na pasku monitora"))
}

pub(super) fn icons_row() -> Row {
    ch::<151>(t!("Системные значки", "System icon theme", ar: "سمة أيقونات النظام", ja: "システムアイコン", pt: "Tema dos ícones do sistema", zh: "系统图标主题", es: "Tema de iconos del sistema", de: "Systemsymbole", fr: "Thème des icônes système", tr: "Sistem simgeleri", tw: "系統圖示主題", ko: "시스템 아이콘 테마", uk: "Тема системних значків", pl: "Motyw ikon systemowych"))
}

pub(super) fn choices(id: u8) -> Option<(Vec<String>, Option<usize>)> {
    let (names, file): (Vec<String>, &str) = match id {
        150 => (vec![
            t!("Обычно", "As usual", ar: "كالمعتاد", ja: "通常どおり", pt: "Como sempre", zh: "照常", cs: "Obvykle", es: "Como siempre", de: "Wie üblich", fr: "Habituel", tr: "Normal", tw: "照常", ko: "평소대로", uk: "Звичайно", pl: "Jak zwykle").into(),
            t!("Открыть здесь", "Open it here", ar: "فتحه هنا", ja: "ここで開く", pt: "Abrir aqui", zh: "在此打开", cs: "Otevřít zde", es: "Abrirla aquí", de: "Hier öffnen", fr: "L'ouvrir ici", tr: "Burada aç", tw: "在此開啟", ko: "여기에서 열기", uk: "Відкрити тут", pl: "Otwórz tutaj").into(),
            t!("Открыть/перенести", "Open or bring it here", ar: "فتحه أو نقله إلى هنا", ja: "開く/ここへ移動", pt: "Abrir ou trazer para cá", zh: "在此打开或移到此处", cs: "Otevřít/přesunout sem", es: "Abrirla o traerla aquí", de: "Öffnen oder herholen", fr: "L'ouvrir ou l'amener ici", tr: "Aç veya buraya getir", tw: "在此開啟或移至此處", ko: "열기/여기로 이동", uk: "Відкрити/перенести", pl: "Otwórz lub przenieś tutaj").into(),
        ], HERE_FILE),
        151 => (ICONS.map(String::from).to_vec(), ICONS_FILE),
        _ => return None,
    };
    let now = read_opt(file) as usize;
    let at = (now < names.len()).then_some(now);
    Some((names, at))
}

pub(super) fn choose(id: u8, i: usize) -> bool {
    let file = match id { 150 => HERE_FILE, 151 => ICONS_FILE, _ => return false };
    write_opt(file, i as u32, 0); // tells the bar
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_themes_are_those_of_the_bar_in_its_order() {
        let bar = include_str!("../../../topbar/src/status/themes.rs");
        let list = &bar[bar.find("NAMES").unwrap()..];
        let list = &list[list.find("= [").unwrap()..list.find("];").unwrap()];
        assert_eq!(list.split('"').skip(1).step_by(2).collect::<Vec<_>>(), ICONS);
    }

    #[test]
    fn both_choices_name_every_value_they_can_have() {
        assert_eq!(choices(150).unwrap().0.len(), 3);
        assert_eq!(choices(151).unwrap().0.len(), ICONS.len());
        assert!(choices(149).is_none());
    }
}
