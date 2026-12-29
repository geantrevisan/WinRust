//! What a file is shown as, how its text is read and how large the window gets. Pure, so tested without Windows.
use std::path::Path;

/// How the quick look shows a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind { Picture, Pdf, Text, Film, Sound, Folder, Other }

const FILMS: [&str; 10] = ["mp4", "m4v", "mkv", "avi", "wmv", "mov", "webm", "3gp", "mpg", "mpeg"];
const SOUNDS: [&str; 9] = ["mp3", "wav", "wma", "m4a", "aac", "flac", "ogg", "opus", "aiff"];
const TEXTS: [&str; 56] = [
    "txt", "md", "markdown", "log", "csv", "tsv", "json", "jsonc", "xml", "yml", "yaml", "toml", "ini", "cfg", "conf", "env", "rs", "py", "js", "mjs", "ts", "tsx", "jsx",
    "html", "htm", "css", "scss", "c", "h", "cpp", "hpp", "cs", "java", "kt", "go", "rb", "php", "lua", "sql", "sh", "ps1", "psm1", "bat", "cmd", "reg", "vbs", "srt",
    "vtt", "tex", "diff", "patch", "gitignore", "lock", "properties", "gradle", "swift",
];

/// The kind its name tells. `Other` may still turn out to be text (`looks_text`).
pub(crate) fn kind_of(path: &Path, dir: bool, picture: bool) -> Kind {
    if dir { return Kind::Folder; }
    if picture { return Kind::Picture; }
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    match ext {
        "pdf" => Kind::Pdf,
        e if FILMS.contains(&e) => Kind::Film,
        e if SOUNDS.contains(&e) => Kind::Sound,
        e if TEXTS.contains(&e) => Kind::Text,
        _ => Kind::Other,
    }
}

/// Whether the first bytes of a file without a known ending read as text: no control characters but tabs and line ends.
pub(crate) fn looks_text(head: &[u8]) -> bool {
    if head.is_empty() { return false; }
    if head.starts_with(&[0xFF, 0xFE]) || head.starts_with(&[0xFE, 0xFF]) { return true; }
    !head.iter().any(|&b| b < 32 && !matches!(b, 9 | 10 | 12 | 13 | 27))
}

/// The bytes as text: UTF-16 and UTF-8 by their mark or because they are valid (the last character may be cut), else None: the
/// system's own code page.
pub(crate) fn decode(b: &[u8]) -> Option<String> {
    let wide = |big: bool| {
        let v: Vec<u16> = b[2..].chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&v)
    };
    if b.starts_with(&[0xFF, 0xFE]) { return Some(wide(false)); }
    if b.starts_with(&[0xFE, 0xFF]) { return Some(wide(true)); }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => Some(s.to_string()),
        Err(e) if e.error_len().is_none() => Some(String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned()),
        Err(_) => None,
    }
}

/// The lines to paint: tabs as four spaces, nothing longer than a wide window shows.
pub(crate) fn lines(text: &str) -> Vec<String> {
    const LONGEST: usize = 1000;
    text.lines().map(|l| l.chars().take(LONGEST).collect::<String>().replace('\t', "    ").replace(char::is_control, "")).collect()
}

/// `w` x `h` made to fit `room`, never larger than it is.
pub(crate) fn fit((w, h): (i32, i32), room: (i32, i32)) -> (i32, i32) {
    if w <= 0 || h <= 0 { return (0, 0); }
    let s = (f64::from(room.0) / f64::from(w)).min(f64::from(room.1) / f64::from(h)).min(1.0);
    (((f64::from(w) * s).round() as i32).max(1), ((f64::from(h) * s).round() as i32).max(1))
}

/// Seconds as the player shows them.
pub(crate) fn clock(s: i64) -> String {
    let s = s.max(0);
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_known_by_its_ending() {
        let kind = |n: &str| kind_of(Path::new(n), false, false);
        assert_eq!((kind("A.PDF"), kind("a.mkv"), kind("a.Flac"), kind("notes.md")), (Kind::Pdf, Kind::Film, Kind::Sound, Kind::Text));
        assert_eq!((kind(".gitignore"), kind("LICENSE"), kind("a.docx")), (Kind::Text, Kind::Other, Kind::Other));
        assert_eq!(kind_of(Path::new("a.pdf"), true, false), Kind::Folder); // a folder may be called that
        assert_eq!(kind_of(Path::new("a.jpg"), false, true), Kind::Picture);
    }

    #[test]
    fn a_program_is_no_text() {
        assert!(looks_text(b"MIT License\r\n\tCopyright") && looks_text(&[0xFF, 0xFE, b'a', 0]));
        assert!(!looks_text(b"MZ\x90\0\x03") && !looks_text(b""));
    }

    #[test]
    fn text_is_read_in_its_own_encoding() {
        assert_eq!(decode(&[0xFF, 0xFE, 0xE9, 0]).as_deref(), Some("é"));
        assert_eq!(decode(&[0xFE, 0xFF, 0, 0xE9]).as_deref(), Some("é"));
        assert_eq!(decode(b"\xEF\xBB\xBFol\xC3\xA1").as_deref(), Some("olá"));
        assert_eq!(decode(b"ol\xC3").as_deref(), Some("ol")); // the read ended inside a character
        assert_eq!(decode(b"ol\xE1 x"), None); // the code page of the system
        assert_eq!(lines("a\tb\r\nc\0d\n"), ["a    b", "cd"]);
    }

    #[test]
    fn a_picture_fits_and_never_grows() {
        assert_eq!(fit((4000, 2000), (1000, 800)), (1000, 500));
        assert_eq!(fit((40, 20), (1000, 800)), (40, 20));
        assert_eq!(fit((0, 20), (1000, 800)), (0, 0));
        assert_eq!((clock(65), clock(3700), clock(-4)), ("1:05".into(), "1:01:40".into(), "0:00".into()));
    }
}
