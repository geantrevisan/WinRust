//! The coloured square a page is known by: beside its name in the sidebar and in the title, and on the overview's cards.
//! One shape at every size: the corner and the glyph are shares of its side.

use super::*;

/// The side of the tile beside a name in the sidebar, in a card's title and beside the page's title.
pub(crate) const TILE_NAV: i32 = 22;
pub(crate) const TILE_CARD: i32 = 26;
pub(crate) const TILE_HEAD: i32 = 44;

/// The tile's fill, its opacity and the glyph's colour. The square styles have no tile, only the glyph in their accent.
fn colors(t: &Theme, color: u32) -> (u32, f32, u32) {
    if t.themed {
        (t.accent, 0.16, mix(t.fg, t.accent, 0.45))
    } else if t.square {
        (t.accent, 0.0, t.accent)
    } else {
        (if t.light { color } else { mix(color, rgb(0, 0, 0), 0.08) }, 1.0, rgb(255, 255, 255))
    }
}

/// A tile `side` (logical px) wide at the left end of `row`, in its middle.
pub(crate) fn tile_at(row: RECT, side: i32, dpi: i32) -> RECT {
    let s = side * dpi / 96;
    let top = (row.top + row.bottom - s) / 2;
    RECT { left: row.left, top, right: row.left + s, bottom: top + s }
}

/// Draws `glyph` on its coloured tile `r`.
pub(crate) unsafe fn tile(g: *mut windows_sys::Win32::Graphics::GdiPlus::GpGraphics, ink: &mut Ink, r: RECT, glyph: &str, color: u32, t: &Theme, dpi: i32) {
    let side = r.right - r.left;
    let (fill, a, fg) = colors(t, color);
    let d = if t.square { 0 } else { side * 9 / 20 };
    unsafe {
        glass::fill_rounded_on(g, r, fill, a, d);
        if !t.themed && !t.square {
            // the light falls from above
            glass::gradient(g, r, glass::argb(rgb(255, 255, 255), 0.18), glass::argb(rgb(255, 255, 255), 0.0), d, false);
        }
    }
    ink.icon((side * 96 / dpi.max(1)) as f32 * if t.square { 0.72 } else { 0.56 }, glyph, r, fg, DT_CENTER);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_is_square_and_in_the_middle_of_its_row() {
        for dpi in [96, 120, 144, 192] {
            let row = RECT { left: 10, top: 40, right: 400, bottom: 40 + 32 * dpi / 96 };
            let r = tile_at(row, TILE_NAV, dpi);
            assert_eq!((r.right - r.left, r.left), (r.bottom - r.top, row.left));
            assert!((r.top - row.top - (row.bottom - r.bottom)).abs() <= 1);
        }
    }
}
