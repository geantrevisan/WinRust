//! Which settings belong in the file.

pub(super) const ENHANCEMENTS: &str = r"HKCU\Software\WinRust\Enhancements";

/// `%APPDATA%\topbar-*.txt` that are no settings: what was used or typed, the state of Windows' own taskbar, and the
/// program of the Start button, which a file from somebody else must not choose.
const NOT_BAR: [&str; 7] = [
    "topbar-recent.txt", "topbar-usage.txt", "topbar-days.txt", "topbar-taskbar-state.txt", "topbar-explorer-pin.txt",
    "topbar-start-program.txt", "topbar-before-theme.txt",
];

/// Lists and texts of the bar: restoring a file without them leaves them alone.
const BAR_LISTS: [&str; 5] = ["topbar-reminders.txt", "topbar-my-themes.txt", "topbar-pin-order.txt", "topbar-shot.txt", "topbar-app-colors.txt"];

const WINRUST: [&str; 26] = [
    "atmosphere.txt", "calc-mode.txt", "desktop-icons-hidden.txt", "fences.txt", "file-tags.txt", "folder-labels.txt", "folder-look.txt",
    "folder-opacity.txt", "folder-buttons.txt", "folder-style.txt", "looks.txt", "notepad-font.txt", "notepad-wrap.txt", "notice-apps.txt",
    "player-volume.txt", "quick-access-onedrive-hidden.txt", "rust-explorer-pins.txt", "search-exclude.txt", "search-pins.txt", "shortcuts.txt",
    "start-menu.txt", "tiles.txt", "tiles-oxid.txt", "tools-style.txt", "weather.txt", "workspaces.txt",
];

/// rust-explorer: `folder-program.txt` names a program to start, the others are caches.
const NOT_EXPLORER: [&str; 4] = ["folder-program.txt", "smart-sizes", "window.txt", "desktop-icons.backup.txt"];

fn plain(name: &str, dots: bool) -> bool {
    !name.is_empty() && name.len() <= 80 && !name.starts_with('.') && !name.contains("..")
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || (dots && b == b'.'))
}

/// `place` names a setting that may be read into a file and written from one. Nothing else may leave or enter the computer.
pub(super) fn wanted(place: &str) -> bool {
    let Some((root, rest)) = place.split_once('/') else { return false };
    match (root, rest.split_once('/')) {
        ("enhance", None) => !rest.is_empty() && rest.len() <= 40 && rest.bytes().all(|b| b.is_ascii_alphanumeric()),
        ("shared", None) => crate::style::SHARED_FILES.contains(&rest) && !matches!(rest, "oxid-welcome.txt" | "glass-screens.txt"),
        ("user", None) => rest.starts_with("topbar-") && rest.ends_with(".txt") && plain(rest, true) && !NOT_BAR.contains(&rest),
        ("user", Some(("WinRust", name))) => WINRUST.contains(&name),
        ("user", Some(("rust-explorer", name))) => (plain(name, false) || (name.ends_with(".txt") && plain(name, true))) && !NOT_EXPLORER.contains(&name),
        ("user", Some(("rtaskmgr", name))) => name == "settings.ini",
        _ => false,
    }
}

/// A switch or number of the bar, or a marker file of the file manager: when it is not there, it is off.
pub(super) fn is_option(place: &str) -> bool {
    match place.strip_prefix("user/") {
        Some(p) if !p.contains('/') => !BAR_LISTS.contains(&p),
        Some(p) => p.strip_prefix("rust-explorer/").is_some_and(|n| !n.contains('.')),
        None => false,
    }
}

pub(super) fn enhancement<'a>(place: &'a str, bytes: &[u8]) -> Option<(&'a str, u32)> {
    Some((place.strip_prefix("enhance/")?, std::str::from_utf8(bytes).ok()?.parse().ok()?))
}
