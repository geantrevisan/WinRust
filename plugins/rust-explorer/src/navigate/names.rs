//! What a row is called on screen: the file name, and on Home the name a known folder has in the left pane.
use super::*;

/// Which kind of page a row stands on: its text depends on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Page {
    /// A folder: the rows hold the names in it.
    Folder,
    /// Search results and "Recent files": the rows hold whole paths.
    Search,
    /// Home: whole paths too, and a known folder goes by its name in the left pane.
    Home,
}

/// The page on screen, of folder `dir`.
pub(crate) fn page(dir: &Path) -> Page {
    if ui::searching() { Page::Search } else if is_home(dir) { Page::Home } else { Page::Folder }
}

/// The page on screen. `ST` must not be borrowed for writing: a row then counts as one of a folder.
fn page_now() -> Page { ST.with(|c| c.try_borrow().map_or(if ui::searching() { Page::Search } else { Page::Folder }, |st| page(&st.dir))) }

/// Strips a Windows shortcut extension (`.lnk` / `.url` / `.pif`) when a non-empty stem precedes it.
fn strip_link_ext(name: &str) -> &str {
    let Some(i) = name.len().checked_sub(4).filter(|&i| i > 0 && name.is_char_boundary(i)) else { return name };
    let (stem, ext) = name.split_at(i);
    if !stem.ends_with(['\\', '/']) && [".lnk", ".url", ".pif"].iter().any(|x| ext.eq_ignore_ascii_case(x)) { stem } else { name }
}

/// Display text of a row: shortcuts always hide their `.lnk` / `.url` / `.pif` extension (matching Explorer),
/// and desktop rows also reduce public-desktop paths to the file name and localize the Recycle Bin.
pub(crate) fn shown_name(name: &str, desktop: bool) -> String {
    display_label(name, desktop, page_now())
}

/// The name of the row's file itself, for the rename box: "Desktop" where Home says "Área de Trabalho".
pub(crate) fn file_label(name: &str) -> String {
    display_label(name, false, if page_now() == Page::Folder { Page::Folder } else { Page::Search })
}

/// The name the left pane has for the folder `path`, when it is one of the known `folders`.
fn known_label(path: &str, folders: &[pins::KnownFolder]) -> Option<&'static str> {
    folders.iter().find(|f| pins::same_path(&f.path, Path::new(path))).map(|f| f.label)
}

/// The text of a row: the file name alone on the desktop, Home, and for search results (their rows carry whole paths),
/// the row's own name otherwise. Only a text to show: files are always reached by the row's own name.
pub(crate) fn display_label(name: &str, desktop: bool, page: Page) -> String {
    if desktop && name == BIN { return t!("Корзина", "Recycle Bin", ar: "سلة المحذوفات", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик", pl: "Kosz").to_string(); }
    if desktop { if let Some(n) = crate::display_name(name) { return n; } } // the other namespace rows (desk_sys.rs)
    // the folders are asked of Windows once, for the left pane (ui/nav_pins.rs), not for each row that is painted
    if page == Page::Home && let Some(n) = ui::KNOWN_FOLDERS.with(|c| known_label(name, c.get_or_init(pins::known_folders))) { return n.into(); }
    // the file name of a `&str` path is a part of it, so `to_str` cannot fail: one copy, made after the extension is cut
    let shown = if desktop || page != Page::Folder { std::path::Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or(name) } else { name.strip_prefix(r"\\").unwrap_or(name) }; // a computer of the Network page
    if desktop { strip_link_ext(shown) } else { shown }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_desktop_labels_hide_the_shortcut_extension() {
        assert_eq!(display_label(r"C:\Users\Public\Desktop\Steam.lnk", true, Page::Folder), "Steam");
        assert_eq!(display_label(r"C:\x\Steam.lnk", false, Page::Folder), r"C:\x\Steam.lnk");
        assert_eq!(display_label(r"C:\", true, Page::Folder), r"C:\"); // no file name: the whole text
        assert_eq!(display_label(r"C:\x\.lnk", true, Page::Folder), ".lnk");
    }

    #[test]
    fn search_results_show_the_file_name_not_the_whole_path() {
        // search rows carry absolute paths (finding.rs): the column shows the last part
        assert_eq!(display_label(r"C:\Users\me\Documents\report.txt", false, Page::Search), "report.txt");
        assert_eq!(display_label(r"C:\Users\me\Downloads\tool.lnk", false, Page::Search), "tool.lnk");
        // a folder listing keeps its own row names
        assert_eq!(display_label("report.txt", false, Page::Folder), "report.txt");
        // the desktop shortens too
        assert_eq!(display_label("report.txt", true, Page::Folder), "report.txt");
    }

    #[test]
    fn a_known_folder_is_found_by_its_whole_path_only() {
        let folders = [(r"C:\Users\me\Desktop", "Área de Trabalho"), (r"D:\Fotos", "Imagens")].map(|(p, label)| pins::KnownFolder { path: p.into(), label, glyph: "" });
        assert_eq!(known_label(r"C:\Users\me\Desktop", &folders), Some("Área de Trabalho"));
        assert_eq!(known_label(r"d:\fotos", &folders), Some("Imagens"), "moved to another drive, in another case");
        for other in ["Desktop", r"C:\Users\Public\Desktop", r"C:\Users\me\Desktop\a.txt", r"C:\Users\me", ""] { assert_eq!(known_label(other, &folders), None, "{other}"); }
    }

    #[test]
    fn only_home_uses_the_name_of_the_left_pane() {
        ui::KNOWN_FOLDERS.with(|c| {
            let set = c.set(vec![pins::KnownFolder { path: r"C:\Users\me\Pictures".into(), label: "Изображения", glyph: "" }]);
            assert!(set.is_ok(), "a test's thread has a list of its own");
        });
        let pictures = r"C:\Users\me\Pictures";
        assert_eq!(display_label(pictures, false, Page::Home), "Изображения");
        assert_eq!(display_label(pictures, false, Page::Search), "Pictures");
        assert_eq!(display_label(r"C:\Users\me\report.txt", false, Page::Home), "report.txt");
        assert_eq!(display_label(r"D:\", false, Page::Home), r"D:\");
        // the box that renames it starts from the name on the disk
        ST.with_borrow_mut(|st| st.dir = PathBuf::from(HOME));
        assert_eq!((shown_name(pictures, false), file_label(pictures)), ("Изображения".into(), "Pictures".into()));
        assert_eq!(ui::row_title(pictures, false), "Изображения");
        ST.with_borrow_mut(|st| st.dir = PathBuf::new());
        assert_eq!(ui::row_title(pictures, false), "Pictures");
    }
}
