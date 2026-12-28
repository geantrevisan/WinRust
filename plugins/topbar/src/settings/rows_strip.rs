//! Rows of the bar's own settings about the menu bar on top, where notifications appear, what Search opens and see-through panels.
//! WinRust Settings has the full pages ("Menu bar on top", "Themes & transparency").

use super::*;

/// `f`, then the whole bar is laid out again.
fn tb(f: fn()) -> impl Fn() { move || { f(); unsafe { relook(true) } } }

pub(super) fn menu_bar() -> Vec<Row> {
    let on = crate::opt(Opt::MenuBar) != 0;
    let mut v = vec![
        head(t!("Строка меню вверху экрана", "Menu bar at the top of the screen", pt: "Barra de menus no topo da tela", es: "Barra de menús en la parte superior", zh: "屏幕顶部菜单栏", tw: "螢幕頂端選單列")),
        toggle(t!("Показывать строку меню", "Show the menu bar", pt: "Mostrar a barra de menus", es: "Mostrar la barra de menús", zh: "显示菜单栏", tw: "顯示選單列"), on, tb(|| flip(Opt::MenuBar)))
            .hint(t!("Как на Mac: программа впереди, её меню, состояние и часы. Нужна панель не сверху", "Like on a Mac: the app in front, its menus, the status and the clock. The taskbar must not be at the top", pt: "Como no Mac: o app em uso, seus menus, o estado e o relógio. A barra de tarefas não pode estar no topo", es: "Como en Mac: la app activa, sus menús, el estado y el reloj. La barra de tareas no puede estar arriba", zh: "类似 Mac：当前应用、其菜单、状态和时钟。任务栏不能位于顶部", tw: "類似 Mac：目前的應用程式、其選單、狀態和時鐘。工作列不能位於頂端")),
    ];
    if !on { return v; }
    v.extend([
        toggle(t!("Вид как на Mac", "Look like a Mac", pt: "Visual igual ao do macOS", es: "Aspecto como en Mac", zh: "Mac 外观", tw: "Mac 外觀"), crate::opt(Opt::MenuBarLook) != 0, tb(|| flip(Opt::MenuBarLook))),
        toggle(t!("Не повторять на нижней панели", "Do not repeat on the taskbar", pt: "Não repetir na barra de baixo", es: "No repetir en la barra de abajo", zh: "不在任务栏上重复", tw: "不在工作列上重複"), crate::opt(Opt::MenuBarOnce) != 0, tb(|| flip(Opt::MenuBarOnce))),
        toggle(t!("Сеть, звук, батарея и поиск справа", "Network, sound, battery and search at the right", pt: "Rede, som, bateria e pesquisa à direita", es: "Red, sonido, batería y búsqueda a la derecha", zh: "右侧显示网络、声音、电池和搜索", tw: "右側顯示網路、音效、電池和搜尋"), crate::opt(Opt::NoMenuBarStatus) == 0, tb(|| flip(Opt::NoMenuBarStatus)))
            .hint(t!("Процессор, память, сеть и вид: правая кнопка на строке", "Processor, memory, network and look: right-click the bar", pt: "Processador, memória, rede e visual: botão direito na barra do topo", es: "Procesador, memoria, red y aspecto: clic derecho en la barra", zh: "处理器、内存、网络和外观：右键点击菜单栏", tw: "處理器、記憶體、網路和外觀：以右鍵點擊選單列")),
    ]);
    v
}

pub(super) fn search() -> Row {
    choice(t!("Что открывает поиск", "What Search opens", pt: "O que a pesquisa abre", es: "Qué abre la búsqueda", zh: "搜索打开的内容", tw: "搜尋開啟的內容"), &[
        (0u32, t!("Карточка", "Card", pt: "Menu de pesquisa", es: "Tarjeta", zh: "卡片", tw: "卡片").into()),
        (1, t!("Проводник", "Explorer", pt: "Explorador", es: "Explorador", zh: "资源管理器", tw: "檔案總管").into()),
        (2, t!("Пуск", "Start", pt: "Iniciar", es: "Inicio", zh: "开始", tw: "開始").into()),
        (3, "Windows".into()),
    ], crate::opt(Opt::SearchWith).min(3), |v| crate::set_opt(Opt::SearchWith, v))
}

/// `Opt::NotifySide` as a height (0 by the bar, 1 top, 2 bottom) and a side (0 left, 1 middle, 2 right).
fn place(v: u32) -> (u32, u32) {
    match v {
        1 => (0, 0),
        2 => (1, 2), 3 => (1, 0), 4 => (1, 1),
        5 => (2, 2), 6 => (2, 0), 7 => (2, 1),
        _ => (0, 2),
    }
}

fn placed(height: u32, side: u32) -> u32 {
    (0..8).find(|&v| place(v) == (height, side)).unwrap_or(0) // by the bar there is no middle: its right side
}

pub(super) fn notices() -> Vec<Row> {
    let (height, side) = place(crate::opt(Opt::NotifySide));
    let put = |v: u32| { crate::set_opt(Opt::NotifySide, v); unsafe { crate::notify_ui::on_theme_changed() }; };
    let mut sides = vec![(0u32, t!("Слева", "Left", pt: "Esquerda", es: "Izquierda", zh: "左侧", tw: "左側").to_string())];
    if height != 0 { sides.push((1, t!("По центру", "Center", pt: "Centro", es: "Centro", zh: "居中", tw: "置中").into())); }
    sides.push((2, t!("Справа", "Right", pt: "Direita", es: "Derecha", zh: "右侧", tw: "右側").into()));
    vec![
        choice(t!("Где появляются уведомления", "Where notifications appear", pt: "Onde as notificações aparecem", es: "Dónde aparecen los avisos", zh: "通知出现的位置", tw: "通知出現的位置"), &[
            (0u32, t!("У панели", "By the bar", pt: "Junto da barra", es: "Junto a la barra", zh: "靠近任务栏", tw: "靠近工作列").into()),
            (1, t!("Вверху", "Top", pt: "Em cima", es: "Arriba", zh: "顶部", tw: "頂端").into()),
            (2, t!("Внизу", "Bottom", pt: "Embaixo", es: "Abajo", zh: "底部", tw: "底部").into()),
        ], height, move |h| put(placed(h, side))),
        choice(t!("Сторона уведомлений", "Notification position", ar: "موضع الإشعارات", ja: "通知の位置", pt: "Lado das notificações", zh: "通知位置", es: "Lado de los avisos", tw: "通知位置"), &sides, side, move |s| put(placed(height, s))),
    ]
}

/// Panels, menus and tips; notifications.
pub(super) fn opacity() -> Vec<Row> {
    let solid = |unset: &'static str| {
        let mut v: Vec<(u32, String)> = [100u32, 85, 70, 55, 40].map(|p| (if p == 100 && unset.is_empty() { 0 } else { p + 1 }, format!("{p} %"))).to_vec();
        if !unset.is_empty() { v.insert(0, (0, unset.into())); }
        v
    };
    vec![
        choice(t!("Непрозрачность панелей и меню", "Panel and menu opacity", pt: "Opacidade dos painéis e menus", es: "Opacidad de paneles y menús", zh: "面板和菜单不透明度", tw: "面板和選單不透明度"), &solid(""), crate::opt(Opt::PanelOpacity),
            |v| { crate::set_opt(Opt::PanelOpacity, v); unsafe { relook(false) }; }),
        choice(t!("Непрозрачность уведомлений", "Notification opacity", pt: "Opacidade das notificações", es: "Opacidad de los avisos", zh: "通知不透明度", tw: "通知不透明度"), &solid(t!("Как у панели", "As the bar", pt: "Como a barra", es: "Como la barra", zh: "跟随任务栏", tw: "與工作列相同")), crate::opt(Opt::NoticeOpacity),
            |v| { crate::set_opt(Opt::NoticeOpacity, v); unsafe { crate::notify_ui::on_theme_changed() }; }),
    ]
}

#[test]
fn every_place_is_a_height_and_a_side() {
    for v in 0..8 {
        let (h, s) = place(v);
        assert_eq!(placed(h, s), v);
    }
    assert_eq!(placed(0, 1), 0);
}
