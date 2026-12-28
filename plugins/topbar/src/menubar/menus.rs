//! What a click on each part of the menu bar opens.

use super::*;
use winrust_common::meter_look::Field;

/// The y a menu opens at, screen px.
pub(super) unsafe fn under() -> i32 {
    barmon::top() + height() + sc(4)
}

/// Opens the part under the bar: `from`..`to` is where it stands, screen px.
pub(super) unsafe fn open(part: Part, (from, to): (i32, i32)) {
    let app = front();
    match part {
        Part::Logo => system(from),
        Part::App => match app {
            Some(w) => about_app(w, from),
            None => go(from),
        },
        Part::Go => go(from),
        Part::Menu(i) => {
            let title = ST.with_borrow(|s| s.content.menus.get(i).cloned());
            if let (Some(w), Some(title)) = (app, title) { appmenus::open(w, &title, from); }
        }
        Part::Window => if let Some(w) = app { window(w, from); },
        Part::Network | Part::Sound | Part::Battery => {
            fly::toggle_click(fly::Kind::Quick);
            fly::drop_from(to, under(), true);
        }
        Part::Search => bar_click::click(SEARCH, true, false),
        Part::Meter(m) => meters::panel::click(m, (from, to)),
        // the bar below has no clock then: the whole panel, with the notifications, opens here
        Part::Clock if instead(Part::Clock) => {
            fly::toggle_click(fly::Kind::Cal);
            if fly::is_open(fly::Kind::Cal) { fly::drop_from(to, under(), true); }
        }
        Part::Clock => fly::toggle_month((from + to) / 2, under()),
    }
}

/// The app's own menu on the bar: its jump list, new window, pin, always on top, close.
unsafe fn about_app(w: HWND, x: i32) {
    let bar = BAR.load(Relaxed) as HWND;
    match BTNS.with_borrow(|b| b.iter().position(|b| b.wins.contains(&w))) {
        Some(i) if i > 0 => {
            crate::appmenu::app_menu_on(bar, i as i32, Some((x, hwnd(), true)));
            fly::drop_from(x, under(), false);
        }
        _ => window(w, x),
    }
}

/// `rows` with what each does, under the bar at `x`; a preview only does what changes no more than the strip (`in_preview`).
pub(super) unsafe fn show(x: i32, rows: Vec<(fly::MItem, Box<dyn FnOnce()>)>, in_preview: bool) {
    let (items, mut acts): (Vec<_>, Vec<_>) = rows.into_iter().map(|(i, a)| (i, Some(a))).unzip();
    fly::menu(x, None, items, move |i| if (in_preview || !fly::PREVIEW.load(Relaxed)) && let Some(act) = acts.get_mut(i).and_then(Option::take) { act() });
    fly::drop_from(x, under(), false);
}

pub(super) fn row(label: &str, act: impl FnOnce() + 'static) -> (fly::MItem, Box<dyn FnOnce()>) {
    (fly::MItem::new(label), Box::new(act))
}

pub(super) fn below_line((item, act): (fly::MItem, Box<dyn FnOnce()>)) -> (fly::MItem, Box<dyn FnOnce()>) {
    (item.sep(), act)
}

unsafe fn system(x: i32) {
    use winrust_common::power::{Action, shutdown_exe};
    let run = |action: Action, ask: u8| move || unsafe { if ask_power(ask) { let _ = action.run(); } };
    let mut v = vec![
        row(t!("Об этом компьютере", "About this PC", pt: "Sobre este computador", es: "Acerca de este equipo", zh: "关于这台电脑", tw: "關於這台電腦"), || unsafe { open_it("ms-settings:about") }),
        below_line(row(t!("Параметры WinRust…", "WinRust Settings…", pt: "Configurações do WinRust…", es: "Configuración de WinRust…", zh: "WinRust 设置…", tw: "WinRust 設定…"), || unsafe { open_bar_settings() })),
        row(t!("Параметры Windows…", "Windows Settings…", pt: "Configurações do Windows…", es: "Configuración de Windows…", zh: "Windows 设置…", tw: "Windows 設定…"), || unsafe { open_it("ms-settings:") }),
        row(t!("Диспетчер задач…", "Task Manager…", pt: "Gerenciador de Tarefas…", es: "Administrador de tareas…", zh: "任务管理器…", tw: "工作管理員…"), || unsafe { task_manager() }),
        below_line(row(action_name(1), || { shared::spawn(fly::sleep_now); })),
    ];
    if winrust_common::power::can_hibernate() {
        v.push(row(action_name(4), || unsafe { if ask_power(4) { let _ = shutdown_exe(&["/h"]); } }));
    }
    v.extend([
        row(action_name(2), run(Action::Restart, 2)),
        row(action_name(3), run(Action::ShutDown, 3)),
        below_line(row(action_name(0), || { let _ = Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"]).creation_flags(NO_WINDOW).spawn(); })),
        row(action_name(5), run(Action::SignOut, 5)),
    ]);
    show(x, v, false);
}

/// The names of the power actions, by the number `ask_power` and Start know them by.
fn action_name(p: u8) -> &'static str {
    match p {
        0 => t!("Заблокировать экран", "Lock screen", pt: "Bloquear a tela", es: "Bloquear la pantalla", zh: "锁定屏幕", tw: "鎖定螢幕"),
        1 => t!("Сон", "Sleep", pt: "Suspender", es: "Suspender", zh: "睡眠", tw: "睡眠"),
        2 => t!("Перезагрузить…", "Restart…", pt: "Reiniciar…", es: "Reiniciar…", zh: "重启…", tw: "重新啟動…"),
        3 => t!("Выключить…", "Shut down…", pt: "Desligar…", es: "Apagar…", zh: "关机…", tw: "關機…"),
        4 => t!("Гибернация…", "Hibernate…", pt: "Hibernar…", es: "Hibernar…", zh: "休眠…", tw: "休眠…"),
        _ => t!("Выйти…", "Sign out…", pt: "Sair…", es: "Cerrar sesión…", zh: "注销…", tw: "登出…"),
    }
}

/// On the desktop: the user's folders.
unsafe fn go(x: i32) {
    let folder = |name: &str, to: &'static str| row(name, move || unsafe { open_it(to) });
    show(x, vec![
        folder(t!("Этот компьютер", "This PC", pt: "Este Computador", es: "Este equipo", zh: "此电脑", tw: "本機"), "shell:MyComputerFolder"),
        folder(t!("Документы", "Documents", pt: "Documentos", es: "Documentos", zh: "文档", tw: "文件"), "shell:Personal"),
        folder(t!("Загрузки", "Downloads", pt: "Downloads", es: "Descargas", zh: "下载", tw: "下載"), "shell:Downloads"),
        folder(t!("Изображения", "Pictures", pt: "Imagens", es: "Imágenes", zh: "图片", tw: "圖片"), "shell:My Pictures"),
        below_line(folder(t!("Корзина", "Recycle Bin", pt: "Lixeira", es: "Papelera", zh: "回收站", tw: "資源回收筒"), "shell:RecycleBinFolder")),
    ], false);
}

/// The window in front: its size and place, and the other windows of its app.
unsafe fn window(w: HWND, x: i32) {
    let arrow = move |key: usize| move || unsafe {
        crate::run::allow_fg(w);
        force_fg(w);
        snap::win_arrow(key, false);
    };
    let zoomed = IsZoomed(w) != 0;
    let topmost = always_on_top::is_topmost(w);
    let size = if zoomed { t!("Восстановить", "Restore", pt: "Restaurar", es: "Restaurar", zh: "还原", tw: "還原") } else { t!("Развернуть", "Maximize", pt: "Maximizar", es: "Maximizar", zh: "最大化", tw: "最大化") };
    let mut v = vec![
        row(t!("Свернуть", "Minimize", pt: "Minimizar", es: "Minimizar", zh: "最小化", tw: "最小化"), move || unsafe { minimize(w) }),
        row(size, move || unsafe { ShowWindowAsync(w, if zoomed { SW_RESTORE } else { SW_SHOWMAXIMIZED }); }),
        below_line(row(t!("В левую половину", "Left half", pt: "Metade esquerda", es: "Mitad izquierda", zh: "左半屏", tw: "左半部"), arrow(0))),
        row(t!("В правую половину", "Right half", pt: "Metade direita", es: "Mitad derecha", zh: "右半屏", tw: "右半部"), arrow(1)),
        below_line(row(t!("Поверх всех окон", "Always on top", pt: "Sempre no topo", es: "Siempre visible", zh: "窗口置顶", tw: "永遠在最上層"), move || unsafe { always_on_top::set_windows(&[w], !topmost) })),
    ];
    v[4].0.on = topmost;
    let others: Vec<HWND> = BTNS.with_borrow(|b| b.iter().find(|b| b.wins.contains(&w)).map(|b| b.wins.clone())).unwrap_or_default();
    if others.len() > 1 {
        for (i, o) in others.into_iter().take(10).enumerate() {
            let mut one = row(&win_title(o), move || unsafe { bring(o) });
            one.0.on = o == w;
            v.push(if i == 0 { below_line(one) } else { one });
        }
    }
    let close = row(t!("Закрыть окно", "Close window", pt: "Fechar janela", es: "Cerrar ventana", zh: "关闭窗口", tw: "關閉視窗"), move || unsafe { close_window(w) });
    v.push(below_line((close.0.danger(), close.1)));
    show(x, v, false);
}

/// What a part of the right end is called in the settings.
pub(crate) fn part_name(p: Part) -> &'static str {
    match p {
        Part::Meter(m) => meters::name(m),
        Part::Network => t!("Сеть", "Network", pt: "Rede", es: "Red", zh: "网络", tw: "網路"),
        Part::Sound => t!("Звук", "Sound", pt: "Som", es: "Sonido", zh: "声音", tw: "音效"),
        Part::Battery => t!("Батарея", "Battery", pt: "Bateria", es: "Batería", zh: "电池", tw: "電池"),
        Part::Search => t!("Поиск", "Search", pt: "Pesquisa", es: "Búsqueda", zh: "搜索", tw: "搜尋"),
        _ => t!("Часы", "Clock", pt: "Relógio", es: "Reloj", zh: "时钟", tw: "時鐘"),
    }
}

/// The option of a part of the right end, and whether it is one that hides it.
pub(crate) fn part_option(p: Part) -> (Opt, bool) {
    match p {
        Part::Meter(m) => (meters::switch(m), false),
        Part::Network => (Opt::NoMenuBarNet, true),
        Part::Sound => (Opt::NoMenuBarSound, true),
        Part::Battery => (Opt::NoMenuBarBattery, true),
        Part::Search => (Opt::NoMenuBarSearch, true),
        _ => (Opt::NoMenuBarClock, true),
    }
}

/// Shows or hides a part of the right end.
pub(crate) unsafe fn switch_part(p: Part) {
    let (o, hides) = part_option(p);
    let icon = hides && p != Part::Clock;
    if icon && opt(Opt::NoMenuBarStatus) != 0 {
        // all four were off together: only this one comes back
        for (other, _) in model::RIGHT.iter().filter(|r| !matches!(r.0, Part::Meter(_) | Part::Clock)) { crate::set_opt(part_option(*other).0, u32::from(*other != p)); }
        crate::set_opt(Opt::NoMenuBarStatus, 0);
    } else {
        crate::set_opt(o, u32::from(opt(o) == 0));
    }
    changed();
}

/// An option of the strip is another one: both bars show it at once.
pub(crate) unsafe fn changed() {
    sync();
    widgets::poll();
    relook(true);
}

pub(super) fn tick(label: &str, on: bool, act: Box<dyn FnOnce()>) -> (fly::MItem, Box<dyn FnOnce()>) {
    let mut i = fly::MItem::new(label);
    i.on = on;
    (i, act)
}

/// The right click: what stands at the right end, and how. A meter has a menu of its own.
pub(super) unsafe fn customize(x: i32) {
    let mut v: Vec<(fly::MItem, Box<dyn FnOnce()>)> = order().into_iter().filter_map(|i| model::RIGHT.get(i)).map(|r| r.0)
        .filter(|&p| p != Part::Battery || BAT.get().0 >= 0)
        .map(|p| tick(part_name(p), on(p), Box::new(move || unsafe { switch_part(p) }))).collect();
    let now = meters::strip::looks().get(None, Field::Show);
    for (i, l) in meter_menu::shows().into_iter().enumerate() {
        let i = i as u32;
        let label = tf!("Показатели: {}", "Meters: {}", pt: "Medidores: {}", es: "Medidores: {}", zh: "指标：{}", tw: "指標：{}", l.to_lowercase());
        let one = tick(&label, now == i, Box::new(move || unsafe {
            let mut l = meters::strip::looks();
            l.set(None, Field::Show, Some(i));
            meters::strip::save(l);
            changed();
        }));
        v.push(if i == 0 { below_line(one) } else { one });
    }
    let flip = |o: Opt| -> Box<dyn FnOnce()> { Box::new(move || unsafe { crate::set_opt(o, u32::from(opt(o) == 0)); changed(); }) };
    v.push(below_line(tick(t!("Прозрачная, как на Mac", "Clear, like on a Mac", pt: "Transparente, como no macOS", es: "Transparente, como en macOS", zh: "透明，与 Mac 相同", tw: "透明，與 Mac 相同"), skin::mac_like(), flip(Opt::MenuBarLook))));
    v.push(tick(t!("Не повторять на нижней панели", "Do not repeat on the taskbar", pt: "Não repetir na barra de baixo", es: "No repetir en la barra de tareas", zh: "不在任务栏上重复显示", tw: "不在工作列上重複顯示"), opt(Opt::MenuBarOnce) != 0, flip(Opt::MenuBarOnce)));
    v.push(row(t!("Настройки панели…", "Bar settings…", pt: "Configurações da barra…", es: "Configuración de la barra…", zh: "任务栏设置…", tw: "工作列設定…"), || unsafe { open_bar_settings() }));
    show(x, v, false);
}

pub(super) unsafe fn task_manager() {
    open_it(&format!(r"{}\System32\taskmgr.exe", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())));
}

unsafe fn open_it(what: &str) {
    crate::open(&wide(what));
}
