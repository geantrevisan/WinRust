//! The first window after an install: which system the bar should look like. A click shows it at once, on the real bar.
//! Kept to one time by `%APPDATA%\WinRust\welcome.txt`; whoever used the bar before the window existed never sees it.

use super::*;
use i18n::bar_presets::{self as looks, READY, Ready};
use i18n::explorer_look as folders;

mod paint;

const CLASS: &str = "WinRustWelcome";
const W: i32 = 780;
const H: i32 = 560;
/// What the pointer or the keys can stand on: a look, or one of the two buttons.
const KEEP: usize = READY.len();
const DONE: usize = KEEP + 1;

#[derive(Default)]
struct State { hover: Cell<Option<usize>>, keys: Cell<Option<usize>>, chosen: Cell<Option<usize>>, dpi: Cell<i32> }

thread_local! {
    static STATE: State = State::default();
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
}

fn px(n: i32) -> i32 { STATE.with(|s| (n * s.dpi.get().max(96) + 48) / 96) }

fn seen_file() -> PathBuf { appdata_file(r"WinRust\welcome.txt") }

/// Nobody was here before: no mark of this window, and nothing that the bar writes while it is used.
fn due(seen: bool, used: bool) -> bool { !seen && !used }

/// At the bar's start. True: the window is up.
pub(crate) unsafe fn first() -> bool {
    let used = ["topbar-usage.txt", "topbar-recent.txt", "topbar-pin-order.txt", "topbar-tray.txt", looks::MINE].iter().any(|f| appdata_file(f).exists());
    let show = due(seen_file().exists(), used);
    if !seen_file().exists() {
        if let Some(d) = seen_file().parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(seen_file(), "1");
    }
    show && open()
}

pub(crate) unsafe fn open() -> bool {
    if !WND.get().is_null() && IsWindow(WND.get()) != 0 { SetForegroundWindow(WND.get()); return true; }
    let (hi, class) = (GetModuleHandleW(null()), wide(CLASS));
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(barmon::hmon(), &mut mi) == 0 { return false; }
    let a = mi.rcWork;
    let title = wide(&format!("WinRust - {}", paint::title()));
    let h = CreateWindowExW(WS_EX_APPWINDOW, class.as_ptr(), title.as_ptr(), WS_POPUP | WS_SYSMENU, a.left, a.top, 10, 10, null_mut(), null_mut(), hi, null());
    if h.is_null() { return false; }
    WND.set(h);
    STATE.with(|s| { s.dpi.set(windows_sys::Win32::UI::HiDpi::GetDpiForWindow(h) as i32); s.chosen.set(None); s.keys.set(None); s.hover.set(None); });
    let (w, hh) = (px(W), px(H));
    SetWindowPos(h, null_mut(), a.left + (a.right - a.left - w) / 2, a.top + (a.bottom - a.top - hh) / 2, w, hh, SWP_NOZORDER | SWP_NOACTIVATE);
    frame(h);
    winrust_common::icons::apply(h, 1);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    true
}

unsafe fn frame(h: HWND) {
    let corner: i32 = if style().square() { 1 } else { 2 };
    DwmSetWindowAttribute(h, 33, &corner as *const i32 as _, 4);
    let border = pal().line;
    DwmSetWindowAttribute(h, 34, &border as *const u32 as _, 4);
}

/// The file manager's look that goes with the bar's. The buttons of the windows stay as they are.
fn folder_look(r: Ready) -> folders::Look {
    match r { Ready::Mac => folders::Look::Mac, Ready::Deepin => folders::Look::Deepin, Ready::Gnome => folders::Look::Gnome, _ => folders::Look::Windows }
}

unsafe fn act(h: HWND, i: usize) {
    let preview = fly::PREVIEW.load(Relaxed);
    match i {
        KEEP => {
            // back to what was there before the first click
            if !preview && STATE.with(|s| s.chosen.take()).is_some() && looks::undo() { PostMessageW(BAR.load(Relaxed) as HWND, RELOAD_OPTS_MSG.get(), 0, 0); }
            DestroyWindow(h);
        }
        DONE => _ = DestroyWindow(h),
        _ => {
            let Some(&r) = READY.get(i) else { return };
            STATE.with(|s| s.chosen.set(Some(i)));
            if !preview && looks::switch(&r.look()) {
                let _ = folders::set_look(folder_look(r));
                PostMessageW(BAR.load(Relaxed) as HWND, RELOAD_OPTS_MSG.get(), 0, 0);
                i18n::style::broadcast();
            }
            InvalidateRect(h, null(), 0);
        }
    }
}

/// Where the arrows go from `at`: the looks stand in rows of three, the buttons under them.
fn step(at: Option<usize>, key: u16) -> usize {
    let Some(at) = at else { return 0 };
    match key {
        VK_LEFT => at.saturating_sub(1),
        VK_RIGHT => (at + 1).min(DONE),
        VK_UP => if at >= KEEP { KEEP - 3 + 2 * (at - KEEP) } else if at >= 3 { at - 3 } else { at },
        VK_DOWN => if at + 3 < KEEP { at + 3 } else if at < KEEP { DONE } else { at },
        _ => at,
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    match msg {
        WM_PAINT => { paint::window(h); return 0; }
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE => {
            let mut te = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut te);
            let now = paint::hit(at.0, at.1);
            if STATE.with(|s| s.hover.replace(now)) != now { InvalidateRect(h, null(), 0); }
        }
        WM_MOUSELEAVE => if STATE.with(|s| s.hover.take()).is_some() { InvalidateRect(h, null(), 0); },
        WM_LBUTTONUP => if let Some(i) = paint::hit(at.0, at.1) { act(h, i); return 0; },
        WM_NCHITTEST => {
            // everything but the looks and buttons moves the window
            let mut p = POINT { x: at.0, y: at.1 };
            ScreenToClient(h, &mut p);
            return if paint::hit(p.x, p.y).is_some() { HTCLIENT } else { HTCAPTION } as LRESULT;
        }
        WM_NCMOUSEMOVE => if STATE.with(|s| s.hover.take()).is_some() { InvalidateRect(h, null(), 0); },
        WM_KEYDOWN => match wp as u16 {
            VK_ESCAPE => { DestroyWindow(h); return 0; }
            VK_RETURN | VK_SPACE => { act(h, STATE.with(|s| s.keys.get()).unwrap_or(DONE)); return 0; }
            VK_TAB => {
                let back = GetKeyState(VK_SHIFT as i32) < 0;
                STATE.with(|s| s.keys.set(Some(s.keys.get().map_or(0, |k| (k + if back { DONE } else { 1 }) % (DONE + 1)))));
                InvalidateRect(h, null(), 0);
            }
            k @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) => {
                STATE.with(|s| s.keys.set(Some(step(s.keys.get(), k))));
                InvalidateRect(h, null(), 0);
            }
            _ => {}
        },
        WM_DPICHANGED if lp != 0 => {
            STATE.with(|s| s.dpi.set((wp & 0xFFFF) as i32));
            let r = &*(lp as *const RECT);
            SetWindowPos(h, null_mut(), r.left, r.top, px(W), px(H), SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_DESTROY => WND.set(null_mut()),
        m if m == i18n::style::msg() => { frame(h); InvalidateRect(h, null(), 0); }
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_user_is_greeted() {
        assert!(due(false, false));
        assert!(!due(true, false) && !due(false, true) && !due(true, true));
    }

    #[test]
    fn the_arrows_reach_everything() {
        assert_eq!((step(None, VK_DOWN), step(Some(0), VK_LEFT), step(Some(DONE), VK_RIGHT)), (0, 0, DONE));
        assert_eq!((step(Some(1), VK_DOWN), step(Some(4), VK_UP), step(Some(4), VK_DOWN)), (4, 1, DONE));
        assert_eq!((step(Some(KEEP), VK_UP), step(Some(DONE), VK_UP), step(Some(DONE), VK_LEFT)), (3, 5, KEEP));
    }
}
