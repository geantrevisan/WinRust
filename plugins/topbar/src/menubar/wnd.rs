//! The menu bar's window: the pointer over it and its clicks.

use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

const REST: usize = 1;
const REST_MS: u32 = 350; // the pointer stays this long on a meter before its panel opens
const DRAG: i32 = 6;

/// A part of the right end under a button that is still down: let go, it opens; carried along, it changes places.
#[derive(Clone, Copy)]
pub(super) struct Press {
    part: Part,
    x: i32,
    at: u64,
    carried: bool,
}

pub(super) unsafe fn create() -> HWND {
    let hi = GetModuleHandleW(null());
    let class = wide(CLASS);
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() });
    CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null())
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(r) = told::message(h, msg, wp, lp) { return r; }
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(h, &mut ps);
            draw::paint(h, dc);
            EndPaint(h, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            let x = (lp & 0xFFFF) as i16 as i32;
            if !carry(h, x) { hover(h, ST.with_borrow(|s| model::part_at(&s.spans, x))); }
            0
        }
        WM_MOUSELEAVE => {
            hover(h, None);
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lp & 0xFFFF) as i16 as i32;
            KillTimer(h, REST);
            match ST.with_borrow(|s| model::part_at(&s.spans, x)) {
                Some(part) if model::RIGHT.iter().any(|r| r.0 == part) => {
                    ST.with_borrow_mut(|s| s.press = Some(Press { part, x, at: now_ms(), carried: false }));
                    SetCapture(h);
                }
                Some(part) => click(h, part),
                None => {}
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(p) = ST.with_borrow_mut(|s| s.press.take()) {
                ReleaseCapture();
                if p.carried {
                    save_order(&order());
                    InvalidateRect(h, null(), 0);
                } else {
                    fly::note_held_press(p.at);
                    click(h, p.part);
                }
            }
            0
        }
        WM_CAPTURECHANGED => {
            // taken away in the middle of a drag: what was done so far stays
            if ST.with_borrow_mut(|s| s.press.take()).is_some_and(|p| p.carried) { save_order(&order()); }
            0
        }
        WM_TIMER => {
            KillTimer(h, REST);
            if let Some((Part::Meter(m), span)) = ST.with_borrow(|s| s.hot).and_then(|p| span_of(h, p).map(|r| (p, r)))
                && fly::open_kind().is_none() { meters::panel::rest(m, span); }
            0
        }
        WM_RBUTTONUP => {
            let mut p: POINT = zeroed();
            GetCursorPos(&mut p);
            meters::panel::close();
            let at = (lp & 0xFFFF) as i16 as i32;
            let x = if fly::PREVIEW.load(Relaxed) { at } else { p.x };
            match ST.with_borrow(|s| model::part_at(&s.spans, at)) {
                Some(Part::Meter(m)) => meter_menu::open(m, x),
                _ => menus::customize(x),
            }
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

/// The part whose menu is on screen now.
pub(super) fn open_part() -> Option<Part> {
    ST.with_borrow(|s| s.open).filter(|p| p.drops() && fly::is_open(fly::Kind::Menu))
}

/// Where `part` stands, screen px.
unsafe fn span_of(h: HWND, part: Part) -> Option<(i32, i32)> {
    let (from, to) = ST.with_borrow(|s| s.spans.iter().find(|s| s.0 == part).map(|s| s.1))?;
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    Some((r.left + from, r.left + to))
}

/// The pointer moved with a part under the button: true while it is carried.
unsafe fn carry(h: HWND, x: i32) -> bool {
    let Some(mut p) = ST.with_borrow(|s| s.press) else { return false };
    if !p.carried {
        if (x - p.x).abs() < sc(DRAG) { return true; }
        p.carried = true;
        meters::panel::close();
        ST.with_borrow_mut(|s| s.press = Some(p));
    }
    let now = order();
    if let Some(next) = ST.with_borrow(|s| model::carried(&now, &s.spans, p.part, x)) {
        ST.with_borrow_mut(|s| s.order = Some(next));
        wake();
        UpdateWindow(h); // the next move looks at where the parts stand now
    }
    true
}

unsafe fn hover(h: HWND, part: Option<Part>) {
    if ST.with_borrow_mut(|s| std::mem::replace(&mut s.hot, part)) == part { return; }
    InvalidateRect(h, null(), 0);
    KillTimer(h, REST);
    if let Some(Part::Meter(m)) = part {
        // along the meters with one panel open: the next one at once
        match (meters::panel::shown(), span_of(h, Part::Meter(m))) {
            (Some(_), Some(span)) => meters::panel::rest(m, span),
            _ => { SetTimer(h, REST, REST_MS, None); }
        }
    }
    if let (Some(now), Some(next)) = (open_part(), part) && next.drops() && next != now {
        open(h, next); // along the menus with one open: the next one
    }
}

pub(super) unsafe fn click(h: HWND, part: Part) {
    // the press has closed this part's own menu, or is about to: it stays closed
    let same = ST.with_borrow(|s| s.open) == Some(part) && part.drops();
    if same && (fly::is_open(fly::Kind::Menu) || fly::menu_just_closed()) {
        fly::close_now();
        ST.with_borrow_mut(|s| s.open = None);
        InvalidateRect(h, null(), 0);
        return;
    }
    open(h, part);
}

unsafe fn open(h: HWND, part: Part) {
    let Some(span) = span_of(h, part) else { return };
    if !matches!(part, Part::Meter(_)) { meters::panel::close(); }
    ST.with_borrow_mut(|s| s.open = Some(part));
    menus::open(part, span);
    InvalidateRect(h, null(), 0);
}
