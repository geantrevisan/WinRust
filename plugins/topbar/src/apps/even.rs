//! App icons of one visible size. A picture with wide empty margins (many old programs, some web apps) looks smaller than
//! its neighbours at the same nominal size: its margins are cut down to the ones most icons have.

use super::*;

/// The square of a `side` px picture to draw instead of all of it, as (x, y, side); None keeps the picture as it is.
fn crop(alpha: &[u8], side: usize) -> Option<(usize, usize, usize)> {
    if side == 0 || alpha.len() != side * side { return None; }
    let (mut l, mut t, mut r, mut b) = (side, side, 0, 0);
    for (i, _) in alpha.iter().enumerate().filter(|&(_, &a)| a >= 24) {
        let (x, y) = (i % side, i / side);
        (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
    }
    let ink = (r.max(l) - l).max(b.max(t) - t);
    if ink == 0 || ink * 100 >= side * 88 { return None; }
    // 4% of air stays on each side, and nothing grows by more than a third: a small mark is meant to be small
    let want = (ink * 100).div_ceil(92).max(side * 3 / 4).min(side);
    let at = |from: usize, to: usize| ((from + to).saturating_sub(want) / 2).min(side - want);
    (want < side).then(|| (at(l, r), at(t, b), want))
}

/// The square (x, y, n) of the `side` px picture `src` (BGRA, straight alpha) at `px` x `px`: every pixel is the average of
/// the ones it covers, weighed by their alpha so that empty ones do not darken the edges.
fn resample(src: &[[u8; 4]], side: usize, (cx, cy, n): (usize, usize, usize), px: usize) -> Vec<[u8; 4]> {
    let step = n as f32 / px as f32;
    // the source pixels one target pixel covers, and how much of each
    let cover = |from: usize, i: usize| {
        let (a, b) = (from as f32 + i as f32 * step, from as f32 + (i + 1) as f32 * step);
        (a as usize..(b.ceil() as usize).min(side)).map(move |s| (s, ((s + 1) as f32).min(b) - (s as f32).max(a))).filter(|c| c.1 > 0.0)
    };
    let mut out = Vec::with_capacity(px * px);
    for y in 0..px {
        for x in 0..px {
            let (mut sum, mut alpha, mut area) = ([0.0f32; 3], 0.0f32, 0.0f32);
            for (sy, wy) in cover(cy, y) {
                for (sx, wx) in cover(cx, x) {
                    let p = src[sy * side + sx];
                    let (w, a) = (wx * wy, p[3] as f32);
                    area += w;
                    alpha += w * a;
                    for c in 0..3 { sum[c] += w * a * p[c] as f32; }
                }
            }
            let c = |i: usize| if alpha > 0.0 { (sum[i] / alpha).round().min(255.0) as u8 } else { 0 };
            out.push([c(0), c(1), c(2), if area > 0.0 { (alpha / area).round().min(255.0) as u8 } else { 0 }]);
        }
    }
    out
}

/// The pixels of a square 32-bit icon and its side.
pub(super) unsafe fn pixels(icon: HICON) -> Option<(Vec<[u8; 4]>, usize)> {
    let mut ii: ICONINFO = zeroed();
    if icon.is_null() || GetIconInfo(icon, &mut ii) == 0 { return None; }
    let mut bm: BITMAP = zeroed();
    let mut out = None;
    if !ii.hbmColor.is_null() && GetObjectW(ii.hbmColor, size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut _) != 0 && bm.bmWidth > 0 && bm.bmWidth == bm.bmHeight {
        let side = bm.bmWidth as usize;
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: bm.bmWidth, biHeight: -bm.bmHeight, biPlanes: 1, biBitCount: 32, biCompression: 0, ..zeroed() };
        let mut px = vec![[0u8; 4]; side * side];
        let dc = GetDC(null_mut());
        let got = GetDIBits(dc, ii.hbmColor, 0, side as u32, px.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
        ReleaseDC(null_mut(), dc);
        if got == bm.bmHeight { out = Some((px, side)); }
    }
    for b in [ii.hbmColor, ii.hbmMask] { if !b.is_null() { DeleteObject(b); } }
    out
}

pub(super) unsafe fn icon_of_pixels(px: &[[u8; 4]], side: usize) -> HICON {
    let zeros = vec![0u8; side.div_ceil(16) * 2 * side];
    let color = CreateBitmap(side as i32, side as i32, 1, 32, px.as_ptr() as *const _);
    let mask = CreateBitmap(side as i32, side as i32, 1, 1, zeros.as_ptr() as *const _);
    let icon = if color.is_null() || mask.is_null() { null_mut() } else { CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color }) };
    for b in [color, mask] { if !b.is_null() { DeleteObject(b); } }
    icon
}

/// `item_icon` for an app on the bar, its empty margins cut. The Oxid dock sizes its icons itself.
pub(super) unsafe fn app_icon(path: &str, px: i32) -> HICON {
    let icon = item_icon(path, px);
    if icon.is_null() || loader::wanted().map_or_else(mac_dock, |w| w.1) { return icon; }
    let margins = |icon| pixels(icon).and_then(|(p, n)| { let a: Vec<u8> = p.iter().map(|p| p[3]).collect(); crop(&a, n).map(|c| (p, n, c)) });
    if margins(icon).is_none() { return icon; }
    // cut out of a larger picture: the small one would only be blown up
    let large = item_icon(path, px * 4);
    let cut = margins(large).map_or(null_mut(), |(p, n, c)| if c.2 >= px as usize { icon_of_pixels(&resample(&p, n, c, px as usize), px as usize) } else { null_mut() });
    if !large.is_null() { DestroyIcon(large); }
    if cut.is_null() { return icon; }
    DestroyIcon(icon);
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `side` px picture with a filled square at (x, y).
    fn square(side: usize, x: usize, y: usize, n: usize) -> Vec<u8> {
        (0..side * side).map(|i| if (x..x + n).contains(&(i % side)) && (y..y + n).contains(&(i / side)) { 255 } else { 0 }).collect()
    }

    #[test]
    fn only_wide_margins_are_cut() {
        assert_eq!(crop(&square(96, 0, 0, 96), 96), None);
        assert_eq!(crop(&square(96, 4, 4, 88), 96), None); // the usual margins
        let (x, y, n) = crop(&square(96, 12, 12, 72), 96).unwrap();
        assert_eq!((x, y, n), (8, 8, 79)); // the ink stays in the middle, with a little air
        assert_eq!(crop(&square(96, 40, 40, 8), 96).unwrap().2, 72); // a small mark grows by a third, no more
        assert_eq!(crop(&[0; 96 * 96], 96), None); // an old icon without alpha
        assert_eq!(crop(&[], 0), None);
    }

    #[test]
    fn a_cut_at_the_edge_stays_inside() {
        let (x, y, n) = crop(&square(96, 0, 40, 56), 96).unwrap();
        assert!(x + n <= 96 && y + n <= 96);
        assert_eq!(x, 0);
    }

    #[test]
    fn resampling_keeps_colour_at_the_edges() {
        // left half red, right half empty: the pixel on the border is red at half its alpha, not darker
        let src: Vec<[u8; 4]> = (0..36).map(|i| if i % 6 < 3 { [0, 0, 255, 255] } else { [0; 4] }).collect();
        let out = resample(&src, 6, (0, 0, 6), 3);
        assert_eq!(out[..3], [[0, 0, 255, 255], [0, 0, 255, 128], [0, 0, 0, 0]]);
        // a cut-out alone fills the target
        assert!(resample(&src, 6, (0, 0, 3), 2).iter().all(|p| *p == [0, 0, 255, 255]));
    }
}
