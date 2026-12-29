//! See-through panels (`Opt::PanelOpacity`): the background lets the desktop through and what is written on it stays solid.
//! A panel is painted as always; its last step, `blit`, gives every pixel an alpha by how far it is from the background.

use super::*;

struct Shown { canvas: crate::surface::Surface, size: (i32, i32), level: u8 }

thread_local! {
    static SHOWN: RefCell<HashMap<isize, Shown>> = RefCell::default();
    static REFUSED: Cell<bool> = const { Cell::new(false) }; // Windows did not take such a picture: panels are solid until the next start
}

/// An opacity option as a percent: 0 is "not set", the rest is the percent and one.
pub(crate) fn percent(o: Opt) -> Option<u8> {
    crate::island::decode_island_opacity(opt(o))
}

#[cfg(test)]
thread_local! { pub(crate) static TRY: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) }; }

/// What the window shows now: its size and its premultiplied pixels.
#[cfg(test)]
pub(crate) unsafe fn picture(hwnd: HWND) -> Option<((i32, i32), Vec<u32>)> {
    SHOWN.with_borrow(|all| all.get(&(hwnd as isize)).filter(|s| s.size.0 > 0)
        .map(|s| (s.size, std::slice::from_raw_parts(s.canvas.bits, (s.size.0 * s.size.1) as usize).to_vec())))
}

/// The alpha of the panels' background; 255 paints them the plain way.
pub(crate) fn panel_alpha() -> u8 {
    #[cfg(test)]
    if let Some(a) = TRY.get() { return a; }
    percent(Opt::PanelOpacity).map_or(255, surface::bar_alpha_of)
}

/// Whether panels are shown with an alpha of their own, each as a whole picture.
pub(crate) fn through() -> bool {
    panel_alpha() < 255 && !REFUSED.get() && !winrust_common::style::style().glass()
}

fn scaled(c: u32, a: u32) -> u32 {
    let ch = |s: u32| (((c >> s & 255) * a + 127) / 255) << s;
    a << 24 | ch(16) | ch(8) | ch(0)
}

/// A pixel over a background of the colour `bg` that has the alpha `a`: the background itself and faint tiles let through, text and
/// icons do not. Premultiplied.
pub(crate) fn veil(px: u32, bg: u32, a: u8) -> u32 {
    let far = [16, 8, 0].map(|s| (px >> s & 255).abs_diff(bg >> s & 255)).into_iter().max().unwrap_or(0);
    scaled(px, a as u32 + (255 - a as u32) * far.min(80) / 80)
}

/// The same picture painted on black and on white tells exactly what was painted: that, over `bg` with the alpha `a`. Premultiplied.
pub(crate) fn matte(black: u32, white: u32, bg: u32, a: u8) -> u32 {
    let through = [16, 8, 0].map(|s| (white >> s & 255).saturating_sub(black >> s & 255)).into_iter().min().unwrap_or(0); // 255: nothing painted
    let under = through * a as u32 / 255;
    let ch = |s: u32| ((black >> s & 255) + (bg >> s & 255) * under / 255).min(255) << s;
    (255 - through + under).min(255) << 24 | ch(16) | ch(8) | ch(0)
}

/// Swaps red and blue: a COLORREF as the value of a DIB's pixel.
pub(crate) fn dib(c: u32) -> u32 {
    c >> 16 & 255 | c & 0xFF00 | (c & 255) << 16
}

unsafe fn send(hwnd: HWND, s: &Shown) -> bool {
    let (size, from) = (SIZE { cx: s.size.0, cy: s.size.1 }, POINT { x: 0, y: 0 });
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: s.level, AlphaFormat: AC_SRC_ALPHA as u8 };
    UpdateLayeredWindow(hwnd, null_mut(), null(), &size, s.canvas.dc, &from, 0, &blend, ULW_ALPHA) != 0
}

/// Shows premultiplied pixels, which `draw` puts into the window's own canvas (`dc`, its pixels).
pub(crate) unsafe fn show(hwnd: HWND, w: i32, h: i32, draw: impl FnOnce(HDC, &mut [u32])) -> bool {
    SHOWN.with_borrow_mut(|all| {
        if !all.contains_key(&(hwnd as isize)) { all.retain(|&k, _| IsWindow(k as HWND) != 0); }
        let s = all.entry(hwnd as isize).or_insert_with(|| Shown { canvas: Default::default(), size: (0, 0), level: 255 });
        let screen = GetDC(null_mut());
        let ok = s.canvas.resize(screen, w, h, true) && !s.canvas.bits.is_null();
        ReleaseDC(null_mut(), screen);
        if !ok { return false; }
        s.size = (w, h);
        let px = std::slice::from_raw_parts_mut(s.canvas.bits, (w * h) as usize);
        draw(s.canvas.dc, px);
        if send(hwnd, s) { return true; }
        surface::reset_layered(hwnd); // a plain window, or one that faded as a whole until now
        send(hwnd, s)
    })
}

/// The last step of a panel's paint: its picture in `dc` goes to the window.
pub(crate) unsafe fn blit(hwnd: HWND, wdc: HDC, dc: HDC, w: i32, h: i32) {
    let a = panel_alpha();
    if !through() {
        if forget(hwnd) { surface::layer(hwnd, false); }
        BitBlt(wdc, 0, 0, w, h, dc, 0, 0, SRCCOPY);
        return;
    }
    let bg = dib(pal().bg);
    let taken = show(hwnd, w, h, |to, px| {
        BitBlt(to, 0, 0, w, h, dc, 0, 0, SRCCOPY);
        GdiFlush();
        px.iter_mut().for_each(|p| *p = veil(*p & 0xFF_FFFF, bg, a));
    });
    if !taken {
        // solid is better than a panel that never comes: the window goes back to the plain way and is painted again
        REFUSED.set(true);
        forget(hwnd);
        surface::layer(hwnd, false);
    }
}

/// Whether the window shows pixels with an alpha of their own.
pub(crate) fn shown(hwnd: HWND) -> bool {
    SHOWN.with_borrow(|all| all.get(&(hwnd as isize)).is_some_and(|s| s.size.0 > 0))
}

/// The window no longer shows pixels with an alpha of their own; whether it did.
pub(crate) fn forget(hwnd: HWND) -> bool {
    SHOWN.with_borrow_mut(|all| all.remove(&(hwnd as isize))).is_some_and(|s| s.size.0 > 0)
}

/// How much of a panel is there while it opens and closes, 0 to 1.
pub(crate) unsafe fn fade(hwnd: HWND, progress: f32) {
    let level = atmosphere::fade(progress);
    if !through() {
        SetLayeredWindowAttributes(hwnd, 0, level, LWA_ALPHA);
        return;
    }
    let painted = SHOWN.with_borrow_mut(|all| {
        let s = all.entry(hwnd as isize).or_insert_with(|| Shown { canvas: Default::default(), size: (0, 0), level });
        s.level = level;
        s.size.0 > 0 && send(hwnd, s)
    });
    if !painted && surface::layer_matches(hwnd, false) { SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA); } // nothing to show before its first paint
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_background_lets_through_and_the_text_does_not() {
        let bg = 0x20_2020;
        assert_eq!(veil(bg, bg, 128) >> 24, 128);
        assert_eq!(veil(0xFF_FFFF, bg, 128), 0xFFFF_FFFF);
        let tile = veil(0x2A_2A2A, bg, 128) >> 24;
        assert!(tile > 128 && tile < 160, "a tile a little lighter stays see-through: {tile}");
        assert_eq!(veil(bg, bg, 255), 0xFF20_2020);
    }

    #[test]
    fn two_pictures_tell_what_was_painted() {
        assert_eq!(matte(0, 0xFF_FFFF, 0x10_2030, 255), 0xFF10_2030, "nothing painted: the background");
        assert_eq!(matte(0, 0xFF_FFFF, 0x10_2030, 0) >> 24, 0);
        assert_eq!(matte(0xFF_FFFF, 0xFF_FFFF, 0x10_2030, 40), 0xFFFF_FFFF, "white text");
        let half = matte(0x80_8080, 0xFF_FFFF, 0, 0); // the edge of a letter
        assert_eq!((half >> 24, half & 255), (128, 128));
        assert_eq!(dib(0x11_2233), 0x33_2211);
    }
}
