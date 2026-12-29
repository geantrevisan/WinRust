//! Draws the buttons and, for a window with a row of its own for them, its icon and title. Without GDI+: not every program starts it.
use super::{Caps, Frame, LIGHT, is_button, px};
use crate::style::{icon_face, mix, rgb, ui_face};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

const RED: u32 = rgb(196, 43, 28); // Windows' close button

/// The colours of the page the row belongs to.
#[derive(Clone, Copy)]
pub struct Inks {
    /// The ground under the buttons.
    pub ground: u32,
    pub text: u32,
    /// The text of a window that is not in front.
    pub dim: u32,
}

impl Frame {
    /// Draws the buttons into `dc`, whose ground the caller has painted, in a strip `band` (its height in px, the DPI).
    ///
    /// # Safety
    /// `dc` is a valid device context.
    pub unsafe fn paint(&self, dc: HDC, cw: i32, (band, dpi): (i32, i32), zoomed: bool, inks: &Inks) {
        let caps = self.caps();
        let near = is_button(self.hot.get());
        let rest = if self.front.get() { inks.text } else { inks.dim };
        unsafe {
            let icons = font(if caps == Caps::Lights { 8 } else { 10 }, if caps == Caps::Lights { 700 } else { 400 }, icon_face(), dpi);
            let old = SelectObject(dc, icons as _);
            for (b, r) in caps.buttons(cw, band, dpi) {
                let (hot, down) = (self.hot.get() == b, self.down.get() == b);
                if caps == Caps::Lights {
                    let colour = match b { HTCLOSE => rgb(255, 95, 87), HTMINBUTTON => rgb(254, 188, 46), _ => rgb(40, 200, 64) };
                    // the signs of all three appear while the pointer is at one of them
                    let live = if self.front.get() || near { colour } else { mix(inks.ground, inks.text, 0.22) };
                    let dot = middle(&r, px(LIGHT, dpi));
                    blob(dc, dot, px(LIGHT, dpi), if down { mix(live, 0, 0.25) } else { live });
                    if near { line(dc, match b { HTCLOSE => "\u{E8BB}", HTMINBUTTON => "\u{E921}", _ => "\u{E710}" }, dot, mix(live, 0, 0.65), DT_CENTER); }
                    continue;
                }
                let to = if b == HTCLOSE { RED } else { mix(inks.ground, inks.text, 0.12) };
                let strength = if down { 0.75 } else { 1.0 };
                if caps == Caps::Flat {
                    if hot { blob(dc, r, 0, mix(inks.ground, to, strength)); }
                } else if hot || caps == Caps::Rounds {
                    let quiet = mix(inks.ground, inks.text, if caps == Caps::Rounds { 0.10 } else { 0.0 });
                    let to = if b == HTCLOSE { RED } else { mix(inks.ground, inks.text, if caps == Caps::Rounds { 0.2 } else { 0.12 }) };
                    let side = px(if caps == Caps::Rounds { 26 } else { 30 }, dpi);
                    blob(dc, middle(&r, side), if caps == Caps::Rounds { side } else { px(16, dpi) }, if hot { mix(quiet, to, strength) } else { quiet });
                }
                let ink = if hot { if b == HTCLOSE { rgb(255, 255, 255) } else { inks.text } } else { rest };
                line(dc, match b { HTMINBUTTON => "\u{E921}", HTCLOSE => "\u{E8BB}", _ if zoomed => "\u{E923}", _ => "\u{E922}" }, r, ink, DT_CENTER);
            }
            SelectObject(dc, old);
            DeleteObject(icons as _);
        }
    }

    /// Draws the title row of window `h` on the ground the caller has painted: its buttons, and the window's icon and title,
    /// or the title alone in the middle beside the macOS buttons. Nothing while there is no such row.
    ///
    /// # Safety
    /// `h` is a window of this thread whose window procedure can answer now, `dc` a valid device context.
    pub unsafe fn paint_row(&self, h: HWND, dc: HDC, cw: i32, dpi: i32, inks: &Inks) {
        let row = self.row(dpi);
        if row == 0 { return; }
        unsafe {
            self.paint(dc, cw, (row, dpi), IsZoomed(h) != 0, inks);
            let lights = self.caps() == Caps::Lights;
            let (left, right) = self.caps().reserve(dpi);
            let mut r = if lights { RECT { left, top: 0, right: cw - left, bottom: row } } else { RECT { left: px(12, dpi), top: 0, right: cw - right - px(8, dpi), bottom: row } };
            if !lights {
                let (icon, side) = (icon_of(h), px(16, dpi));
                if !icon.is_null() {
                    DrawIconEx(dc, r.left, (row - side) / 2, icon, side, side, 0, null_mut(), DI_NORMAL);
                    r.left += side + px(8, dpi);
                }
            }
            let mut text = [0u16; 512];
            let n = GetWindowTextW(h, text.as_mut_ptr(), text.len() as i32).max(0) as usize;
            let f = font(12, if lights { 600 } else { 400 }, ui_face(), dpi);
            let old = SelectObject(dc, f as _);
            line(dc, &String::from_utf16_lossy(&text[..n]), r, if self.front.get() { inks.text } else { inks.dim }, if lights { DT_CENTER } else { DT_LEFT });
            SelectObject(dc, old);
            DeleteObject(f as _);
        }
    }

    /// `paint_row` straight into the window: `ground` paints the row's ground into the picture that is shown at once.
    ///
    /// # Safety
    /// As `paint_row`; `dc` is that of the window.
    pub unsafe fn show_row(&self, h: HWND, dc: HDC, cw: i32, dpi: i32, inks: &Inks, ground: impl FnOnce(HDC, RECT)) {
        let row = self.row(dpi);
        if row == 0 || cw <= 0 { return; }
        unsafe {
            let mem = CreateCompatibleDC(dc);
            let bmp = CreateCompatibleBitmap(dc, cw, row);
            let old = SelectObject(mem, bmp as _);
            ground(mem, RECT { left: 0, top: 0, right: cw, bottom: row });
            self.paint_row(h, mem, cw, dpi, inks);
            BitBlt(dc, 0, 0, cw, row, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bmp as _);
            DeleteDC(mem);
        }
    }
}

unsafe fn icon_of(h: HWND) -> HICON {
    unsafe {
        let mut icon = SendMessageW(h, WM_GETICON, ICON_SMALL2 as usize, 0) as HICON;
        for kind in [ICON_SMALL, ICON_BIG] { if icon.is_null() { icon = SendMessageW(h, WM_GETICON, kind as usize, 0) as HICON; } }
        for kind in [GCLP_HICONSM, GCLP_HICON] { if icon.is_null() { icon = GetClassLongPtrW(h, kind) as HICON; } }
        icon
    }
}

/// A square of this side in the middle of `r`.
fn middle(r: &RECT, side: i32) -> RECT {
    let (left, top) = ((r.left + r.right - side) / 2, (r.top + r.bottom - side) / 2);
    RECT { left, top, right: left + side, bottom: top + side }
}

unsafe fn font(size: i32, weight: i32, face: &str, dpi: i32) -> HFONT {
    let face: Vec<u16> = face.encode_utf16().chain([0]).collect();
    unsafe { CreateFontW(-px(size, dpi), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) }
}

unsafe fn line(dc: HDC, s: &str, mut r: RECT, colour: u32, side: u32) {
    let text: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, colour);
        DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut r, side | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    }
}

/// How much of pixel (x, y) a box of `w` x `h` px with corners of diameter `d` covers, 0..=255.
fn covers(x: i32, y: i32, (w, h): (i32, i32), d: i32) -> u32 {
    let radius = d.min(w).min(h) as f32 / 2.0;
    let far = |at: i32, len: i32| ((at as f32 + 0.5 - len as f32 / 2.0).abs() - len as f32 / 2.0 + radius).max(0.0);
    ((radius + 0.5 - far(x, w).hypot(far(y, h))).clamp(0.0, 1.0) * 255.0).round() as u32
}

/// A smooth box with round corners of diameter `d` px; 0: a plain one.
unsafe fn blob(dc: HDC, r: RECT, d: i32, colour: u32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return; }
    unsafe {
        if d <= 0 {
            let old = SetDCBrushColor(dc, colour);
            FillRect(dc, &r, GetStockObject(DC_BRUSH) as HBRUSH);
            SetDCBrushColor(dc, old);
            return;
        }
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..Default::default() },
            ..Default::default()
        };
        let mut bits = null_mut();
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bmp.is_null() && !bits.is_null() {
            let dots = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (w * h) as usize);
            for (i, dot) in dots.iter_mut().enumerate() {
                let a = covers(i as i32 % w, i as i32 / w, (w, h), d);
                let part = |shift: u32| (colour >> shift & 255) * a / 255;
                *dot = a << 24 | part(0) << 16 | part(8) << 8 | part(16);
            }
            let old = SelectObject(mem, bmp as _);
            AlphaBlend(dc, r.left, r.top, w, h, mem, 0, 0, w, h, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 });
            SelectObject(mem, old);
        }
        DeleteObject(bmp as _);
        DeleteDC(mem);
    }
}

#[cfg(test)]
mod tests {
    use super::{*, super::ROW_H};
    use std::{cell::RefCell, ptr::null};
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};

    #[test]
    fn a_dot_is_round_and_a_box_is_full() {
        for side in [13, 16, 19, 26] {
            let dot = |x, y| covers(x, y, (side, side), side);
            assert_eq!((dot(0, 0), dot(side - 1, side - 1), dot(side / 2, side / 2)), (0, 0, 255), "{side}");
            assert!((0..side * side).all(|i| dot(i % side, i / side) == dot(side - 1 - i % side, i / side)), "both halves alike");
        }
        assert_eq!([(0, 0), (8, 0), (0, 15), (29, 15), (15, 15)].map(|(x, y)| covers(x, y, (30, 30), 16)), [0, 255, 255, 255, 255]);
    }

    thread_local! {
        static FRAME: Frame = const { Frame::new() };
        static LAST: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if m == WM_SYSCOMMAND { LAST.with_borrow_mut(|l| l.push(wp as u32)); return 0; }
        unsafe { FRAME.with(|f| f.row_message(h, m, wp, lp, 96)).unwrap_or_else(|| DefWindowProcW(h, m, wp, lp)) }
    }

    /// A real window, never shown: the page takes the place of the title bar, its buttons are Windows' own to Windows.
    #[test]
    fn a_window_gives_its_title_bar_away_and_gets_it_back() {
        let name: Vec<u16> = "WinRustCaptionTest\0".encode_utf16().collect();
        unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: name.as_ptr(), ..Default::default() };
            RegisterClassW(&class);
            FRAME.with(|f| f.set(Some(Caps::Flat)));
            let h = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), WS_OVERLAPPEDWINDOW, 100, 100, 800, 500, null_mut(), null_mut(), null_mut(), null());
            assert!(!h.is_null());
            let top = || {
                let (mut outer, mut p) = (RECT::default(), windows_sys::Win32::Foundation::POINT::default());
                GetWindowRect(h, &mut outer);
                ClientToScreen(h, &mut p);
                p.y - outer.top
            };
            assert_eq!((top(), FRAME.with(|f| f.row(96))), (0, ROW_H));
            let mut client = RECT::default();
            GetClientRect(h, &mut client);
            let at = |x: i32, y: i32| {
                let mut p = windows_sys::Win32::Foundation::POINT { x, y };
                ClientToScreen(h, &mut p);
                SendMessageW(h, WM_NCHITTEST, 0, ((p.y as u16 as isize) << 16) | p.x as u16 as isize) as u32
            };
            assert_eq!([at(300, 18), at(300, 80), at(300, 1), at(client.right - 60, 18), at(client.right - 10, 18)], [HTCAPTION, HTCLIENT, HTTOP, HTMAXBUTTON, HTCLOSE]);
            // a press and its release on the same button do what it says, a release elsewhere nothing
            let mut m = MSG::default();
            for (down, up) in [(HTMAXBUTTON, HTMAXBUTTON), (HTCLOSE, HTMINBUTTON), (HTMINBUTTON, HTMINBUTTON)] {
                SendMessageW(h, WM_NCLBUTTONDOWN, down as usize, 0);
                SendMessageW(h, WM_NCLBUTTONUP, up as usize, 0);
                while PeekMessageW(&mut m, h, WM_SYSCOMMAND, WM_SYSCOMMAND, PM_REMOVE) != 0 { DispatchMessageW(&m); }
            }
            assert_eq!(LAST.take(), [SC_MAXIMIZE, SC_MINIMIZE]);
            assert!(FRAME.with(|f| f.gained(h)) >= 20);
            // full screen takes the title bar's style away, and the row with it
            let usual = GetWindowLongW(h, GWL_STYLE);
            for (style, row) in [(usual & !(WS_OVERLAPPEDWINDOW as i32), 0), (usual, ROW_H)] {
                SetWindowLongW(h, GWL_STYLE, style);
                SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
                assert_eq!(FRAME.with(|f| f.row(96)), row);
            }
            // the choice goes away (Windows 98, a contrast theme): so does the row
            FRAME.with(|f| f.set(None));
            SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            assert!(top() > 20);
            assert_eq!(FRAME.with(|f| (f.row(96), f.gained(h))), (0, 0));
            DestroyWindow(h);
        }
    }
}
