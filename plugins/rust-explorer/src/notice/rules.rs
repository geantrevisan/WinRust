//! How long a notice stays and where the cards go. No Windows call here.
use super::RECT;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tone { Done, Error }

/// More cards than this and the oldest one leaves.
pub(super) const MOST: usize = 3;
/// What is left at least once the pointer leaves a card it had stopped.
pub(super) const AFTER_HOVER_MS: u32 = 3000;

/// Reading time: a failure stays longer than a confirmation, and a longer text longer than a short one.
pub(super) fn life_ms(tone: Tone, text: &str) -> u32 {
    let base = match tone { Tone::Done => 6000, Tone::Error => 8000 };
    base + (text.chars().count() as u32).saturating_sub(60) * 40
}

/// Short enough to be read in passing: a list of failed files is not, and a card would cut it.
pub(super) fn fits(text: &str) -> bool {
    text.trim().lines().count() <= 4 && text.chars().count() <= 260
}

/// A box parts what failed from why by an empty line; a card has no room to spare for one.
pub(super) fn tidy(text: &str) -> String {
    text.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// The cards, oldest first with their sizes, over the bottom of `area`: centred, the newest lowest. A card that finds no
/// room above the others is left out (None).
pub(super) fn stack(area: RECT, sizes: &[(i32, i32)], margin: i32, gap: i32) -> Vec<Option<(i32, i32)>> {
    let mut bottom = area.bottom - margin;
    let mut out = vec![None; sizes.len()];
    for (i, &(w, h)) in sizes.iter().enumerate().rev() {
        if bottom - h < area.top && i + 1 != sizes.len() { break; }
        out[i] = Some((area.left + (area.right - area.left - w) / 2, bottom - h));
        bottom -= h + gap;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_and_long_texts_stay_longer() {
        assert!(life_ms(Tone::Error, "x") > life_ms(Tone::Done, "x"));
        assert!(life_ms(Tone::Done, &"x".repeat(120)) > life_ms(Tone::Done, "x"));
    }

    #[test]
    fn a_list_of_failures_keeps_its_box() {
        assert!(fits("Не удалось открыть «x»\n\nНет доступа"));
        assert!(!fits("1\n2\n3\n4\n5"));
        assert!(!fits(&"x".repeat(261)));
    }

    #[test]
    fn empty_lines_are_left_out() {
        assert_eq!(tidy("a\r\n\r\nb \n"), "a\nb");
    }

    #[test]
    fn the_newest_card_is_lowest_and_always_shown() {
        let area = RECT { left: 100, top: 0, right: 500, bottom: 200 };
        assert_eq!(stack(area, &[(200, 50), (300, 60)], 10, 8), [Some((200, 72)), Some((150, 130))]);
        assert_eq!(stack(area, &[(200, 150), (300, 60)], 10, 8), [None, Some((150, 130))]);
        assert_eq!(stack(area, &[(200, 400)], 10, 8), [Some((200, -210))]);
        assert!(stack(area, &[], 10, 8).is_empty());
    }
}
