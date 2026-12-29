//! The "Bar themes" page: a whole look in one click, the user's own ones, and how much shows through each surface.

use super::sections::{ch, ch_h};
use super::{read_opt, reload_topbar, write_opt};
use crate::*;
use winrust_common::bar_presets::{self as bp, Ready};
use winrust_common::explorer_look as folders;
use winrust_common::style as st;

/// How solid, percent. The files hold it and one; the bar's own opacity is a plain number.
const SOLID: [u8; 13] = [100, 95, 90, 85, 80, 70, 60, 50, 40, 30, 20, 10, 0];
/// Texts of panels and cards stay readable down to this when everything is set at once.
const LEAST: u8 = 40;
const PANELS: &str = "topbar-panel-opacity.txt";
const CARDS: &str = "topbar-notice-opacity.txt";
pub(super) const STRIP: &str = "topbar-menu-bar-opacity.txt";

fn names(r: Ready) -> (&'static str, &'static str) {
    match r {
        Ready::Mac => ("macOS", t!("Док внизу, строка меню вверху, уведомления справа вверху", "Dock at the bottom, menu bar on top, notifications at the top right", pt: "Dock embaixo, barra de menus em cima, avisos no canto superior direito", es: "Dock abajo, barra de menús arriba, avisos arriba a la derecha", zh: "底部程序坞，顶部菜单栏，通知在右上角", tw: "底部 Dock，頂端選單列，通知在右上角")),
        Ready::Win11 => ("Windows 11", t!("Всё по центру, лёгкая прозрачность", "Everything centered, slightly see-through", pt: "Tudo no centro, levemente transparente", es: "Todo centrado, algo transparente", zh: "全部居中，略微透明", tw: "全部置中，略微透明")),
        Ready::Win10 => ("Windows 10", t!("Пуск слева, широкий поиск, тонкая полоса", "Start at the left, wide search, thin bar", pt: "Iniciar à esquerda, pesquisa larga, barra fina", es: "Inicio a la izquierda, búsqueda ancha, barra fina", zh: "开始在左侧，宽搜索框，细任务栏", tw: "開始在左側，寬搜尋框，細工作列")),
        Ready::Deepin => ("Deepin", t!("Парящий док с крупными значками, всё полупрозрачное", "Floating dock with large icons, everything see-through", pt: "Dock flutuante com ícones grandes, tudo translúcido", es: "Dock flotante con iconos grandes, todo translúcido", zh: "悬浮程序坞，大图标，全部半透明", tw: "浮動 Dock，大圖示，全部半透明")),
        Ready::Gnome => ("Linux (Ubuntu)", t!("Док слева, полоса с часами вверху", "Dock at the left, a strip with the clock on top", pt: "Dock à esquerda, faixa com relógio em cima", es: "Dock a la izquierda, franja con el reloj arriba", zh: "左侧程序坞，顶部时钟栏", tw: "左側 Dock，頂端時鐘列")),
        Ready::Light => (t!("Минимум", "Minimal", pt: "Minimalista", es: "Minimalista", zh: "极简", tw: "極簡"), t!("Только значки, без фона, поиска и лишних кнопок", "Only icons: no background, search or extra buttons", pt: "Só ícones: sem fundo, pesquisa nem botões extras", es: "Solo iconos: sin fondo, búsqueda ni botones extra", zh: "仅图标：无背景、搜索和多余按钮", tw: "僅圖示：無背景、搜尋和多餘按鈕")),
    }
}

fn apply_word() -> String {
    t!("Применить", "Apply", ar: "تطبيق", zh: "应用", tw: "套用", es: "Aplicar", ja: "適用", pt: "Aplicar", uk: "Застосувати", fr: "Appliquer", de: "Anwenden", tr: "Uygula", pl: "Zastosuj").into()
}

fn mine_name(n: &str) -> String { tf!("Моя тема {}", "My theme {}", pt: "Meu tema {}", es: "Mi tema {}", zh: "我的主题 {}", tw: "我的佈景主題 {}", n) }

pub(super) fn rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    let hinted = |r: Row, h: &str| Row::Hint(Box::new(r), h.into());
    let mut v = vec![head(t!("Готовые темы", "Ready themes", pt: "Temas prontos", es: "Temas listos", zh: "现成主题", tw: "現成佈景主題"))];
    for (i, &r) in bp::READY.iter().enumerate() {
        let (name, hint) = names(r);
        let word = if bp::is_on(r) { t!("Сейчас", "In use", pt: "Em uso", es: "En uso", zh: "使用中", tw: "使用中").into() } else { apply_word() };
        v.push(hinted(Row::Item(name.into(), word, Cmd::BarAction(50 + i as u8)), hint));
    }
    if bp::can_undo() {
        v.push(hinted(Row::Item(t!("Вернуть, как было", "Back to how it was", pt: "Voltar como estava", es: "Volver a como estaba", zh: "恢复原样", tw: "恢復原樣").into(), String::new(), Cmd::BarAction(8)),
            t!("Вид до готовой темы: положение, размер, цвета и прозрачность", "The look before the ready theme: place, size, colors and opacity", pt: "O visual antes do tema pronto: posição, tamanho, cores e transparência", es: "El aspecto anterior al tema: posición, tamaño, colores y transparencia", zh: "应用主题之前的外观：位置、大小、颜色和透明度", tw: "套用主題之前的外觀：位置、大小、色彩和透明度")));
    }
    v.push(head(t!("Мои темы", "My themes", pt: "Meus temas", es: "Mis temas", zh: "我的主题", tw: "我的佈景主題")));
    v.push(hinted(Row::Item(t!("Сохранить то, что сейчас", "Save what is on screen now", pt: "Salvar como está agora", es: "Guardar lo que hay ahora", zh: "保存当前外观", tw: "儲存目前外觀").into(), String::new(), Cmd::BarAction(9)),
        t!("Обе панели: положение, размер, цвета, прозрачность и уведомления", "Both bars: place, size, colors, opacity and notifications", pt: "As duas barras: posição, tamanho, cores, transparência e avisos", es: "Ambas barras: posición, tamaño, colores, transparencia y avisos", zh: "两条栏：位置、大小、颜色、透明度和通知", tw: "兩條列：位置、大小、色彩、透明度和通知")));
    let mine = bp::mine();
    for (i, (n, _)) in mine.iter().enumerate() { v.push(Row::Item(mine_name(n), apply_word(), Cmd::BarAction(60 + i as u8))); }
    if let Some((n, _)) = mine.last() {
        v.push(Row::Item(tf!("Удалить «Моя тема {}»", "Delete \"My theme {}\"", pt: "Apagar \"Meu tema {}\"", es: "Eliminar \"Mi tema {}\"", zh: "删除“我的主题 {}”", tw: "刪除「我的佈景主題 {}」", n), String::new(), Cmd::BarAction(69 + mine.len() as u8)));
    }
    v.extend([
        head(t!("Прозрачность", "Transparency", pt: "Transparência", es: "Transparencia", zh: "透明度", tw: "透明度")),
        ch_h::<131>(t!("Всё сразу", "Everything at once", pt: "Tudo de uma vez", es: "Todo a la vez", zh: "全部一起", tw: "全部一起"),
            t!("100 % - сплошной фон, 0 % - виден только рабочий стол. Панели и уведомления остаются не ниже 40 %", "100 % is solid, 0 % shows the desktop. Panels and notifications stay at 40 % or more", pt: "100 % é sólido, 0 % mostra a área de trabalho. Painéis e avisos ficam com 40 % ou mais", es: "100 % es sólido, 0 % deja ver el escritorio. Paneles y avisos no bajan del 40 %", zh: "100% 为不透明，0% 显示桌面。面板和通知不低于 40%", tw: "100% 為不透明，0% 顯示桌面。面板和通知不低於 40%")),
        ch::<135>(t!("Панель задач", "Taskbar", pt: "Barra de baixo", es: "Barra de tareas", zh: "任务栏", tw: "工作列")),
        ch::<121>(t!("Строка меню вверху", "Menu bar on top", pt: "Barra do topo", es: "Barra superior", zh: "顶部菜单栏", tw: "頂端選單列")),
        ch_h::<132>(t!("Панели, меню и подсказки", "Panels, menus and tips", pt: "Painéis, menus e dicas", es: "Paneles, menús y sugerencias", zh: "面板、菜单和提示", tw: "面板、選單和提示"),
            t!("В стиле Oxid своё стекло: см. его настройки", "The Oxid style has its own glass: see its settings", pt: "O estilo Oxid tem vidro próprio: veja as opções dele", es: "El estilo Oxid tiene su propio cristal: mira sus ajustes", zh: "Oxid 风格有自己的玻璃效果，请见其设置", tw: "Oxid 風格有自己的玻璃效果，請見其設定")),
        ch::<133>(t!("Уведомления", "Notifications", pt: "Notificações", es: "Notificaciones", zh: "通知", tw: "通知")),
        head(t!("Файлы (rust-explorer)", "File manager (rust-explorer)", pt: "Explorador de arquivos (rust-explorer)", es: "Explorador de archivos (rust-explorer)", zh: "文件管理器 (rust-explorer)", tw: "檔案管理員 (rust-explorer)")),
        ch_h::<136>(t!("Внешний вид", "Appearance", pt: "Aparência", es: "Apariencia", zh: "外观", tw: "外觀"),
            t!("Боковая панель, углы, цвета и выделение", "Side pane, corners, colors and selection", pt: "Painel lateral, cantos, cores e seleção", es: "Panel lateral, esquinas, colores y selección", zh: "侧栏、圆角、颜色和选中项", tw: "側邊欄、圓角、色彩和選取項目")),
        ch_h::<138>(t!("Кнопки окна", "Window buttons", pt: "Botões da janela", es: "Botones de la ventana", zh: "窗口按钮", tw: "視窗按鈕"),
            t!("Закрыть, свернуть и развернуть: во всех окнах WinRust", "Close, minimize and maximize, in all WinRust windows", pt: "Fechar, minimizar e maximizar, em todas as janelas do WinRust", es: "Cerrar, minimizar y maximizar, en todas las ventanas de WinRust", zh: "关闭、最小化和最大化，适用于所有 WinRust 窗口", tw: "關閉、最小化和最大化，適用於所有 WinRust 視窗")),
        ch::<137>(t!("Непрозрачность окна", "Window opacity", pt: "Opacidade da janela", es: "Opacidad de la ventana", zh: "窗口不透明度", tw: "視窗不透明度")),
    ]);
    v
}

fn like_bar() -> String { t!("Как у панели", "Follow taskbar", ar: "مثل شريط المهام", ja: "タスクバーに合わせる", pt: "Seguir a barra", zh: "跟随任务栏", es: "Seguir la barra", tw: "與工作列相同").into() }

/// The list of percents with `now` in it, wherever it stands; `first` is what a file without a number means.
fn percents(first: Option<String>, now: Option<u8>) -> (Vec<String>, Option<usize>) {
    let shift = first.is_some() as usize;
    let mut v: Vec<String> = first.into_iter().chain(SOLID.iter().map(|p| format!("{p} %"))).collect();
    let at = match now {
        None => Some(0),
        Some(p) => Some(SOLID.iter().position(|s| *s == p).map_or_else(|| { v.push(format!("{p} %")); v.len() - 1 }, |i| i + shift)),
    };
    (v, at)
}

fn saved(file: &str) -> Option<u8> { read_opt(file).checked_sub(1).map(|p| p.min(100) as u8) }

/// The one number of all surfaces, or None when they differ.
fn together(bar: u8, strip: Option<u8>, panels: u8, cards: Option<u8>) -> Option<u8> {
    let low = bar.max(LEAST);
    (strip.unwrap_or(bar) == bar && panels == low && cards.unwrap_or(bar) == low).then_some(bar)
}

pub(super) fn choices(id: u8) -> Option<(Vec<String>, Option<usize>)> {
    let panels = saved(PANELS).unwrap_or(100);
    Some(match id {
        121 => percents(Some(like_bar()), saved(STRIP)),
        131 => match together(st::bar_opacity(), saved(STRIP), panels, saved(CARDS)) {
            Some(p) => percents(None, Some(p)),
            None => {
                let mut l = percents(None, Some(100)).0;
                l.push(t!("По-разному", "Different", pt: "Cada um diferente", es: "Cada uno distinto", zh: "各不相同", tw: "各不相同").into());
                let last = l.len() - 1;
                (l, Some(last))
            }
        },
        132 => percents(None, Some(panels)),
        133 => percents(Some(like_bar()), saved(CARDS)),
        135 => percents(None, Some(st::bar_opacity())),
        136 => (folders::LOOKS.map(|l| l.title().to_string()).to_vec(), folders::LOOKS.iter().position(|&l| l == folders::look())),
        137 => (folders::OPACITIES.map(|p| format!("{p} %")).to_vec(), folders::OPACITIES.iter().position(|&p| p == folders::opacity())),
        138 => (folders::BUTTONS.map(|b| b.title().to_string()).to_vec(), folders::BUTTONS.iter().position(|&b| b == folders::buttons())),
        _ => return None,
    })
}

pub(super) fn choose(id: u8, i: usize) -> bool {
    let plus = |p: u8| p as u32 + 1;
    match id {
        121 | 133 => {
            let file = if id == 121 { STRIP } else { CARDS };
            if i == 0 { write_opt(file, 0, 0) } else if let Some(&p) = SOLID.get(i - 1) { write_opt(file, plus(p), 0) }
        }
        131 => if let Some(&p) = SOLID.get(i) {
            let low = p.max(LEAST);
            write_opt(STRIP, plus(p), 0);
            write_opt(PANELS, if low == 100 { 0 } else { plus(low) }, 0);
            write_opt(CARDS, plus(low), 0);
            set_bar(p);
        },
        132 => if let Some(&p) = SOLID.get(i) { write_opt(PANELS, if p == 100 { 0 } else { plus(p) }, 0) },
        135 => if let Some(&p) = SOLID.get(i) { set_bar(p) },
        136..=138 => {
            let saved = match id {
                136 => folders::LOOKS.get(i).map(|&l| folders::set_look(l)),
                137 => folders::OPACITIES.get(i).map(|&p| folders::set_opacity(p)),
                _ => folders::BUTTONS.get(i).map(|&b| folders::set_buttons(b)),
            };
            if saved.is_some_and(|r| r.is_err()) { crate::look::write_denied_note(); }
            st::broadcast();
        }
        _ => return false,
    }
    true
}

fn set_bar(p: u8) {
    if st::try_set_bar_opacity(p).is_err() { crate::look::write_denied_note(); }
    st::broadcast();
    reload_topbar(0);
}

/// The page's buttons: ready themes, back, save, apply and delete one of the user's.
pub(super) fn act(id: u8) -> Option<String> {
    let done = |ok: bool| { if ok { reload_topbar(0); } else { crate::look::write_denied_note(); } };
    match id {
        8 => done(bp::undo()),
        9 => return Some(match bp::save_mine() {
            Some(n) => tf!("Сохранено: Моя тема {}", "Saved: My theme {}", pt: "Salvo: Meu tema {}", es: "Guardado: Mi tema {}", zh: "已保存：我的主题 {}", tw: "已儲存：我的佈景主題 {}", n),
            None => t!("Можно сохранить не больше 8 тем", "Up to 8 themes can be saved", pt: "Dá para salvar até 8 temas", es: "Se pueden guardar hasta 8 temas", zh: "最多可保存 8 个主题", tw: "最多可儲存 8 個佈景主題").into(),
        }),
        50..=55 => if let Some(r) = bp::READY.get(id as usize - 50) { done(bp::switch(&r.look())) },
        60..=67 => if let Some((_, l)) = bp::mine().get(id as usize - 60) { done(bp::switch(l)) },
        70..=77 => { bp::drop_mine(id as usize - 70); }
        _ => {}
    }
    None
}

#[test]
fn everything_at_once_is_known_again() {
    assert_eq!(together(70, Some(70), 70, Some(70)), Some(70));
    assert_eq!(together(10, Some(10), 40, Some(40)), Some(10));
    assert_eq!(together(10, Some(20), 40, Some(40)), None);
    assert_eq!(together(100, None, 100, None), Some(100), "nothing chosen: all follow the solid bar");
    assert_eq!(percents(None, Some(85)).1, Some(3));
    let (l, at) = percents(Some("x".into()), Some(33));
    assert_eq!(l[at.unwrap()], "33 %");
    assert_eq!(percents(Some("x".into()), None).1, Some(0));
}
