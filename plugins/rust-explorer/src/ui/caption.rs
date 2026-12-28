//! The title row of the file manager window: the tabs stand in it, and its minimize, maximize and close buttons are painted
//! with them (one row instead of two, and the folder's path is said once, in the address pill).
//!
//! Windows' own title bar is left out in WM_NCCALCSIZE. The buttons still are the system's to Windows (HTMAXBUTTON opens the
//! snap layouts), and the free part of the row is its caption: dragging, double click and the system menu work as ever.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{*, skin::Caps};
use windows_sys::Win32::UI::{HiDpi::GetSystemMetricsForDpi, Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent}};

const WM_NCMOUSELEAVE: u32 = 0x02A2; // not exported under the enabled features
pub(crate) const ROW_H: i32 = 40; // the tabs with the gaps above and below them
const LIGHT: i32 = 13; // a round button of the macOS look, and the step from one to the next
const LIGHT_STEP: i32 = 22;
const LIGHTS_W: i32 = 92; // the three with the room around them
const GRAB_W: i32 = 32; // always free before the buttons, however many tabs there are

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) }; // the window has no title bar of its own now
    static FRONT: Cell<bool> = const { Cell::new(true) };
    static HOT_BTN: Cell<u32> = const { Cell::new(HTNOWHERE) };
    static DOWN_BTN: Cell<u32> = const { Cell::new(HTNOWHERE) };
}

fn button_w() -> i32 { sc(if skin::caps() == Caps::Plates { 38 } else { 46 }) }
fn lights() -> bool { skin::caps() == Caps::Lights }

/// What the tabs leave free in their row. 0 while there are no buttons (full screen).
pub(crate) fn reserved() -> i32 {
    if !ON.get() { 0 } else if lights() { before() + sc(GRAB_W) } else { button_w() * 3 + sc(GRAB_W) }
}

/// The part of it that is left of the tabs: the macOS buttons, when no pane stands under them.
pub(crate) fn before() -> i32 { if ON.get() && lights() && skin::left() == 0 { sc(LIGHTS_W) } else { 0 } }

fn buttons(cw: i32) -> [(u32, RECT); 3] {
    if lights() {
        return [HTCLOSE, HTMINBUTTON, HTMAXBUTTON].map(|b| {
            let x = sc(17) + sc(LIGHT_STEP) * match b { HTCLOSE => 0, HTMINBUTTON => 1, _ => 2 };
            (b, rc(x, sc(15), x + sc(LIGHT_STEP), sc(15 + LIGHT_STEP)))
        });
    }
    let bw = button_w();
    [HTMINBUTTON, HTMAXBUTTON, HTCLOSE].map(|b| {
        let left = cw - bw * match b { HTMINBUTTON => 3, HTMAXBUTTON => 2, _ => 1 };
        (b, rc(left, 0, left + bw, sc(ROW_H)))
    })
}

/// What Windows is told about client point (x, y) of a window `cw` wide; `edge`: how thick its top sizing border is.
fn part(cw: i32, x: i32, y: i32, edge: i32) -> u32 {
    if y < edge {
        return if x < edge * 2 { HTTOPLEFT } else if x >= cw - edge * 2 { HTTOPRIGHT } else { HTTOP };
    }
    if let Some((b, _)) = buttons(cw).into_iter().find(|(_, r)| inside(r, x, y)) { return b; }
    if y < sc(ROW_H) { HTCAPTION } else { HTCLIENT }
}

/// Whether the tab row leaves client point (x, y) of the chrome window to the window's frame.
pub(crate) fn passes(cw: i32, y: i32, on_tab: bool) -> bool { cw > 0 && ON.get() && y < sc(ROW_H) && !on_tab }

unsafe fn repaint(h: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    let chrome = ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |s| s.tab));
    if !chrome.is_null() {
        let r = if lights() { rc(0, 0, sc(LIGHTS_W), sc(ROW_H)) } else { rc(cr.right - button_w() * 3, 0, cr.right, sc(ROW_H)) };
        InvalidateRect(chrome, &r, 0);
    }
}

fn is_button(hit: u32) -> bool { matches!(hit, HTMINBUTTON | HTMAXBUTTON | HTCLOSE) }

/// The frame messages of the main window. None: not ours, the usual handling goes on.
pub(crate) unsafe fn message(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    match m {
        WM_NCCALCSIZE => {
            let on = GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
            ON.set(on);
            if !on { return None; }
            let r = lp as *mut RECT; // also the first field of NCCALCSIZE_PARAMS
            let top = (*r).top;
            DefWindowProcW(h, m, wp, lp);
            // a maximized window hangs over the edges of the screen by its sizing border
            (*r).top = top + if IsZoomed(h) != 0 { border(h) } else { 0 };
            Some(0)
        }
        WM_NCHITTEST if ON.get() => {
            let usual = DefWindowProcW(h, m, wp, lp);
            if usual != HTCLIENT as isize { return Some(usual); }
            let mut p = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
            ScreenToClient(h, &mut p);
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(h, &mut cr);
            Some(part(cr.right, p.x, p.y, if IsZoomed(h) != 0 { 0 } else { sc(5) }) as isize)
        }
        WM_NCMOUSEMOVE if ON.get() => {
            let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut leave);
            if HOT_BTN.replace(wp as u32) != wp as u32 { repaint(h); }
            None
        }
        WM_NCMOUSELEAVE => {
            HOT_BTN.set(HTNOWHERE);
            DOWN_BTN.set(HTNOWHERE);
            repaint(h);
            None
        }
        // the usual handling would paint the buttons of the old title bar here
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if ON.get() && is_button(wp as u32) => {
            DOWN_BTN.set(wp as u32);
            repaint(h);
            Some(0)
        }
        WM_NCLBUTTONUP if ON.get() && is_button(wp as u32) => {
            if DOWN_BTN.replace(HTNOWHERE) == wp as u32 {
                let command = match wp as u32 {
                    HTMINBUTTON => SC_MINIMIZE,
                    HTCLOSE => SC_CLOSE,
                    _ if IsZoomed(h) != 0 => SC_RESTORE,
                    _ => SC_MAXIMIZE,
                };
                HOT_BTN.set(HTNOWHERE);
                PostMessageW(h, WM_SYSCOMMAND, command as usize, lp);
            }
            repaint(h);
            Some(0)
        }
        WM_NCACTIVATE => { FRONT.set(wp != 0); repaint(h); None }
        _ => None,
    }
}

unsafe fn border(h: HWND) -> i32 {
    let dpi = GetDpiForWindow(h);
    GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
}

/// Paints the three buttons into the chrome's picture.
pub(crate) unsafe fn paint(dc: HDC, chrome: HWND, cw: i32) {
    if !ON.get() { return; }
    let zoomed = IsZoomed(GetParent(chrome)) != 0;
    if lights() { return paint_lights(dc, cw); }
    let (ground, plates) = (skin::ground(), skin::caps() == Caps::Plates);
    SelectObject(dc, kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
    for (b, r) in buttons(cw) {
        let (hot, down) = (HOT_BTN.get() == b, DOWN_BTN.get() == b);
        let t = hv(7000 + b as i32, hot);
        let to = if b == HTCLOSE { winrust_common::style::rgb(196, 43, 28) } else { pal().hover };
        let strength = t * if down { 0.75 } else { 1.0 };
        if plates {
            // a plate of its own: round in GNOME, where it is always seen
            let (cx, cy, half) = ((r.left + r.right) / 2, sc(24), sc(if skin::plate().is_none() { 13 } else { 15 }));
            let rest = if skin::plate().is_none() { mix(ground, pal().text, 0.10) } else { ground };
            fill(dc, rc(cx - half, cy - half, cx + half, cy + half), mix(rest, to, strength), if skin::plate().is_none() { half * 2 } else { sc(16) });
        } else if t > 0.01 { fill_rect_solid(dc, &r, mix(ground, to, strength)); }
        let r = if plates { rc(r.left, sc(9), r.right, sc(39)) } else { r };
        let rest = if FRONT.get() { pal().text } else { pal().dim };
        let ink = if b == HTCLOSE { mix(rest, winrust_common::style::rgb(255, 255, 255), t) } else { mix(rest, pal().text, t) };
        let glyph = match b { HTMINBUTTON => "\u{E921}", HTCLOSE => "\u{E8BB}", _ if zoomed => "\u{E923}", _ => "\u{E922}" };
        text(dc, glyph, r, ink, DT_CENTER);
    }
}

/// The three round buttons of the macOS look; their signs appear while the pointer is at one of them.
unsafe fn paint_lights(dc: HDC, cw: i32) {
    let near = hv(7100, is_button(HOT_BTN.get()));
    for (b, r) in buttons(cw) {
        let c = match b { HTCLOSE => (255, 95, 87), HTMINBUTTON => (254, 188, 46), _ => (40, 200, 64) };
        let c = winrust_common::style::rgb(c.0, c.1, c.2);
        let live = if FRONT.get() { c } else { mix(mix(skin::pane(), pal().text, 0.22), c, near) };
        let (x, y) = ((r.left + r.right - sc(LIGHT)) / 2, (r.top + r.bottom - sc(LIGHT)) / 2);
        let dot = rc(x, y, x + sc(LIGHT), y + sc(LIGHT));
        fill(dc, dot, if DOWN_BTN.get() == b { mix(live, 0, 0.25) } else { live }, sc(LIGHT));
        if near > 0.05 {
            SelectObject(dc, kept_font(8, 700, winrust_common::style::icon_face()) as HFONT);
            text(dc, match b { HTCLOSE => "\u{E8BB}", HTMINBUTTON => "\u{E921}", _ => "\u{E710}" }, dot, mix(live, 0, 0.65 * near), DT_CENTER);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_has_its_buttons_a_caption_and_a_sizing_edge() {
        set_dpi(96);
        for (x, y, want) in [(500, 20, HTCAPTION), (999, 20, HTCLOSE), (930, 20, HTMAXBUTTON), (880, 20, HTMINBUTTON), (500, 60, HTCLIENT), (500, 2, HTTOP), (3, 2, HTTOPLEFT), (995, 2, HTTOPRIGHT)] {
            assert_eq!(part(1000, x, y, 5), want, "{x},{y}");
        }
        assert_eq!(part(1000, 999, 0, 0), HTCLOSE, "maximized: the corner of the screen closes");
    }

    #[test]
    fn chosen_buttons_change_sides_in_any_look() {
        use winrust_common::explorer_look::{Buttons, LOOKS, Look};
        set_dpi(96);
        for look in LOOKS {
            skin::TRY.set(look);
            for (own, close, free) in [(Buttons::Mac, 28, 990), (Buttons::Windows, 990, 28)] {
                skin::TRY_BUTTONS.set(own);
                assert_eq!((part(1000, close, 24, 5), part(1000, free, 24, 5)), (HTCLOSE, HTCAPTION), "{look:?} {own:?}");
            }
        }
        skin::TRY.set(Look::Windows);
        ON.set(true);
        skin::TRY_BUTTONS.set(Buttons::Mac);
        assert_eq!((before(), reserved()), (92, 124), "the tabs move aside where no pane is under the buttons");
        ON.set(false);
        skin::TRY_BUTTONS.set(Buttons::Look);
    }

    #[test]
    fn without_a_frame_nothing_is_kept_free() {
        ON.set(false);
        assert_eq!(reserved(), 0);
        assert!(!passes(1000, 20, false));
        set_dpi(96);
        ON.set(true);
        assert_eq!(reserved(), 170);
        assert!(passes(1000, 20, false) && !passes(1000, 20, true) && !passes(1000, 60, false));
        ON.set(false);
    }
}
