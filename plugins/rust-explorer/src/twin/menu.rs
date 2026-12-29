//! The menus of the second pane, and what it adds to the menus of the first.
use super::*;

fn copy_across() -> &'static str { t!("Копировать на другую панель", "Copy to the other pane", ar: "نسخ إلى اللوحة الأخرى", ja: "もう一方の画面へコピー", pt: "Copiar para o outro painel", zh: "复制到另一面板", es: "Copiar al otro panel", de: "In den anderen Bereich kopieren", fr: "Copier vers l'autre volet", tw: "複製到另一面板") }
fn move_across() -> &'static str { t!("Переместить на другую панель", "Move to the other pane", ar: "نقل إلى اللوحة الأخرى", ja: "もう一方の画面へ移動", pt: "Mover para o outro painel", zh: "移动到另一面板", es: "Mover al otro panel", de: "In den anderen Bereich verschieben", fr: "Déplacer vers l'autre volet", tw: "移動到另一面板") }
fn open_across() -> &'static str { t!("Открыть на другой панели", "Open in the other pane", ar: "فتح في اللوحة الأخرى", ja: "もう一方の画面で開く", pt: "Abrir no outro painel", zh: "在另一面板中打开", es: "Abrir en el otro panel", de: "Im anderen Bereich öffnen", fr: "Ouvrir dans l'autre volet", tw: "在另一面板中開啟") }

/// The rows for the menu of files `paths` of the first pane, while the second one is shown.
pub(crate) unsafe fn append(m: HMENU, paths: &[PathBuf]) { if on() { rows(m, paths, dir()); } }

unsafe fn rows(m: HMENU, paths: &[PathBuf], to: Option<PathBuf>) {
    if paths.is_empty() { return; }
    crate::menu::sep(m);
    if to.is_some_and(|d| !no_folder(&d) && zipx::split_zip(&d).is_none()) {
        crate::menu::item(m, MENU_TWIN_COPY as usize, "\u{E8C8}", copy_across(), false);
        crate::menu::item(m, MENU_TWIN_MOVE as usize, "\u{E8DE}", move_across(), false);
    }
    if matches!(paths, [p] if p.is_dir()) { crate::menu::item(m, MENU_TWIN_OPEN as usize, "\u{E8A9}", open_across(), false); }
}

/// `id` was picked in a menu of the first pane; false when it is none of ours.
pub(crate) fn picked(root: HWND, id: u32, paths: &[PathBuf]) -> bool {
    match id {
        MENU_TWIN_OPEN => if let Some(p) = paths.first() { go(p.clone()); },
        MENU_TWIN_COPY | MENU_TWIN_MOVE => if let Some(d) = dir() { across(root, paths.to_vec(), d, id == MENU_TWIN_MOVE); },
        _ => return false,
    }
    true
}

/// WM_CONTEXTMENU of the pane: `lp` is the place, or -1 from the keyboard.
pub(super) unsafe fn open(root: HWND, lp: LPARAM) {
    let list = list() as HWND;
    let at = if lp == -1 { None } else { Some(POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 }) };
    if at.is_some_and(|p| window::row_at(p) < 0) { window::state(list, usize::MAX, 0); }
    let (sel, here) = (selected(), dir().unwrap_or_default());
    let place = !no_folder(&here);
    let m = CreatePopupMenu();
    let add = |id: u32, glyph: &'static str, text: &str| crate::menu::item(m, id as usize, glyph, text, false);
    let mut spots = None;
    if sel.is_empty() {
        if place {
            add(1, "\u{E8F4}", new_folder_label());
            if sh::can_paste() { add(2, "\u{E77F}", ui::tip_text(ui::CMD + 2)); }
            crate::menu::sep(m);
            add(MENU_MORE, "\u{E712}", more_label());
        }
        add(3, "\u{E72C}", ui::tip_text(ui::RELOAD));
    } else {
        add(MENU_OPEN, "\u{E8E5}", open_label());
        crate::menu::sep(m);
        add(MENU_CUT, "\u{E8C6}", ui::tip_text(ui::CMD));
        add(MENU_COPY, "\u{E8C8}", ui::tip_text(ui::CMD + 1));
        add(MENU_COPY_PATH, "\u{E71B}", copy_path_label());
        if sel.len() == 1 { add(MENU_RENAME, "\u{E8AC}", rename_label()); }
        add(MENU_DELETE, "\u{E74D}", delete_label());
        rows(m, &sel, Some(cur_dir()));
        spots = Some(labels::append(m, &sel));
        crate::menu::sep(m);
        add(MENU_PROPERTIES, "\u{E946}", properties_label());
        add(MENU_MORE, "\u{E712}", more_label());
    }
    let id = crate::menu::track_at(root, m, at) as u32;
    drop(spots);
    match id {
        0 => {}
        1 => keys::new_folder(root),
        2 => keys::put_in(root),
        3 => refresh(),
        MENU_OPEN => window::activate_picked(root),
        MENU_CUT | MENU_COPY => keys::clip(root, id == MENU_CUT),
        MENU_COPY_PATH => { let _ = sh::clip_text(root, &path_text(&sel)); }
        MENU_RENAME => keys::rename(list),
        MENU_DELETE => keys::remove(root),
        MENU_PROPERTIES => properties_many(root, &sel),
        MENU_TWIN_OPEN => listing::go(root, sel[0].clone()),
        MENU_TWIN_COPY | MENU_TWIN_MOVE => across(root, sel, cur_dir(), id == MENU_TWIN_MOVE),
        MENU_MORE => {
            // Windows' own menu of these files, or of the folder
            let of = if sel.is_empty() { vec![here] } else { sel };
            let _ = sh::show(root as _, &of, &[], at, false);
            refresh();
        }
        id if labels::is_color(id) => { labels::pick(root, &sel, id); refresh(); }
        _ => {}
    }
}
