//! What Search opens (`Opt::SearchWith`), from the bar, the menu bar and Win+S alike.

use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum With {
    /// The search card of rust-search, or Start's own search without it.
    Card,
    /// The file search of Rust Explorer.
    Explorer,
    Start,
    /// Windows' own search.
    Windows,
}

fn explorer() -> Option<PathBuf> {
    std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"rust-explorer\rust-explorer.exe")).filter(|p| p.is_file())
}

fn wanted(v: u32, explorer: bool) -> With {
    match v {
        1 if explorer => With::Explorer,
        2 => With::Start,
        3 => With::Windows,
        _ => With::Card,
    }
}

pub(crate) fn wanted_now() -> With {
    wanted(opt(Opt::SearchWith), explorer().is_some())
}

/// Opens the user's choice; false when that is the card, which the callers open as they always did.
pub(crate) unsafe fn open_other() -> bool {
    match wanted_now() {
        With::Card => return false,
        With::Explorer => {
            AllowSetForegroundWindow(u32::MAX);
            if let Some(exe) = explorer() { shared::spawn(move || { i18n::launch::executable_args(&exe, &["--find"]); }); }
        }
        With::Start => fly::toggle_click(fly::Kind::Start),
        With::Windows => open(&wide("ms-search:")),
    }
    true
}

#[test]
fn without_explorer_its_search_is_the_card() {
    assert_eq!([0, 1, 2, 3, 9].map(|v| wanted(v, true)), [With::Card, With::Explorer, With::Start, With::Windows, With::Card]);
    assert_eq!(wanted(1, false), With::Card);
}
