//! What is a banner of Windows, who shows a notification and where a banner may stand. Pure.

use crate::ToastMode;

/// A banner is about 396 px wide (at 100 %), as high as its texts and at a side of its monitor. The same process has other
/// windows: one of a single pixel, and on older builds panels as high as the screen.
pub(super) fn is_banner(r: [i32; 4], mon: [i32; 4], scale: f32) -> bool {
    let (w, h) = ((r[2] - r[0]) as f32 / scale.max(0.5), r[3] - r[1]);
    (340.0..=460.0).contains(&w) && (0..(mon[3] - mon[1]) * 4 / 5).contains(&h) && (r[2] == mon[2] || r[0] == mon[0])
}

/// Windows would show the notifications, over our bar: the bar's own cards replace its banners. Not next to a taskbar of
/// Explorer, and not when the notifications may not be read.
pub(crate) fn takes_over(mode: ToastMode, native_host: bool, explorer: bool, denied: bool) -> bool {
    mode != ToastMode::Off && native_host && !explorer && !denied
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Control { None, Close, Button, Send, Field, List }

/// What a part of the banner (its automation id and kind) is for: a button of the app, its reply field and the button beside
/// that field, a list to choose from ("Snooze for..."), or Windows' own buttons.
pub(super) fn control(id: &str, button: bool, field: bool, list: bool) -> Control {
    match id {
        _ if list => Control::List,
        _ if field => Control::Field,
        "DismissButton" => Control::Close,
        "BuddyButton" if button => Control::Send,
        _ if button && id != "SettingsButton" && !id.starts_with("Expand") => Control::Button,
        _ => Control::None,
    }
}

/// A notification of the banner (title, text) is the one with this title and these texts: the card has all the texts of a
/// notification in one, the banner's first text is one of them.
pub(crate) fn same_note(banner: (&str, &str), card: (&str, &str)) -> bool {
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    same_text(banner.0, card.0) && plain(card.1).contains(&plain(banner.1))
}

/// Where a banner that lies over `bar` goes instead: beside it, on the side that looks into the screen.
pub(super) fn beside(r: [i32; 4], bar: [i32; 4], mon: [i32; 4]) -> Option<(i32, i32)> {
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    if h <= 0 || r[0] >= bar[2] || r[2] <= bar[0] || r[1] >= bar[3] || r[3] <= bar[1] {
        return None;
    }
    let (x, y) = if bar[2] - bar[0] >= bar[3] - bar[1] {
        (r[0], if bar[1] + bar[3] > mon[1] + mon[3] { bar[1] - h } else { bar[3] })
    } else {
        (if bar[0] + bar[2] > mon[0] + mon[2] { bar[0] - w } else { bar[2] }, r[1])
    };
    (x >= mon[0] && y >= mon[1] && x + w <= mon[2] && y + h <= mon[3]).then_some((x, y))
}

/// The same text, whatever its line breaks and spaces.
pub(super) fn same_text(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: [i32; 4] = [0, 0, 1920, 1080];

    #[test]
    fn a_banner_is_told_from_the_other_windows_of_its_process() {
        assert!(is_banner([1524, 928, 1920, 1080], MON, 1.0));
        assert!(is_banner([1524, 1080, 1920, 1080], MON, 1.0)); // before its texts are laid out
        assert!(is_banner([1326, 780, 1920, 1080], MON, 1.5));
        assert!(is_banner([1524, 832, 1920, 1032], MON, 1.0)); // moved over the bar
        assert!(!is_banner([0, 0, 1, 1], MON, 1.0));
        assert!(!is_banner([1524, 0, 1920, 1080], MON, 1.0)); // a panel
        assert!(!is_banner([700, 300, 1096, 500], MON, 1.0));
    }

    #[test]
    fn cards_replace_banners_only_without_explorers_taskbar() {
        assert!(takes_over(ToastMode::Auto, true, false, false) && takes_over(ToastMode::Always, true, false, false));
        assert!(!takes_over(ToastMode::Off, true, false, false));
        assert!(!takes_over(ToastMode::Always, true, true, false)); // Explorer is the shell
        assert!(!takes_over(ToastMode::Auto, true, false, true)); // no access to the notifications
        assert!(!takes_over(ToastMode::Auto, false, false, false)); // no banner to replace: the card alone, as ever
    }

    #[test]
    fn the_parts_of_a_banner_are_told_apart() {
        assert_eq!(control("VerbButton", true, false, false), Control::Button);
        assert_eq!(control("BuddyButton", true, false, false), Control::Send);
        assert_eq!(control("", false, true, false), Control::Field);
        assert_eq!(control("", false, false, true), Control::List);
        assert_eq!(control("DismissButton", true, false, false), Control::Close);
        for id in ["SettingsButton", "ExpandButton"] { assert_eq!(control(id, true, false, false), Control::None); }
        assert_eq!(control("Title", false, false, false), Control::None);
    }

    #[test]
    fn a_notification_is_found_by_its_title_and_text() {
        assert!(same_note(("Ana", "Tudo bem?"), ("Ana", "Tudo  bem?\nchat.example")));
        assert!(!same_note(("Ana", "Tudo bem?"), ("Ana", "Oi")) && !same_note(("Bia", "Oi"), ("Ana", "Oi")));
        assert!(same_note(("Ana", ""), ("Ana", "")));
    }

    #[test]
    fn a_banner_over_the_bar_moves_beside_it() {
        let r = [1524, 928, 1920, 1080];
        assert_eq!(beside(r, [0, 1032, 1920, 1080], MON), Some((1524, 880)));
        assert_eq!(beside([1524, 880, 1920, 1032], [0, 1032, 1920, 1080], MON), None); // already there
        assert_eq!(beside(r, [1860, 0, 1920, 1080], MON), Some((1464, 928)));
        assert_eq!(beside([0, 0, 396, 152], [0, 0, 1920, 48], MON), Some((0, 48)));
        assert_eq!(beside([1524, 1080, 1920, 1080], [0, 1032, 1920, 1080], MON), None); // empty yet
        assert_eq!(beside(r, [0, 100, 1920, 1080], MON), None); // no room
        assert!(same_text("a  b\nc", "a b c") && !same_text("a b", "ab"));
    }
}
