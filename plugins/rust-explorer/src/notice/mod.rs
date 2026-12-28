//! Notices inside the file manager window: what failed, and what was just done with an "Undo" button. They replace the
//! message boxes that stopped the window for one sentence. A window that cannot show one (the desktop, a dialog, a window
//! that is hidden or waits for a dialog) still gets the box, and so does a text too long to read in passing.
//!
//! `mod.rs` = the queue and the texts, `rules.rs` = how long and where (pure), `window.rs` = the card.
use super::*;
use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};

mod rules;
mod window;
pub(crate) use rules::Tone;
pub(crate) use window::{expire, place};

/// A notice on its way to the window's own thread.
pub(crate) struct Notice { pub(crate) tone: Tone, pub(crate) text: String, pub(crate) undo: Option<u64> }

/// The file manager window that can show a notice for `h`, one of its own windows or itself.
fn host(h: HWND) -> Option<HWND> {
    if h.is_null() || desk() { return None; }
    unsafe {
        let root = GetAncestor(h, GA_ROOT);
        let mut pid = 0;
        if root.is_null() || GetWindowThreadProcessId(root, &mut pid) == 0 || pid != GetCurrentProcessId() { return None; }
        let mut class = [0u16; 32];
        let n = GetClassNameW(root, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        let ready = IsWindowVisible(root) != 0 && IsIconic(root) == 0 && IsWindowEnabled(root) != 0;
        (ready && String::from_utf16_lossy(&class[..n]) == "RustExplorer").then_some(root)
    }
}

/// Shows a failure in the window of `h`; false: there is no such window, or the text needs a box of its own.
pub(crate) fn failed(h: HWND, text: &str) -> bool {
    let Some(root) = host(h).filter(|_| rules::fits(text)) else { return false };
    let notice = Notice { tone: Tone::Error, text: rules::tidy(text), undo: None };
    if unsafe { GetWindowThreadProcessId(root, ptr::null_mut()) } == unsafe { GetCurrentThreadId() } {
        window::show(root, notice);
        return true;
    }
    wm::NOTICE.post(root as isize, notice).is_ok()
}

/// Says that `text` was done; the button takes back the newest operation. Nothing where no notice can be shown.
pub(crate) fn done(h: HWND, text: Option<String>) {
    let (Some(root), Some(text)) = (host(h), text) else { return };
    window::show(root, Notice { tone: Tone::Done, text, undo: Some(undo::edition()) });
}

/// A notice from another thread arrived.
pub(crate) fn arrived(h: HWND, notice: Notice) {
    if host(h).is_some() { window::show(h, notice); }
}

fn what(names: &[&Path]) -> String {
    match names {
        [one] => one.file_name().unwrap_or(one.as_os_str()).to_string_lossy().into_owned(),
        many => ui::items_text(many.len()),
    }
}

/// What to say about a finished operation. None: the folder on screen (`here`) already shows it.
pub(crate) fn done_text(action: &UndoAction, here: &Path) -> Option<String> {
    let elsewhere = |to: &[&Path]| !to.is_empty() && to.iter().any(|p| p.parent().is_none_or(|d| !pins::same_path(d, here)));
    match action {
        UndoAction::Recycle(items) if !items.is_empty() => {
            let names: Vec<&Path> = items.iter().map(|i| i.orig.as_path()).collect();
            Some(tf!("Удалено в корзину: {}", "Moved to the Recycle Bin: {}", ar: "نُقل إلى سلة المحذوفات: {}", ja: "ごみ箱に移動しました: {}", pt: "Movido para a Lixeira: {}", zh: "已移到回收站：{}", cs: "Přesunuto do koše: {}", es: "Movido a la papelera: {}", de: "In den Papierkorb verschoben: {}", fr: "Placé dans la corbeille : {}", tr: "Geri Dönüşüm Kutusu’na taşındı: {}", tw: "已移到資源回收筒：{}", ko: "휴지통으로 이동함: {}", uk: "Переміщено до кошика: {}", pl: "Przeniesiono do kosza: {}", what(&names)))
        }
        UndoAction::Move(pairs) => {
            let to: Vec<&Path> = pairs.iter().map(|(_, to)| to.as_path()).collect();
            elsewhere(&to).then(|| tf!("Перемещено: {}", "Moved: {}", ar: "تم النقل: {}", ja: "移動しました: {}", pt: "Movido: {}", zh: "已移动：{}", cs: "Přesunuto: {}", es: "Movido: {}", de: "Verschoben: {}", fr: "Déplacé : {}", tr: "Taşındı: {}", tw: "已移動：{}", ko: "이동함: {}", uk: "Переміщено: {}", pl: "Przeniesiono: {}", what(&to)))
        }
        UndoAction::Copy(items) => {
            let to: Vec<&Path> = items.iter().map(|i| i.dst.as_path()).collect();
            elsewhere(&to).then(|| tf!("Скопировано: {}", "Copied: {}", ar: "تم النسخ: {}", ja: "コピーしました: {}", pt: "Copiado: {}", zh: "已复制：{}", cs: "Zkopírováno: {}", es: "Copiado: {}", de: "Kopiert: {}", fr: "Copié : {}", tr: "Kopyalandı: {}", tw: "已複製：{}", ko: "복사함: {}", uk: "Скопійовано: {}", pl: "Skopiowano: {}", what(&to)))
        }
        _ => None,
    }
}

fn undo_label() -> &'static str {
    t!("Отменить", "Undo", ar: "تراجع", ja: "元に戻す", pt: "Desfazer", zh: "撤消", cs: "Zpět", es: "Deshacer", de: "Rückgängig", fr: "Annuler", tr: "Geri al", tw: "復原", ko: "실행 취소", uk: "Скасувати", pl: "Cofnij")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_is_announced_only_when_it_left_the_folder_on_screen() {
        let moved = UndoAction::Move(vec![(r"C:\a\x.txt".into(), r"C:\b\x.txt".into())]);
        assert_eq!(done_text(&moved, Path::new(r"C:\a")), Some("Перемещено: x.txt".into()));
        assert_eq!(done_text(&moved, Path::new(r"c:\B")), None);
        assert_eq!(done_text(&UndoAction::Move(vec![]), Path::new(r"C:\a")), None);
        assert_eq!(done_text(&UndoAction::Recycle(vec![]), Path::new(r"C:\a")), None);
    }

    #[test]
    fn one_item_is_named_and_several_are_counted() {
        assert_eq!(what(&[Path::new(r"C:\a\x.txt")]), "x.txt");
        assert_eq!(what(&[Path::new(r"C:\")]), r"C:\");
        assert_eq!(what(&[Path::new("a"), Path::new("b")]), "2 объекта");
    }

    #[test]
    fn a_failure_without_a_file_manager_window_keeps_its_box() {
        assert!(!failed(ptr::null_mut(), "x"));
    }
}
