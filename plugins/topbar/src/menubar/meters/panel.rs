//! The panel of a meter: opened by resting on it, it goes with the pointer; opened by a click, it stays until the next
//! click elsewhere. It never takes the focus from the app in front.

use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};

const CLASS_NAME: &str = "WinRustMeter";
const WATCH: usize = 1;
const WATCH_MS: u32 = 120;
const AWAY: u8 = 3; // looks in a row without the pointer before a panel nobody clicked goes away
pub(super) const W: i32 = 300;

#[derive(Clone, Copy)]
struct Open {
    hwnd: isize,
    meter: Meter,
    span: (i32, i32), // the meter on the bar, screen px
    pinned: bool,
    clicked: bool, // on this very meter: the next click puts it away
    away: u8,
    turn: usize,
    hot: bool, // the pointer is on the last row
}

thread_local! {
    static OPEN: Cell<Option<Open>> = const { Cell::new(None) };
}

pub(in crate::menubar) fn shown() -> Option<Meter> {
    OPEN.get().map(|o| o.meter)
}

/// The meter was clicked: shows its panel for good, or puts away the one that was.
pub(in crate::menubar) unsafe fn click(meter: Meter, span: (i32, i32)) {
    if OPEN.get().is_some_and(|o| o.meter == meter && o.clicked) { return close(); }
    show(meter, span, true, true);
}

/// The pointer rests on the meter.
pub(in crate::menubar) unsafe fn rest(meter: Meter, span: (i32, i32)) {
    let open = OPEN.get();
    if open.is_none_or(|o| o.meter != meter) { show(meter, span, open.is_some_and(|o| o.pinned), false); }
}

pub(in crate::menubar) unsafe fn close() {
    if let Some(o) = OPEN.take() {
        worker::watch(None, 0);
        KillTimer(o.hwnd as HWND, WATCH);
        DestroyWindow(o.hwnd as HWND);
        InvalidateRect(super::super::hwnd(), null(), 0);
    }
}

/// New readings came.
pub(super) unsafe fn refresh() {
    if let Some(o) = OPEN.get() { InvalidateRect(o.hwnd as HWND, null(), 0); }
}

unsafe fn show(meter: Meter, span: (i32, i32), pinned: bool, clicked: bool) {
    let before = OPEN.get();
    let h = match before {
        Some(o) => o.hwnd as HWND,
        None => create(),
    };
    if h.is_null() { return; }
    OPEN.set(Some(Open { hwnd: h as isize, meter, span, pinned, clicked, away: 0, turn: worker::turn(), hot: false }));
    worker::watch(Some(meter), sc(18));
    let mon = barmon::rect();
    let (w, tall) = (sc(W), sc(paint::HEIGHT));
    let x = model::panel_x((mon[0], mon[2]), span, w, sc(8));
    SetWindowPos(h, HWND_TOPMOST, x, menus::under(), w, tall, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    SetTimer(h, WATCH, WATCH_MS, None);
    InvalidateRect(h, null(), 0);
    InvalidateRect(super::super::hwnd(), null(), 0);
}

unsafe fn create() -> HWND {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let hi = GetModuleHandleW(null());
    let class = wide(CLASS_NAME);
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), style: CS_DROPSHADOW, ..zeroed() });
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null());
    if !h.is_null() {
        let (corner, line) = (if style().square() { 1i32 } else { 2 }, pal().line);
        DwmSetWindowAttribute(h, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &corner as *const i32 as _, 4);
        DwmSetWindowAttribute(h, 34 /* DWMWA_BORDER_COLOR */, &line as *const u32 as _, 4);
    }
    h
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(h, &mut ps);
            if let Some(o) = OPEN.get() { paint::window(h, dc, o.meter, o.hot); }
            EndPaint(h, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_TIMER => {
            look(h);
            0
        }
        WM_LBUTTONUP => {
            if paint::on_last_row((lp >> 16) as i16 as i32) && !fly::PREVIEW.load(Relaxed) {
                close();
                menus::task_manager();
            }
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

/// Where the pointer is, what it does, and whether the worker has news.
unsafe fn look(h: HWND) {
    let Some(mut o) = OPEN.get() else { return };
    let (mut p, mut r): (POINT, RECT) = (zeroed(), zeroed());
    GetCursorPos(&mut p);
    GetWindowRect(h, &mut r);
    let inside = p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
    let on_meter = p.x >= o.span.0 && p.x < o.span.1 && p.y >= barmon::top() && p.y < r.top; // and the gap between the two
    let pressed = [VK_LBUTTON, VK_RBUTTON].iter().any(|&k| GetAsyncKeyState(k as i32) < 0);
    o.away = if inside || on_meter { 0 } else { o.away.saturating_add(1) };
    let gone = if o.pinned { pressed && !inside && !on_meter } else { o.away >= AWAY };
    if gone || !menubar::up() || fly::open_kind().is_some() { return close(); }
    let hot = inside && paint::on_last_row(p.y - r.top);
    if hot != o.hot || worker::turn() != o.turn { InvalidateRect(h, null(), 0); }
    (o.hot, o.turn) = (hot, worker::turn());
    OPEN.set(Some(o));
}
