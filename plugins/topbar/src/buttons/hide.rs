//! Hiding the buttons in front of the apps: a right click on one hides it, and "Bar buttons" in the bar's menu has them all.

use super::*;

pub(crate) const HIDEABLE: [i32; 4] = [GEAR, SEARCH, TASKVIEW, TRASH];

/// What the button is called here and in the bar's settings.
pub(crate) fn label(key: i32) -> &'static str {
    match key {
        GEAR => t!("Шестерёнка", "Settings gear", ar: "ترس الإعدادات", ja: "設定の歯車", pt: "Engrenagem", zh: "设置齿轮", es: "Engranaje de configuración", de: "Zahnrad für Einstellungen", fr: "Engrenage des paramètres", tr: "Ayar dişlisi", tw: "設定齒輪圖示", ko: "설정 톱니바퀴", uk: "Шестірня", pl: "Koło zębate ustawień"),
        SEARCH => t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisa", zh: "搜索", es: "Buscar", de: "Suche", fr: "Recherche", tr: "Ara", tw: "搜尋", ko: "검색", uk: "Пошук", pl: "Szukaj"),
        TASKVIEW => t!("Представление задач", "Task View", ar: "عرض المهام", ja: "タスク ビュー", pt: "Visão de Tarefas", zh: "任务视图", es: "Vista de tareas", de: "Aufgabenansicht", fr: "Affichage des tâches", tr: "Görev Görünümü", tw: "工作檢視", ko: "작업 보기", uk: "Подання завдань", pl: "Widok zadań"),
        _ => t!("Корзина на панели", "Recycle Bin button", ar: "زر سلة المحذوفات", ja: "ごみ箱ボタン", pt: "Botão da Lixeira", zh: "回收站按钮", es: "Botón de la Papelera", de: "Papierkorb-Schaltfläche", fr: "Bouton Corbeille", tr: "Geri Dönüşüm Kutusu düğmesi", tw: "資源回收筒按鈕", ko: "휴지통 버튼", uk: "Кошик на панелі", pl: "Przycisk Kosza"),
    }
}

/// On the bar now, in the style it wears.
fn shown(key: i32) -> bool {
    match key {
        GEAR => opt(Opt::NoGear) == 0,
        SEARCH => search_state().0,
        TASKVIEW => taskview_shown(),
        _ => opt(Opt::RecycleBin) != 0,
    }
}

/// The option of a button and its value for `on`: all but the bin's say that it is hidden.
fn value(key: i32, on: bool) -> (Opt, u32) {
    match key {
        GEAR => (Opt::NoGear, u32::from(!on)),
        SEARCH => (Opt::NoSearch, u32::from(!on)),
        TASKVIEW => (Opt::NoTaskView, u32::from(!on)),
        _ => (Opt::RecycleBin, u32::from(on)),
    }
}

unsafe fn show(key: i32, on: bool) {
    let (o, v) = value(key, on);
    set_opt(o, v);
    settings::relook(true);
}

pub(crate) unsafe fn hide(key: i32) { show(key, false); }

/// The row that hides the button under the pointer.
pub(crate) fn hide_row() -> fly::MItem {
    fly::MItem::new(t!("Скрыть эту кнопку", "Hide this button", ar: "إخفاء هذا الزر", ja: "このボタンを隠す", pt: "Esconder este botão", zh: "隐藏此按钮", es: "Ocultar este botón", de: "Diese Schaltfläche ausblenden", fr: "Masquer ce bouton", tr: "Bu düğmeyi gizle", tw: "隱藏此按鈕", ko: "이 단추 숨기기", uk: "Приховати цю кнопку", pl: "Ukryj ten przycisk"))
}

/// The buttons that this style of the bar has: the macOS dock only knows search and Task View.
fn known(dock: bool) -> &'static [i32] {
    if dock { &HIDEABLE[1..3] } else { &HIDEABLE }
}

/// Every button, marked when it is on the bar; the one clicked is hidden or comes back. `key`: the button under the pointer,
/// which gets its own row on top.
pub(crate) unsafe fn menu(cx: i32, key: Option<i32>) {
    let keys = known(mac_dock());
    let mut items: Vec<fly::MItem> = key.map(|_| hide_row()).into_iter().collect();
    let first = items.len();
    items.extend(keys.iter().map(|&k| fly::MItem::new(label(k)).on(shown(k))));
    if first > 0 { items[first].sep = true; }
    fly::menu(cx, None, items, move |i| match (key, i.checked_sub(first)) {
        (Some(k), None) => hide(k),
        (_, Some(at)) => if let Some(&k) = keys.get(at) { show(k, !shown(k)) },
        _ => {}
    });
}

/// Search on the bar of another monitor has a switch of its own.
pub(crate) unsafe fn second_search(cx: i32) {
    fly::menu(cx, None, vec![hide_row()], |_| {
        set_opt(Opt::SecondNoSearch, 1);
        settings::relook(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_button_is_hidden_by_its_own_option() {
        for (key, option, hidden, there) in [(GEAR, Opt::NoGear, 1, 0), (SEARCH, Opt::NoSearch, 1, 0), (TASKVIEW, Opt::NoTaskView, 1, 0), (TRASH, Opt::RecycleBin, 0, 1)] {
            let (o, v) = value(key, false);
            assert_eq!((o as usize, v), (option as usize, hidden));
            assert_eq!(value(key, true).1, there);
        }
        let names = HIDEABLE.map(label);
        assert!((0..names.len()).all(|i| !names[i].is_empty() && !names[..i].contains(&names[i])));
        assert_eq!(known(true), [SEARCH, TASKVIEW]);
    }
}
