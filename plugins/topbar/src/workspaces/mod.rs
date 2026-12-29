//! Saved workspaces: the open windows with their places, kept under a name. Opening one brings the running programs back to
//! their places and starts the others, whose windows are put there when they come. In the bar's menu (Win+Shift+W opens the list).
//! `%APPDATA%\WinRust\workspaces.txt` holds program paths and folders, never what a window shows in its title.

use super::*;

mod book;
mod open;
use book::{Space, Spot, names};

fn file() -> PathBuf { appdata_file(r"WinRust\workspaces.txt") }

/// None: the file is there but cannot be read now, so it must not be written over.
fn load() -> Option<Vec<Space>> {
    match std::fs::read_to_string(file()) {
        Ok(s) => Some(book::parse(&s)),
        Err(e) => (e.kind() == std::io::ErrorKind::NotFound).then(Vec::new),
    }
}

fn store(change: impl FnOnce(&mut Vec<Space>)) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut all) = load() else { return };
    change(&mut all);
    if let Some(d) = file().parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(file(), book::text(&all));
}

pub(crate) fn label() -> &'static str { winrust_common::barmenu::workspaces() }

fn save_label() -> &'static str {
    t!("Сохранить открытые окна…", "Save the open windows…", ar: "حفظ النوافذ المفتوحة…", ja: "開いているウィンドウを保存…", pt: "Salvar as janelas abertas…", zh: "保存打开的窗口…", es: "Guardar las ventanas abiertas…", de: "Offene Fenster speichern…", fr: "Enregistrer les fenêtres ouvertes…", tr: "Açık pencereleri kaydet…", tw: "儲存開啟的視窗…", ko: "열린 창 저장…", uk: "Зберегти відкриті вікна…", pl: "Zapisz otwarte okna…")
}

/// What people call the program of a place.
unsafe fn name_of(app: &str) -> String {
    if !packaged(app) { return mac::app_name(app); }
    let family = app.split(['!', '_']).next().unwrap_or(app);
    family.rsplit('.').next().unwrap_or(family).to_string()
}

unsafe fn programs(s: &[Spot]) -> String {
    // the last one saved was in front
    names(&s.iter().rev().map(|p| name_of(&p.app)).collect::<Vec<_>>(), 3)
}

/// The list at `cx`: a click opens a workspace, its × forgets it.
pub(crate) unsafe fn menu(cx: i32) {
    let all = load().unwrap_or_default();
    let mut items: Vec<fly::MItem> = all.iter().map(|s| fly::MItem::new(s.name.clone()).two_lines(programs(&s.spots), null_mut(), (s.spots.len().to_string(), String::new())).closable()).collect();
    let save = fly::MItem::new(save_label());
    items.push(if all.is_empty() { save } else { save.sep() });
    let gone: Vec<String> = all.iter().map(|s| s.name.clone()).collect();
    fly::menu(cx, None, items, move |i| {
        if fly::PREVIEW.load(Relaxed) { return; }
        match all.into_iter().nth(i) { Some(space) => open::open(space), None => save_now() }
    });
    fly::menu_closer(move |i| if let Some(name) = gone.get(i).filter(|_| !fly::PREVIEW.load(Relaxed)) { store(|v| v.retain(|s| s.name != *name)) });
}

/// WORKSPACE for the bar's window.
pub(crate) unsafe fn message(lp: LPARAM) {
    if lp == 0 { toggle(); } else { open::go(lp); }
}

/// The shortcut: the list in the middle of the bar.
unsafe fn toggle() {
    if fly::is_open(fly::Kind::Menu) { fly::close(); } else { menu(if vert() { barmon::top() + barmon::height() / 2 } else { barmon::left() + barmon::width() / 2 }); }
}

/// Asks for a name and keeps the windows on the screen under it. On a thread of its own: the box has its own loop, and a program
/// that hangs must not hold the bar.
fn save_now() {
    let mut at: POINT = unsafe { zeroed() };
    unsafe { GetCursorPos(&mut at) };
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let spots = open::now();
        if spots.is_empty() { return; }
        let Some(name) = fly::ask_name(label(), &programs(&spots), &free_name(&load().unwrap_or_default()), at) else { return };
        let space = Space { name: book::clean(&name), spots };
        if !space.name.is_empty() { store(|v| book::put(v, space)); }
    });
}

fn free_name(all: &[Space]) -> String {
    let base = t!("Рабочее место", "Workspace", ar: "مساحة عمل", ja: "ワークスペース", pt: "Área de trabalho", zh: "工作区", es: "Espacio de trabajo", de: "Arbeitsbereich", fr: "Espace de travail", tr: "Çalışma alanı", tw: "工作區", ko: "작업 영역", uk: "Робоче місце", pl: "Obszar roboczy");
    (1..).map(|n| format!("{base} {n}")).find(|n| all.iter().all(|s| s.name != *n)).unwrap_or_default()
}
