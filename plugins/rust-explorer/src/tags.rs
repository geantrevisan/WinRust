//! rust-explorer: colour tags of files, as in the Mac's Finder. A tag is a coloured dot next to the name; the left pane lists the
//! colours in use and shows every file of one colour together, wherever they are. Folders keep their own labels (labels.rs), which
//! make them favorites. `%APPDATA%\WinRust\file-tags.txt`, one `colour<TAB>file` per line. A rename or move made in WinRust takes
//! the tag along; a file that is gone keeps its line, so it is tagged again when it comes back.

use super::*;
use labels::{COLORS, color_name};
use std::collections::HashMap;

/// By the path in lower case: the place in COLORS and the path as it is written.
type Tags = HashMap<String, (usize, PathBuf)>;

thread_local! { static TAGS: RefCell<Tags> = RefCell::new(Tags::new()); } // as last read, for painting

fn file() -> PathBuf { labels::file().with_file_name("file-tags.txt") }

fn key(p: &Path) -> String { p.to_string_lossy().to_lowercase() }

fn parse(text: &str) -> Tags {
    let mut v = Tags::new();
    for l in text.trim_start_matches('\u{feff}').lines() {
        let Some((name, path)) = l.split_once('\t') else { continue };
        let Some(color) = COLORS.iter().position(|c| c.0 == name) else { continue };
        if Path::new(path).is_absolute() { v.entry(path.to_lowercase()).or_insert_with(|| (color, path.into())); }
    }
    v
}

fn format(v: &Tags) -> String {
    let mut lines: Vec<_> = v.iter().collect();
    lines.sort_unstable_by_key(|l| l.0);
    lines.iter().map(|(_, (c, p))| format!("{}\t{}\r\n", COLORS[*c].0, p.display())).collect()
}

/// An error: the file is there but cannot be read now, so it must not be replaced.
fn read() -> std::io::Result<Tags> {
    match fs::read_to_string(file()) {
        Ok(text) => Ok(parse(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Tags::new()),
        Err(e) => Err(e),
    }
}

/// Reads the tags again; true when they changed.
pub(crate) fn reload() -> bool {
    let Ok(new) = read() else { return false };
    TAGS.with_borrow_mut(|v| *v != new && { *v = new; true })
}

fn update(change: impl FnOnce(&mut Tags) -> bool) -> std::io::Result<()> {
    let _guard = pins::EditLock::acquire()?; // two windows must not overwrite each other's edit
    let mut v = read()?;
    if !change(&mut v) { return Ok(()); }
    let (file, temp) = (file(), file().with_extension("tmp"));
    if let Some(d) = file.parent() { fs::create_dir_all(d)?; }
    fs::write(&temp, format(&v))?;
    fs::rename(&temp, &file)
}

pub(crate) fn set(files: &[PathBuf], color: Option<usize>) -> std::io::Result<()> {
    update(|v| {
        for p in files {
            match color { Some(c) => { v.insert(key(p), (c, p.clone())); } None => { v.remove(&key(p)); } }
        }
        true
    })
}

/// The colour of exactly this file.
pub(crate) fn of(p: &Path) -> Option<usize> { TAGS.with_borrow(|v| if v.is_empty() { None } else { v.get(&key(p)).map(|t| t.0) }) }

/// The dot next to a row of `dir`, whether a file's tag or a folder's label.
pub(crate) fn dot(dir: &Path, name: &str, is_dir: bool) -> Option<u32> {
    if TAGS.with_borrow(|v| v.is_empty()) && !is_dir { return None; }
    let p = exact::row_path(dir, name);
    if is_dir { labels::color(&p) } else { of(&p).map(|c| COLORS[c].1) }
}

/// `v` with every tag of the moved files, and of what is in moved folders, under the new path. True when there was one.
fn carry(v: &mut Tags, moved: &[(PathBuf, PathBuf)]) -> bool {
    let mut any = false;
    for (from, to) in moved {
        let (old, inside) = (key(from), key(from) + r"\");
        let hit: Vec<String> = v.keys().filter(|k| **k == old || k.starts_with(&inside)).cloned().collect();
        for k in hit {
            let Some((c, p)) = v.remove(&k) else { continue };
            let new = if k == old { to.clone() } else { to.join(p.to_string_lossy().chars().skip(inside.chars().count()).collect::<String>()) };
            v.insert(key(&new), (c, new));
            any = true;
        }
    }
    any
}

/// Files or folders were renamed or moved here: their tags and labels go with them.
pub(crate) fn moved(pairs: &[(PathBuf, PathBuf)]) {
    if pairs.is_empty() { return; }
    if desk() { reload(); }
    if TAGS.with_borrow(|v| carry(&mut v.clone(), pairs)) && update(|v| carry(v, pairs)).is_ok() { reload(); }
    labels::moved(pairs);
}

// --- the left pane and the list of one colour ---

const SHELF: &str = "::tag:";

/// The colour whose files a virtual page `q` shows.
fn shelf_color(q: &str) -> Option<usize> { q.strip_prefix(SHELF).and_then(|n| COLORS.iter().position(|c| c.0 == n)) }

/// `q` is a list of WinRust's own (recent files, a colour), not something the user searched for.
pub(crate) fn is_shelf(q: &str) -> bool { q == ui::RECENT || shelf_color(q).is_some() }

pub(crate) fn shelf_title(q: &str) -> &'static str { shelf_color(q).map_or_else(finding::recent_label, color_name) }

/// The dot of a row of the left pane.
pub(crate) fn pane_dot(p: &Path) -> Option<u32> { p.to_str().and_then(shelf_color).map(|c| COLORS[c].1) }

/// The rows of the left pane: name and path of each colour a file has.
pub(crate) fn pane_rows() -> Vec<(&'static str, PathBuf)> {
    let mut used = [false; COLORS.len()];
    TAGS.with_borrow(|v| for t in v.values() { used[t.0] = true; });
    (0..COLORS.len()).filter(|&c| used[c]).map(|c| (color_name(c), format!("{SHELF}{}", COLORS[c].0).into())).collect()
}

/// The list the window shows now, read again.
pub(crate) fn show_shelf(h: HWND) {
    match ui::search_query().as_deref().and_then(shelf_color) { Some(c) => show_color(h, c), None => show_recent(h) }
}

/// A click on a colour of the left pane.
pub(crate) fn open_row(h: HWND, p: &Path) -> bool {
    let Some(c) = p.to_str().and_then(shelf_color) else { return false };
    show_color(h, c);
    true
}

fn show_color(h: HWND, c: usize) {
    if in_zip() || sh::is_portable(&cur_dir()) { load(h, THIS_PC.into()); } // there every row is taken for a part of the archive or phone
    let mut all: Vec<PathBuf> = TAGS.with_borrow(|v| v.values().filter(|t| t.0 == c).map(|t| t.1.clone()).collect());
    all.extend(labels::folders().into_iter().filter(|p| labels::color(p) == Some(COLORS[c].1)));
    let (request, hw, shelf) = (wm::NETWORK_NAV.bump(), h as isize, format!("{SHELF}{}", COLORS[c].0));
    finding::show_shelf_rows(h, &shelf, Vec::new(), true);
    std::thread::spawn(move || {
        let _ = wm::ROWS.post(hw, listing::Answer::Recent(finding::Recent::new(request, shelf, all.into_iter().filter_map(row).collect())));
    });
}

/// The row of a tagged file or folder that is still there.
fn row(p: PathBuf) -> Option<Row> {
    use std::os::windows::fs::MetadataExt;
    let m = fs::metadata(&p).ok()?;
    let size = if m.is_dir() { SIZE_UNKNOWN } else { m.len() };
    Some(Row { avail: 0, display_date: None, name: p.to_string_lossy().into_owned(), dir: m.is_dir(), size, time: m.last_write_time(), icon: -1, thumb: -2, hdr: false, grp: -1 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_survive_the_file() {
        let v = parse("red\tC:\\Work\\A.txt\r\npink\tC:\\n.txt\r\nblue\tno path\r\ngreen\tc:\\work\\a.TXT\r\nblue\tD:\\b\r\n");
        assert_eq!(v.len(), 2);
        assert_eq!(v[r"c:\work\a.txt"], (0, PathBuf::from(r"C:\Work\A.txt"))); // its first line counts
        assert_eq!(parse(&format(&v)), v);
    }

    #[test]
    fn a_moved_folder_takes_the_tags_in_it() {
        let mut v = parse("red\tC:\\Fotos\\Praia\\1.jpg\nblue\tC:\\Fotos 2\\x.jpg\ngreen\tC:\\Fotos\n");
        assert!(carry(&mut v, &[(r"c:\fotos".into(), r"D:\Álbum".into())]));
        let mut now: Vec<_> = v.values().map(|t| (t.0, t.1.display().to_string())).collect();
        now.sort();
        assert_eq!(now, [(0, r"D:\Álbum\Praia\1.jpg".to_string()), (3, r"D:\Álbum".into()), (4, r"C:\Fotos 2\x.jpg".into())]);
        assert!(!carry(&mut v, &[(r"C:\other".into(), r"C:\x".into())]));
    }

    #[test]
    fn only_our_own_lists_are_shelves() {
        assert!(is_shelf("::tag:red") && is_shelf(ui::RECENT));
        assert!(!is_shelf("::tag:pink") && !is_shelf("red") && !is_shelf(""));
        assert_eq!(pane_dot(Path::new("::tag:blue")), Some(COLORS[4].1));
        assert_eq!(pane_dot(Path::new(r"C:\red")), None);
    }
}
