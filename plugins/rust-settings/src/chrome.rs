//! rust-settings: the window's own frame. The page reaches the top edge; the buttons are those the user chose for WinRust's
//! windows (`common::style::caption`): Windows' ones and those of Deepin and GNOME stand over the page's right corner, the
//! macOS ones over the side pane, whose header moves down for them. The scrollbar is a thin thumb.

use super::*;
use winrust_common::style::caption::{Caps, Frame, Inks};

const BTN_H: i32 = 34; // the strip the buttons stand in
const LIGHTS_ROOM: i32 = 24;
const MIN: (i32, i32) = (680, 440); // the smallest window, logical px

thread_local! { static FRAME: Frame = const { Frame::always() } }

fn band(dpi: i32) -> (i32, i32) {
    (BTN_H * dpi / 96, dpi)
}

/// Before the window is made.
pub(super) fn load() {
    FRAME.with(Frame::load);
}

/// The user's choice or Windows' theme has changed. The state must not be borrowed.
pub(super) unsafe fn refresh(hwnd: HWND) {
    unsafe {
        FRAME.with(|f| f.refresh(hwnd));
        place_edits(hwnd, APP.with_borrow(|a| a.dpi));
    }
}

fn lights() -> bool {
    FRAME.with(|f| f.caps() == Caps::Lights)
}

/// How far the side pane's header, search and pages move down for the macOS buttons, logical px.
pub(super) fn lowered() -> i32 {
    if lights() { LIGHTS_ROOM } else { 0 }
}

/// The right end of what may stand beside the caption buttons (device px).
pub(super) fn title_right(cw: i32, dpi: i32) -> i32 {
    cw - FRAME.with(|f| f.caps().reserve(dpi).1) - (if lights() { 24 } else { 10 }) * dpi / 96
}

fn within(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// The window is dragged by this client point: the empty parts of the side pane's header and of the strip above the page.
fn free(a: &App, x: i32, y: i32, cw: i32) -> bool {
    let p = |v: i32| v * a.dpi / 96;
    if x < p(SIDE) {
        y < p(sidebar::SEARCH.0 + lowered() - 6) && sidebar::header_at(a.dpi, mini::button_visible(), x, y).is_none()
    } else {
        y < p(HEAD) && !(show_back(a) && within(&back_rect(cw, a.dpi), x, y)) && !(!a.home && a.page == APPS_PAGE && within(&search_rect(cw, a.dpi).0, x, y))
    }
}

/// The messages of the frame; None leaves the message to the window procedure.
pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let dpi = APP.with(|a| a.try_borrow().map_or(96, |a| a.dpi.max(96)));
    unsafe {
        match msg {
            WM_GETMINMAXINFO => {
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: MIN.0 * dpi / 96, y: MIN.1 * dpi / 96 };
                return Some(0);
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if APP.with_borrow_mut(|a| a.pick.take().is_some()) => { InvalidateRect(hwnd, null(), 0); }
            _ => {}
        }
        FRAME.with(|f| f.message(hwnd, msg, wp, lp, band(dpi), |x, y, cw| APP.with_borrow(|a| free(a, x, y, cw))))
    }
}

pub(super) unsafe fn paint_buttons(mem: HDC, a: &App, t: &Theme, cw: i32, zoomed: bool) {
    let inks = Inks { ground: t.bg, text: t.fg, dim: t.dim };
    unsafe { FRAME.with(|f| f.paint(mem, cw, band(a.dpi), zoomed, &inks)) };
}

/// The buttons that stand over the side pane, for a paint of the pane alone.
pub(super) unsafe fn paint_lights(mem: HDC, a: &App, t: &Theme) {
    if lights() {
        unsafe { paint_buttons(mem, a, t, 0, false) };
    }
}

// ---- the scroll thumb ----

/// The client height in logical px: one step of Page Up / Page Down.
pub(super) fn page_height(ch: i32, dpi: i32) -> i32 {
    (ch * 96 / dpi.max(1) - HEAD).max(1)
}

/// The thumb (device px) for a view scrolled by `scroll` of `max` (logical px); None when everything fits.
fn thumb(scroll: i32, max: i32, cw: i32, ch: i32, dpi: i32) -> Option<RECT> {
    let p = |v: i32| v * dpi / 96;
    let (top, len) = (p(HEAD + 6), ch - p(HEAD + 12));
    if max <= 0 || len <= p(40) {
        return None;
    }
    let page = page_height(ch, dpi);
    let h = ((len as i64 * page as i64 / (page + max) as i64) as i32).max(p(36));
    let y = top + ((len - h) as i64 * scroll.clamp(0, max) as i64 / max as i64) as i32;
    Some(RECT { left: cw - p(9), top: y, right: cw - p(4), bottom: y + h })
}

pub(super) fn thumb_rect(a: &App, cw: i32, ch: i32) -> Option<RECT> {
    thumb(a.scroll, view_max(a, cw, ch), cw, ch, a.dpi)
}

/// Whether (x, y) is on the strip the thumb runs in.
pub(super) fn on_track(a: &App, cw: i32, x: i32, y: i32) -> bool {
    x >= cw - 13 * a.dpi / 96 && y >= HEAD * a.dpi / 96
}

/// A press on the strip: grabs the thumb, or turns a page towards the pointer. False when there is nothing to scroll.
pub(super) fn press_track(a: &mut App, cw: i32, ch: i32, y: i32) -> bool {
    let Some(r) = thumb_rect(a, cw, ch) else { return false };
    if y >= r.top && y < r.bottom {
        a.thumb = Some(y - r.top);
    } else {
        let by = page_height(ch, a.dpi) * if y < r.top { -1 } else { 1 };
        a.scroll = (a.scroll + by).clamp(0, view_max(a, cw, ch));
    }
    true
}

/// The held thumb follows the pointer.
pub(super) fn drag_thumb(a: &mut App, cw: i32, ch: i32, y: i32) {
    let (max, Some(grab)) = (view_max(a, cw, ch), a.thumb) else { return };
    let Some(r) = thumb(0, max, cw, ch, a.dpi) else { return };
    let run = (ch - 12 * a.dpi / 96 - HEAD * a.dpi / 96 - (r.bottom - r.top)).max(1);
    a.scroll = ((y - grab - r.top) as i64 * max as i64 / run as i64).clamp(0, max as i64) as i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(rows: usize, dpi: i32) -> App {
        let mut pages: Vec<Page> = (0..PAGE_KEYS.len()).map(|_| Page { title: String::new(), rows: Vec::new() }).collect();
        pages[0].rows = (0..rows).map(|i| Row::Info(i.to_string(), String::new())).collect();
        App { pages, dpi, ..App::default() }
    }

    #[test]
    fn the_thumb_runs_the_whole_strip_and_a_long_page_is_dragged_to_its_end() {
        for dpi in [96, 120, 144, 192] {
            let (cw, ch) = (1010 * dpi / 96, 720 * dpi / 96);
            assert!(thumb_rect(&app(3, dpi), cw, ch).is_none(), "a page that fits has no thumb");
            for rows in [20, 1500] {
                let mut a = app(rows, dpi);
                let max = view_max(&a, cw, ch);
                let first = thumb_rect(&a, cw, ch).unwrap();
                assert!(first.top >= HEAD * dpi / 96);
                assert!(press_track(&mut a, cw, ch, first.top + 2));
                drag_thumb(&mut a, cw, ch, ch * 2);
                assert_eq!(a.scroll, max);
                assert!(thumb_rect(&a, cw, ch).unwrap().bottom <= ch);
                drag_thumb(&mut a, cw, ch, -50);
                assert_eq!(a.scroll, 0);
            }
        }
    }

    #[test]
    fn a_press_beside_the_thumb_turns_one_page() {
        let mut a = app(100, 96);
        assert!(press_track(&mut a, 1010, 720, 700));
        assert_eq!((a.scroll, a.thumb), (720 - HEAD, None));
        assert!(press_track(&mut a, 1010, 720, HEAD + 7));
        assert_eq!(a.scroll, 0);
    }

    #[test]
    fn the_header_drags_the_window_and_its_controls_do_not() {
        let a = App { home: true, ..app(3, 96) };
        let hit = |x, y, zoomed| FRAME.with(|f| f.caps().part((1010, BTN_H, 96), (x, y), zoomed, free(&a, x, y, 1010)));
        let at = |x, y| hit(x, y, false);
        assert_eq!((at(SIDE - 38, 44), at(SIDE - 63, 44)), (HTCLIENT, HTCAPTION)); // Mini, then its left gap
        assert_eq!((at(1000, 10), at(950, 10), at(900, 10)), (HTCLOSE, HTMAXBUTTON, HTMINBUTTON));
        assert_eq!((at(500, 2), at(500, 50), at(500, HEAD + 5)), (HTTOP, HTCAPTION, HTCLIENT));
        assert_eq!((at(40, 40), at(SIDE - 8, 40), at(60, 105)), (HTCLIENT, HTCAPTION, HTCLIENT)); // the logo, beside it, the search
        assert_eq!(hit(950, 1, true), HTMAXBUTTON); // maximized: the top edge belongs to the buttons
        FRAME.with(|f| f.set(Some(Caps::Lights))); // the pane's header goes down, and the page's strip is all free
        assert_eq!((at(28, 17), at(50, 17), at(72, 17), at(1000, 10)), (HTCLOSE, HTMINBUTTON, HTMAXBUTTON, HTCAPTION));
        assert_eq!((at(SIDE - 38, 44 + lowered()), at(60, 105 + lowered()), at(120, 36)), (HTCLIENT, HTCLIENT, HTCAPTION));
    }

    #[test]
    fn nothing_stands_under_the_buttons() {
        for (caps, dpi) in [Caps::Lights, Caps::Rounds, Caps::Plates, Caps::Flat].into_iter().flat_map(|c| [96, 120, 144, 192].map(|d| (c, d))) {
            FRAME.with(|f| f.set(Some(caps)));
            for cw in [MIN.0 * dpi / 96, 1100 * dpi / 96] {
                for (_, r) in caps.buttons(cw, band(dpi).0, dpi) {
                    if caps == Caps::Lights {
                        assert!(r.right < SIDE * dpi / 96, "over the side pane");
                        for (x, y) in [(r.left, r.bottom), (r.right, r.bottom)] {
                            assert_eq!(sidebar::header_at(dpi, true, x, y), None, "{dpi}");
                        }
                    } else {
                        assert!(r.left >= title_right(cw, dpi));
                    }
                }
            }
        }
    }
}
