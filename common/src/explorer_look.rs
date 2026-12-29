//! How the windows of rust-explorer look: `%APPDATA%\WinRust\folder-look.txt`, and how see-through they are:
//! `folder-opacity.txt`. `folder-buttons.txt`: whose minimize, maximize and close buttons they have, and with them the other windows of WinRust (`style::caption`). The file manager's View menu and WinRust Settings change them, then send `style::broadcast`.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Look { Windows, Mac, Deepin, Gnome }

pub const LOOKS: [Look; 4] = [Look::Mac, Look::Deepin, Look::Gnome, Look::Windows];
/// The buttons of WinRust's windows: those of the file manager's look, the macOS ones at the left, or the usual ones of Windows at the right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Buttons { Look, Mac, Windows }

pub const BUTTONS: [Buttons; 3] = [Buttons::Look, Buttons::Mac, Buttons::Windows];
/// How solid a window can be, percent. Names are hard to read below the last one.
pub const OPACITIES: [u8; 6] = [100, 95, 90, 85, 80, 70];

impl Look {
    fn name(self) -> &'static str {
        match self { Look::Windows => "windows", Look::Mac => "mac", Look::Deepin => "deepin", Look::Gnome => "gnome" }
    }

    /// The name people see: brands, the same in every language.
    pub fn title(self) -> &'static str {
        match self { Look::Windows => "Windows", Look::Mac => "macOS", Look::Deepin => "Deepin", Look::Gnome => "Linux (GNOME)" }
    }

    /// No file or an unknown word: the macOS look.
    fn parse(s: &str) -> Look { LOOKS.into_iter().find(|l| l.name().eq_ignore_ascii_case(s.trim())).unwrap_or(Look::Mac) }
}

impl Buttons {
    fn name(self) -> &'static str {
        match self { Buttons::Look => "look", Buttons::Mac => "mac", Buttons::Windows => "windows" }
    }

    pub fn title(self) -> &'static str {
        match self {
            Buttons::Look => crate::t!("Как во внешнем виде", "Same as the appearance", ar: "مثل المظهر", ja: "外観に合わせる", pt: "Igual à aparência", zh: "跟随外观", es: "Igual que la apariencia", de: "Wie die Darstellung", fr: "Comme l’apparence", tr: "Görünümle aynı", tw: "跟隨外觀", ko: "모양에 맞춤", uk: "Як у вигляді", pl: "Tak jak wygląd"),
            Buttons::Mac => crate::t!("macOS (слева)", "macOS (left)", ar: "macOS (يسار)", ja: "macOS (左)", pt: "macOS (à esquerda)", zh: "macOS（左侧）", es: "macOS (izquierda)", de: "macOS (links)", fr: "macOS (à gauche)", tr: "macOS (solda)", tw: "macOS（左側）", ko: "macOS(왼쪽)", uk: "macOS (ліворуч)", pl: "macOS (po lewej)"),
            Buttons::Windows => crate::t!("Windows (справа)", "Windows (right)", ar: "Windows (يمين)", ja: "Windows (右)", pt: "Windows (à direita)", zh: "Windows（右侧）", es: "Windows (derecha)", de: "Windows (rechts)", fr: "Windows (à droite)", tr: "Windows (sağda)", tw: "Windows（右側）", ko: "Windows(오른쪽)", uk: "Windows (праворуч)", pl: "Windows (po prawej)"),
        }
    }

    /// No file or an unknown word: the usual ones of Windows, whatever the look; the others are for who picks them.
    fn parse(s: &str) -> Buttons { BUTTONS.into_iter().find(|b| b.name().eq_ignore_ascii_case(s.trim())).unwrap_or(Buttons::Windows) }
}

fn dir() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("WinRust") }

fn read(dir: &Path, file: &str) -> String { std::fs::read_to_string(dir.join(file)).unwrap_or_default() }

fn opacity_in(dir: &Path) -> u8 {
    read(dir, "folder-opacity.txt").trim().parse().ok().filter(|v| OPACITIES.contains(v)).unwrap_or(100)
}

fn save(dir: &Path, file: &str, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(file), text)
}

pub fn look() -> Look { Look::parse(&read(&dir(), "folder-look.txt")) }
pub fn set_look(l: Look) -> std::io::Result<()> { save(&dir(), "folder-look.txt", l.name()) }
pub fn buttons() -> Buttons { Buttons::parse(&read(&dir(), "folder-buttons.txt")) }
pub fn set_buttons(b: Buttons) -> std::io::Result<()> { save(&dir(), "folder-buttons.txt", b.name()) }
pub fn opacity() -> u8 { opacity_in(&dir()) }
pub fn set_opacity(percent: u8) -> std::io::Result<()> { save(&dir(), "folder-opacity.txt", &percent.to_string()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_comes_back_as_it_was_saved_and_a_strange_file_is_harmless() {
        for l in LOOKS { assert_eq!(Look::parse(l.name()), l); }
        assert_eq!((Look::parse(""), Look::parse(" GNOME\n"), Look::parse("amiga")), (Look::Mac, Look::Gnome, Look::Mac));
        for b in BUTTONS { assert_eq!(Buttons::parse(b.name()), b); }
        assert_eq!((Buttons::parse(""), Buttons::parse("MAC\r\n")), (Buttons::Windows, Buttons::Mac));
        let d = std::env::temp_dir().join(format!("winrust-look-test-{}", std::process::id()));
        assert_eq!(opacity_in(&d), 100);
        for (text, want) in [("85", 85), ("3", 100), ("abc", 100)] {
            save(&d, "folder-opacity.txt", text).unwrap();
            assert_eq!(opacity_in(&d), want, "{text}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
