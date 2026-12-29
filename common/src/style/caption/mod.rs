//! The minimize, maximize and close buttons a WinRust window draws itself, as the user chose them for all of them
//! (`explorer_look`): the round macOS ones at the left, those of Deepin or GNOME, or Windows' own at the right.
//!
//! Here is where they are and what they reserve (pure); `frame.rs` answers Windows' messages about the frame, `paint.rs` draws.
//! The file manager has its own copy of this for its row of tabs (`plugins/rust-explorer/src/ui/caption.rs`).
use crate::explorer_look::{self, Buttons, Look};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::{HTCAPTION, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT};

mod frame;
mod paint;
pub use frame::Frame;
pub use paint::Inks;

/// The title row of a window that has nothing else to put there, logical px.
pub const ROW_H: i32 = 36;
const LIGHT: i32 = 13; // a round macOS button, and the step from one to the next
const LIGHT_STEP: i32 = 22;
const LIGHTS_LEFT: i32 = 17;
const LIGHTS_W: i32 = 92; // the three with the room around them
const EDGE: i32 = 5; // the part of the top that sizes the window

/// How the three buttons are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Caps {
    /// The three macOS lights at the left.
    Lights,
    /// GNOME's: round plates that are always seen.
    Rounds,
    /// Deepin's: a plate under the pointer only.
    Plates,
    /// Windows' own.
    Flat,
}

impl Caps {
    pub fn of(look: Look, buttons: Buttons) -> Caps {
        match (buttons, look) {
            (Buttons::Mac, _) | (Buttons::Look, Look::Mac) => Caps::Lights,
            (Buttons::Windows, _) | (Buttons::Look, Look::Windows) => Caps::Flat,
            (Buttons::Look, Look::Gnome) => Caps::Rounds,
            (Buttons::Look, Look::Deepin) => Caps::Plates,
        }
    }

    /// The user's choice, read from its files.
    pub fn chosen() -> Caps { Caps::of(explorer_look::look(), explorer_look::buttons()) }

    fn button_w(self) -> i32 { if self == Caps::Flat { 46 } else { 38 } }

    /// What the buttons take of their row at the left and at the right (px).
    pub fn reserve(self, dpi: i32) -> (i32, i32) {
        if self == Caps::Lights { (px(LIGHTS_W, dpi), 0) } else { (0, px(self.button_w(), dpi) * 3) }
    }

    /// The buttons of a window `cw` px wide, in a row `h` px high: hit code and place, from the left.
    pub fn buttons(self, cw: i32, h: i32, dpi: i32) -> [(u32, RECT); 3] {
        if self == Caps::Lights {
            let (step, top) = (px(LIGHT_STEP, dpi), (h - px(LIGHT_STEP, dpi)) / 2);
            return std::array::from_fn(|i| {
                let left = px(LIGHTS_LEFT, dpi) + step * i as i32;
                ([HTCLOSE, HTMINBUTTON, HTMAXBUTTON][i], RECT { left, top, right: left + step, bottom: top + step })
            });
        }
        let w = px(self.button_w(), dpi);
        std::array::from_fn(|i| {
            let left = cw - w * (3 - i as i32);
            ([HTMINBUTTON, HTMAXBUTTON, HTCLOSE][i], RECT { left, top: 0, right: left + w, bottom: h })
        })
    }

    /// What Windows is told about client point (x, y): the sizing edge at the top (none in a maximized window), a button, or
    /// the part to drag the window by where `free` says so.
    pub fn part(self, (cw, h, dpi): (i32, i32, i32), (x, y): (i32, i32), zoomed: bool, free: bool) -> u32 {
        let edge = if zoomed { 0 } else { px(EDGE, dpi) };
        if y < edge {
            return if x < edge * 2 { HTTOPLEFT } else if x >= cw - edge * 2 { HTTOPRIGHT } else { HTTOP };
        }
        let over = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        match self.buttons(cw, h, dpi).iter().find(|(_, r)| over(r)) {
            Some((b, _)) => *b,
            None if free => HTCAPTION,
            None => HTCLIENT,
        }
    }
}

fn px(v: i32, dpi: i32) -> i32 { v * dpi / 96 }

fn is_button(hit: u32) -> bool { matches!(hit, HTMINBUTTON | HTMAXBUTTON | HTCLOSE) }

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Caps; 4] = [Caps::Lights, Caps::Rounds, Caps::Plates, Caps::Flat];
    const DPIS: [i32; 4] = [96, 120, 144, 192];

    #[test]
    fn the_buttons_follow_the_look_until_they_are_chosen() {
        let all = |b| explorer_look::LOOKS.map(|l| Caps::of(l, b)); // macOS, Deepin, GNOME, Windows
        assert_eq!(all(Buttons::Look), [Caps::Lights, Caps::Plates, Caps::Rounds, Caps::Flat]);
        assert_eq!(all(Buttons::Mac), [Caps::Lights; 4]);
        assert_eq!(all(Buttons::Windows), [Caps::Flat; 4]);
    }

    #[test]
    fn the_buttons_stay_in_what_is_reserved_and_do_not_touch() {
        for (dpi, caps) in DPIS.into_iter().flat_map(|d| ALL.map(|c| (d, c))) {
            let (cw, h) = (px(820, dpi), px(ROW_H, dpi));
            let (left, right) = caps.reserve(dpi);
            assert_eq!((left > 0, right > 0), (caps == Caps::Lights, caps != Caps::Lights), "one side only");
            let all = caps.buttons(cw, h, dpi);
            assert!(all.windows(2).all(|p| p[0].1.right <= p[1].1.left), "{caps:?} {dpi}");
            for (_, r) in all {
                assert!(r.top >= 0 && r.bottom <= h && r.right > r.left && r.bottom > r.top);
                assert!(if caps == Caps::Lights { r.left > 0 && r.right <= left } else { r.left >= cw - right && r.right <= cw });
            }
        }
        assert_eq!((Caps::Lights.reserve(96), Caps::Flat.reserve(96), Caps::Rounds.reserve(144)), ((92, 0), (0, 138), (0, 171)));
    }

    #[test]
    fn every_point_of_the_row_has_its_hit_code() {
        for (dpi, caps) in DPIS.into_iter().flat_map(|d| ALL.map(|c| (d, c))) {
            let row = (px(1000, dpi), px(ROW_H, dpi), dpi);
            for (b, r) in caps.buttons(row.0, row.1, dpi) {
                let mid = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                assert_eq!((caps.part(row, mid, false, true), caps.part(row, mid, true, false)), (b, b), "{caps:?} {dpi}");
            }
            let at = |x, y, free| caps.part(row, (px(x, dpi), px(y, dpi)), false, free);
            assert_eq!((at(500, 18, true), at(500, 18, false), at(500, 60, false)), (HTCAPTION, HTCLIENT, HTCLIENT));
            assert_eq!((at(500, 2, true), at(3, 2, true), at(998, 2, true)), (HTTOP, HTTOPLEFT, HTTOPRIGHT));
        }
    }

    #[test]
    fn a_maximized_window_has_its_close_button_in_the_corner_of_the_screen() {
        for (dpi, caps) in DPIS.into_iter().flat_map(|d| [Caps::Flat, Caps::Plates, Caps::Rounds].map(|c| (d, c))) {
            let row = (px(1920, dpi), px(ROW_H, dpi), dpi);
            assert_eq!(caps.part(row, (row.0 - 1, 0), true, true), HTCLOSE, "{caps:?} {dpi}");
            assert_eq!(caps.part(row, (500, 0), true, true), HTCAPTION);
        }
    }
}
