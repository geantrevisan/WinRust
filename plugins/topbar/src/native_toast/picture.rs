//! The picture in a banner: who wrote, or the site it came from. Windows hands it to nobody, but the banner shows it, so it
//! is cut out of the banner's own image (which is whole even while the banner is see-through).

use super::*;
use crate::notify_ui::model::Picture;

const SIDE: i32 = 48; // of the picture at 100 %, 16 px from the notification's edge and 16 px before its title

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn PrintWindow(hwnd: HWND, dc: HDC, flags: u32) -> i32;
}

/// Finds the picture in the column `x0..x1` of an image `w` px wide: the rows that differ from the background beside it.
fn rows(px: &[u32], w: usize, (x0, x1): (usize, usize), (y0, y1): (usize, usize)) -> Option<(usize, usize)> {
    let far = |a: u32, b: u32| [0, 8, 16].iter().any(|s| ((a >> s & 255) as i32 - (b >> s & 255) as i32).abs() > 14);
    let filled = |y: usize| {
        let row = px.get(y * w..(y + 1) * w).unwrap_or_default();
        let bg = row.get(x0.wrapping_sub(3)).copied().unwrap_or(0);
        row.get(x0..x1).is_some_and(|r| r.iter().filter(|&&p| far(p, bg)).count() >= 4)
    };
    let top = (y0..y1).find(|&y| filled(y))?;
    let end = (top..y1.min(top + (x1 - x0))).rev().find(|&y| filled(y))? + 1;
    (end - top >= (x1 - x0) * 3 / 5).then_some((top, top + (x1 - x0)))
}

/// The picture beside the title; `None` when there is none, `Err` when it is not drawn yet.
unsafe fn cut(w: HWND, toast: [i32; 4], title: [i32; 4]) -> Result<Option<Picture>, ()> {
    let scale = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(w).max(96) as f32 / 96.0;
    let k = |v: i32| (v as f32 * scale).round() as i32;
    if title[0] - toast[0] < k(16 + SIDE) { return Ok(None); } // the title begins at the edge: no picture
    let win = rect_of(w);
    let (ww, wh) = (win[2] - win[0], win[3] - win[1]);
    if ww <= 0 || wh <= 0 || ww > 2000 || wh > 2000 { return Err(()); }
    let screen = GetDC(null_mut());
    let dc = CreateCompatibleDC(screen);
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: ww, biHeight: -wh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..zeroed() };
    let mut bits = null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let mut px = Vec::new();
    if !bmp.is_null() && !bits.is_null() {
        let old = SelectObject(dc, bmp);
        if PrintWindow(w, dc, 2 /* PW_RENDERFULLCONTENT */) != 0 {
            GdiFlush();
            px = std::slice::from_raw_parts(bits as *const u32, (ww * wh) as usize).to_vec();
        }
        SelectObject(dc, old);
        DeleteObject(bmp);
    }
    DeleteDC(dc);
    ReleaseDC(null_mut(), screen);
    let x1 = title[0] - win[0] - k(16);
    let x0 = x1 - k(SIDE);
    let (y0, y1) = ((title[1] - win[1] - k(8)).max(0), (toast[3] - win[1]).min(wh));
    if px.is_empty() || x0 < 3 || x1 > ww || y0 >= y1 { return Err(()); }
    let (x0, x1, side) = (x0 as usize, x1 as usize, k(SIDE) as usize);
    let (top, end) = rows(&px, ww as usize, (x0, x1), (y0 as usize, y1 as usize)).ok_or(())?;
    if end > wh as usize { return Err(()); }
    Ok(Some(Picture::new(side as i32, (top..end).flat_map(|y| px[y * ww as usize + x0..y * ww as usize + x1].iter().copied()).collect())))
}

/// Reads the picture of `toast`, waiting a little for the banner to come to rest and draw it.
pub(super) unsafe fn of(w: HWND, toast: &read::Toast) -> Option<Picture> {
    let mut last = toast.frame()?;
    for _ in 0..7 {
        thread::sleep(std::time::Duration::from_millis(50));
        let now = toast.frame()?;
        if now == last && let Ok(found) = cut(w, now.0, now.1) { return found; }
        last = now;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::rows;

    #[test]
    fn the_picture_is_told_from_the_banner_around_it() {
        let (w, h) = (100usize, 120usize);
        let mut px = vec![0x20_2020u32; w * h];
        for y in 30..78 { for x in 16..64 {
            let (dx, dy) = (x as i32 - 40, y as i32 - 54);
            if dx * dx + dy * dy < 24 * 24 { px[y * w + x] = 0x00_A0F0; } // a round one
        } }
        let (top, end) = rows(&px, w, (16, 64), (10, 120)).unwrap();
        assert!((29..=32).contains(&top) && end - top == 48, "{top}..{end}");
        assert_eq!(rows(&vec![0x20_2020; w * h], w, (16, 64), (10, 120)), None); // not drawn yet
        let mut line = vec![0x20_2020u32; w * h];
        line[50 * w + 16..50 * w + 64].fill(0xFF_FFFF);
        assert_eq!(rows(&line, w, (16, 64), (10, 120)), None);
    }
}
