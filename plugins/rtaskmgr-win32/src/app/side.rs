//! The side bar: where its pages are, and whether it shows their names.
use super::*;

/// The window is wide enough for the names from here on, in logical px, unless the user chose for themselves.
const WIDE: f64 = 1120.0;
const TOP: f64 = 56.0;
const ITEM_H: f64 = 38.0;
const GAP: f64 = 14.0;
/// What this task manager adds to Windows' own, from the top.
const EXTRA: [Page; 4] = [Page::Insights, Page::Faults, Page::Rules, Page::Boost];

/// `choice` is `Settings::nav`: 0 follows the width, 1 names, 2 only icons.
pub(super) fn open(choice: u8, width: f64) -> bool {
    match choice {
        1 => true,
        2 => false,
        _ => width >= WIDE,
    }
}

/// The pages from the top: the lists of Windows' own task manager, then what this one adds. The settings are at the bottom.
/// In the order of `NAV`.
pub(super) fn items(w: i32, h: i32, s: f64) -> Vec<R> {
    let px = |v: f64| (v * s).round() as i32;
    let extra = |p: Page| EXTRA.iter().position(|&e| e == p);
    let main_end = px(TOP) + px(ITEM_H) * NAV.iter().filter(|n| extra(n.0).is_none() && n.0 != Page::Settings).count() as i32;
    let (mut main, more) = (px(TOP), main_end + px(GAP));
    let mut out: Vec<R> = NAV.iter().map(|n| {
        let y = extra(n.0).map_or(main, |i| more + i as i32 * px(ITEM_H));
        if extra(n.0).is_none() && n.0 != Page::Settings {
            main += px(ITEM_H);
        }
        R::new(0, y, w, y + px(ITEM_H))
    }).collect();
    let top = (h - px(ITEM_H) - px(8.0)).max(more + EXTRA.len() as i32 * px(ITEM_H));
    if let Some(i) = NAV.iter().position(|n| n.0 == Page::Settings) {
        out[i] = R::new(0, top, w, top + px(ITEM_H));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_width_until_the_user_chooses() {
        assert!(!open(0, 870.0) && open(0, 1134.0));
        assert!(open(1, 500.0) && !open(2, 3000.0));
    }

    #[test]
    fn pages_do_not_overlap_and_the_settings_are_last() {
        for (h, s) in [(400, 1.0), (740, 1.0), (1500, 1.5)] {
            let all = items(200, h, s);
            assert_eq!(all.len(), NAV.len());
            let mut by_top = all.clone();
            by_top.sort_by_key(|r| r.t);
            assert!(by_top.windows(2).all(|p| p[0].b <= p[1].t), "{h} {s}");
            let set = NAV.iter().position(|n| n.0 == Page::Settings).unwrap();
            assert_eq!(all[set], *by_top.last().unwrap());
        }
    }
}
