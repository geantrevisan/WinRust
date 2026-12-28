//! The strip's colours: those of the theme, or as on a Mac (`Opt::MenuBarLook`), where only the texts stand over the wallpaper
//! and are white or black by how light it is.

use super::*;
use crate::paint::see;

const SAMPLE_MS: u64 = 3000;
const MAC_PERCENT: u8 = 20; // how much of the tint a Mac-like strip has until the user sets the opacity

thread_local! {
    static UNDER: Cell<(u64, Option<bool>)> = const { Cell::new((0, None)) }; // when the screen was looked at, and whether it is light there
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Skin {
    pub on: u32, // what it is painted on
    pub text: u32,
    pub dim: u32,
    pub accent: u32,
    pub hover: u32,
    pub active: u32,
    pub track: u32,
    pub line: Option<u32>,
}

pub(super) fn mac_like() -> bool {
    opt(Opt::MenuBarLook) == 1
}

/// The strip's opacity: its own, else the bar's; a Mac-like one is nearly clear.
fn percent() -> u8 {
    see::percent(Opt::MenuBarOpacity).unwrap_or_else(|| if mac_like() { MAC_PERCENT } else { i18n::style::bar_opacity() })
}

pub(super) fn alpha() -> u8 {
    ((percent().min(100) as u32 * 255 / 100) as u8).max(1) // 0 would let the clicks through
}

impl Skin {
    pub(super) fn now() -> Skin {
        let p = pal();
        if !mac_like() {
            return Skin { on: p.bg, text: p.text, dim: p.dim, accent: p.accent, hover: p.hover, active: p.active, track: mix(p.bg, p.text, 0.12), line: Some(p.line) };
        }
        let light = UNDER.get().1.unwrap_or(false);
        let (on, text) = if light { (rgb(255, 255, 255), rgb(0, 0, 0)) } else { (rgb(0, 0, 0), rgb(255, 255, 255)) };
        Skin { on, text, dim: mix(on, text, 0.78), accent: p.accent, line: None, ..Skin::plain(on, text) }
    }

    fn plain(on: u32, text: u32) -> Skin {
        Skin { on, text, dim: text, accent: text, hover: mix(on, text, 0.14), active: mix(on, text, 0.24), track: mix(on, text, 0.18), line: None }
    }

    /// The same on another ground: the see-through strip is painted on black and on white.
    pub(super) fn over(self, on: u32) -> Skin {
        let Skin { text, dim, accent, .. } = self;
        Skin { dim, accent, line: self.line.map(|_| mix(on, text, 0.14)), ..Skin::plain(on, text) }
    }
}

/// The date and the time as a Mac writes them: the weekday, the day and the month, then the time.
pub(super) unsafe fn clock() -> String {
    let t = display_now();
    let mut a = [0u16; 60];
    let n = GetDateFormatW(0x0400, 0, &t, wide("ddd d MMM").as_ptr(), a.as_mut_ptr(), 60).max(1) as usize - 1;
    format!("{}   {}", String::from_utf16_lossy(&a[..n]).replace('.', ""), clock_texts().0).replace('\n', " ")
}

/// Whether the ground under the strip counts as light, from how light it is (0..=255). It changes its mind late.
fn lightness(level: u32, was: Option<bool>) -> bool {
    level > if was == Some(true) { 135 } else { 165 }
}

/// How light the screen is under a strip that shows `seen` where only its tint `tint` with the alpha `a` lies over it.
fn under(seen: u32, tint: u32, a: u8) -> u32 {
    let a = a as i64;
    ((seen as i64 * 255 - tint as i64 * a) / (255 - a).max(1)).clamp(0, 255) as u32
}

/// Looks at the wallpaper now and then: true when the texts have to change their colour.
pub(super) unsafe fn look(h: HWND) -> bool {
    let a = alpha();
    let (at, was) = UNDER.get();
    let now = now_ms();
    if !mac_like() || a > 200 || now.saturating_sub(at) < if was.is_some() { SAMPLE_MS } else { 0 } || !see::shown(h) { return false; }
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    let w = r.right - r.left;
    let screen = GetDC(null_mut());
    let mut one = crate::surface::Surface::default();
    let mut light = was;
    // the second row: nothing but the tint is ever painted there
    if one.resize(screen, w, 1, true) && !one.bits.is_null() && BitBlt(one.dc, 0, 0, w, 1, screen, r.left, r.top + 1, SRCCOPY) != 0 {
        GdiFlush();
        let px = std::slice::from_raw_parts(one.bits, w as usize);
        let sum: u64 = px.iter().map(|p| (((p >> 16 & 255) * 54 + (p >> 8 & 255) * 183 + (p & 255) * 19) >> 8) as u64).sum();
        let tint = if was.unwrap_or(false) { 255 } else { 0 };
        light = Some(lightness(under((sum / w.max(1) as u64) as u32, tint, a), was));
    }
    drop(one);
    ReleaseDC(null_mut(), screen);
    UNDER.set((now, light));
    light.unwrap_or(false) != was.unwrap_or(false)
}

#[test]
fn the_ground_is_told_from_what_the_strip_shows() {
    assert_eq!(under(160, 0, 51), 200); // 20 % black over 200
    assert_eq!(under(171, 255, 51), 150); // 20 % white over 150
    assert!(lightness(200, None) && !lightness(150, Some(false)) && lightness(150, Some(true)), "white texts stay white for a while");
}
