//! The app-icon size rule, kept free of Windows calls so it can be tested on any host.
//!
//! Two settings decide it: the bar size (small / normal / large / very small) and the app-icon size
//! (Auto, or 16 / 20 / 24 / 28 / 32 px). Auto follows Explorer: 16 / 24 / 32 px with the
//! bar size. The general "Icons" percentage scales the bar's other symbols (Start, tray,
//! clock and so on), not the app icons: applying it on top of Auto made the default 48 px
//! bar draw 14 px app icons (#490). "Use Icons" for the glyph buttons scales the Icons
//! percentage of the app icon size, with a floor at the smallest offered size (#3763).

/// The app-icon sizes the settings offer, logical px; anything else in the file reads as the nearest one.
pub const APP_ICON_SIZES: [u32; 5] = [16, 20, 24, 28, 32];

/// What Auto draws: Explorer's icon for each bar size (small / normal / large / very small).
const AUTO: [i32; 4] = [16, 24, 32, 16];

/// The nearest offered size to `v` (a tie keeps the smaller one: 30 -> 28).
pub fn nearest(v: u32) -> i32 {
    APP_ICON_SIZES
        .iter()
        .copied()
        .min_by_key(|&s| s.abs_diff(v))
        .unwrap_or(24) as i32
}

/// The app icon's size in logical px, before the display scale: follows the bar size when
/// `setting` is 0 (Auto), else the chosen size rounded to the nearest one offered.
/// `icons_pct` is the general "Icons" percentage; see the module comment for why Auto ignores it.
pub fn logical(bar_size: u8, icons_pct: u8, setting: u32) -> i32 {
    let _ = icons_pct; // the general "Icons" percentage is for the bar's other symbols, not the app icon
    match setting {
        0 => AUTO[bar_size as usize % AUTO.len()],
        px => nearest(px),
    }
}

/// The side of the box the ink of a line symbol (the gear, Search, Task View, Recycle Bin) fills next to app icons of
/// `app` px: three quarters of them at the default 60% of the "Icons" setting, never more than the app icon itself.
pub fn mark(app: i32, icons_pct: u8) -> i32 {
    (app * 3 * icons_pct as i32 / 240).clamp(app / 2, app.max(1))
}

/// The same for a button size the user chose: a font's symbol leaves about an eighth of its size empty.
pub fn chosen_mark(px: i32) -> i32 {
    (px * 7 / 8).max(1)
}

/// A tile of the four-square Start logo next to app icons of `app` px: 21 px in all beside a 24 px icon, solid squares look larger than drawings.
pub fn auto_tile(app: i32) -> i32 {
    ((app * 10 + 12) / 24).max(1)
}

/// Scale a logical px size once with the display scale, keeping a logical pixel free on either
/// side when the bar compresses its buttons.
fn scaled_px(px: i32, scale: f32, slot: i32) -> i32 {
    let margin = (scale as i32).max(1);
    ((px as f32 * scale).round() as i32).min(slot - 2 * margin).max(1)
}

/// The fixed taskbar button size in device px, including Start, shortcuts and power.
/// Auto (0) and invalid values return None so the Start logo keeps its own sizing rule.
pub fn navigation_px(setting: u32, scale: f32, slot: i32) -> Option<i32> {
    if !APP_ICON_SIZES.contains(&setting) { return None; }
    Some(scaled_px(setting as i32, scale, slot))
}

/// The requested width includes the gap between the two tiles.
pub fn start_tile(px: Option<i32>, gap: i32, original: i32) -> i32 {
    px.map_or(original, |width| (width / 2 - gap).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_icons_keep_auto_and_invalid_values_on_the_original_path() {
        for setting in [0, 1, 15, 21, 33, u32::MAX] {
            assert_eq!(navigation_px(setting, 1.0, 56), None);
        }
    }

    #[test]
    fn navigation_icons_scale_once_and_leave_room_in_crowded_buttons() {
        for size in APP_ICON_SIZES {
            assert_eq!(navigation_px(size, 1.0, 56), Some(size as i32));
        }
        assert_eq!(navigation_px(24, 1.25, 70), Some(30));
        assert_eq!(navigation_px(24, 2.0, 112), Some(48));
        assert_eq!(navigation_px(32, 1.0, 16), Some(14));
        assert_eq!(navigation_px(32, 1.0, 0), Some(1));
        assert_eq!(start_tile(Some(24), 1, 6), 11);
        assert_eq!(start_tile(Some(48), 2, 12), 22);
        assert_eq!(start_tile(None, 1, 6), 6);
        assert_eq!(start_tile(Some(1), 1, 6), 1);
    }

    #[test]
    fn symbols_keep_their_share_of_the_app_icon() {
        assert_eq!([16, 24, 32].map(|app| mark(app, 60)), [12, 18, 24]);
        assert_eq!(mark(24, 50), 15);
        assert_eq!(mark(24, 100), 24); // as large as the app icons, not larger
        assert_eq!([16, 24, 32, 48].map(auto_tile), [7, 10, 13, 20]);
        assert!([16, 24, 32].iter().all(|&app| 2 * auto_tile(app) < app + 1));
        assert_eq!(chosen_mark(24), 21);
    }

    #[test]
    fn auto_follows_the_bar_size_not_the_icon_percentage() {
        // a normal bar draws Explorer's 24 px icon whatever the "Icons" percentage says
        assert_eq!(logical(1, 60, 0), 24);
        assert_eq!(logical(1, 100, 0), 24);
        assert_eq!(logical(0, 60, 0), 16);
        assert_eq!(logical(2, 60, 0), 32);
        assert_eq!(logical(3, 60, 0), 16); // very small: the small bar's icon
    }

    #[test]
    fn a_chosen_size_is_used_as_offered() {
        assert_eq!(logical(1, 60, 16), 16);
        assert_eq!(logical(1, 60, 24), 24);
        assert_eq!(logical(1, 60, 32), 32);
        assert_eq!(logical(1, 60, 21), 20); // nearest
        assert_eq!(logical(1, 60, 30), 28); // a tie keeps the first
        assert_eq!(logical(1, 60, 99), 32);
    }
}
