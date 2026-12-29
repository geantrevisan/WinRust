//! The window of the quick look. It never takes the keyboard from the file list.
use super::{*, paint::{BAR, HEAD, body, parts, visible}};
use crate::ui::{WM_MOUSELEAVE, inside, mix, pal, sc};
use load::What;
use windows_sys::Win32::{Graphics::Dwm::DwmSetWindowAttribute, UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent}};

const SHOW: usize = 1; // what is being read takes a while: the window comes without it
pub(super) const FOLLOW: usize = 2;
const PLAY: usize = 3;

unsafe fn class(name: &str, proc: WNDPROC) -> Vec<u16> {
    let class = w(name);
    RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: proc, hInstance: GetModuleHandleW(ptr::null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() });
    class
}

/// The work area of the monitor window `h` is on.
unsafe fn area(h: HWND) -> RECT {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
    m.rcWork
}

/// The largest the content may be.
unsafe fn room(root: HWND, full: bool) -> (i32, i32) {
    let a = area(root);
    let part = if full { 100 } else { 82 };
    ((a.right - a.left) * part / 100, (a.bottom - a.top) * part / 100 - sc(HEAD))
}

pub(super) fn open(root: HWND, t: Target) {
    unsafe {
        let name = class("RxQuickLook", Some(proc));
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name.as_ptr(), w(&t.name).as_ptr(), WS_POPUP | WS_CLIPCHILDREN, 0, 0, 1, 1, root, ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null());
        if h.is_null() { return; }
        let corners: i32 = if winrust_common::style::style().square() { 1 } else { 2 };
        DwmSetWindowAttribute(h, 33, &corners as *const _ as _, 4);
        DwmSetWindowAttribute(h, 34, &mix(pal().line, pal().text, 0.12) as *const _ as _, 4);
        NOW.set(Some(Quick { hwnd: h as isize, root: root as isize, target: t, show: Show::Waiting, player: None, film: 0, full: false, hot: Part::None, sized: false }));
        ask();
        SetTimer(h, SHOW, 250, None);
    }
}

/// Has the file of the window read.
unsafe fn ask() {
    let Some((h, root, t, full)) = with(|q| (q.hwnd, q.root, q.target.clone(), q.full)) else { return };
    load::ask(h, Ask::Open(t.path.clone(), kind(&t)), room(root as HWND, full));
}

/// Another file was selected.
unsafe fn follow() {
    let Some(t) = target() else { return };
    let Some((h, before)) = with(|q| (q.hwnd as HWND, q.target.path != t.path)) else { return };
    if !before { return; }
    SetWindowTextW(h, w(&t.name).as_ptr());
    stop();
    with(|q| q.target = t);
    ask();
}

/// Lets go of a film or sound.
unsafe fn stop() {
    let Some((player, film, h)) = with(|q| (q.player.take(), std::mem::take(&mut q.film), q.hwnd as HWND)) else { return };
    KillTimer(h, PLAY);
    drop(player);
    if film != 0 { DestroyWindow(film as HWND); }
}

/// The size the window takes for what it shows.
unsafe fn wanted(show: &Show, root: HWND, full: bool, film: Option<(i32, i32)>) -> (i32, i32) {
    let (rw, rh) = room(root, full);
    if full { return (rw, rh + sc(HEAD)); }
    let around = |(w, h): (i32, i32), more: i32| (w.max(sc(420)).min(rw), h.max(sc(200)) + sc(HEAD) + more);
    match show {
        Show::Picture(p) | Show::Page(p, ..) => around(kind::fit(p.size, (rw, rh)), 0),
        Show::Text { .. } => (sc(860).min(rw), sc(720).min(rh) + sc(HEAD)),
        Show::Media { film: true } => around(kind::fit(film.unwrap_or((sc(960), sc(540))), (rw, rh - sc(BAR))), sc(BAR)),
        Show::Media { film: false } => (sc(480), sc(HEAD) + sc(160) + sc(BAR)),
        Show::Card(..) | Show::Waiting => (sc(520), sc(HEAD) + sc(200)),
    }
}

/// Puts the window, sized for its content, in the middle of the screen the file manager is on.
unsafe fn place() {
    let Some((h, root, size, film)) = with(|q| {
        let film = q.player.as_ref().and_then(|p| p.size());
        (q.hwnd as HWND, q.root as HWND, wanted(&q.show, q.root as HWND, q.full, film), q.film as HWND)
    }) else { return };
    let a = area(root);
    KillTimer(h, SHOW);
    SetWindowPos(h, ptr::null_mut(), a.left + (a.right - a.left - size.0) / 2, a.top + (a.bottom - a.top - size.1) / 2, size.0, size.1, SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW);
    if !film.is_null() {
        let r = with(|q| body(&q.show, size)).unwrap_or_default();
        SetWindowPos(film, ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_NOZORDER);
    }
    InvalidateRect(h, ptr::null(), 0);
}

unsafe fn loaded(h: HWND, l: Loaded) {
    if !load::ERA.is_live(l.era) { return; }
    let show = match l.what {
        What::Picture(p) => Show::Picture(p),
        What::Page(p, n, of) => {
            // another page of the same document: the window stays as it is
            let same = with(|q| matches!(q.show, Show::Page(..))).unwrap_or(false) && n > 0;
            with(|q| q.show = Show::Page(p, n, of));
            if same { InvalidateRect(h, ptr::null(), 0); } else { place(); }
            return;
        }
        What::Text(lines, cut) => Show::Text { lines, cut, top: 0 },
        What::Card(p, n) => Show::Card(p, n),
        What::Media => media(h),
    };
    with(|q| q.show = show);
    place();
}

/// Starts the film or sound of the window; without a player for it, the card of the file.
unsafe fn media(h: HWND) -> Show {
    let Some(t) = with(|q| q.target.clone()) else { return Show::Waiting };
    let film = kind(&t) == Kind::Film;
    let child = if film {
        let name = class("RxQuickFilm", Some(film::proc));
        CreateWindowExW(WS_EX_NOACTIVATE, name.as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE, 0, 0, 1, 1, h, ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null())
    } else { ptr::null_mut() };
    let player = film::Player::open(&t.path, child);
    if player.is_none() {
        if !child.is_null() { DestroyWindow(child); }
        return Show::Card(None, None);
    }
    with(|q| (q.player, q.film, q.sized) = (player, child as isize, !film));
    SetTimer(h, PLAY, 200, None);
    Show::Media { film }
}

/// The page before or after, or a screenful of text. False when there is nothing to turn.
pub(super) fn page(by: i32) -> bool {
    let mut cr: RECT = unsafe { std::mem::zeroed() };
    let turn = with(|q| {
        unsafe { GetClientRect(q.hwnd as HWND, &mut cr) };
        match &mut q.show {
            Show::Page(_, n, of) => Some(Some(n.saturating_add_signed(by).min(of.saturating_sub(1))).filter(|to| to != n)),
            Show::Text { lines, top, .. } => {
                let many = visible(cr.bottom);
                *top = top.saturating_add_signed(by as isize * many.saturating_sub(1).max(1) as isize).min(lines.len().saturating_sub(many));
                unsafe { InvalidateRect(q.hwnd as HWND, ptr::null(), 0) };
                Some(None)
            }
            _ => None,
        }
    }).flatten();
    if let Some(Some(n)) = turn {
        if let Some((h, root, full)) = with(|q| (q.hwnd, q.root, q.full)) { load::ask(h, Ask::Page(n), unsafe { room(root as HWND, full) }); }
    }
    turn.is_some()
}

unsafe fn wheel(h: HWND, by: i32) {
    let paged = with(|q| {
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(h, &mut cr);
        if let Show::Text { lines, top, .. } = &mut q.show {
            *top = top.saturating_add_signed(-(by * 3 / 120) as isize).min(lines.len().saturating_sub(visible(cr.bottom)));
            InvalidateRect(h, ptr::null(), 0);
        }
        matches!(q.show, Show::Page(..))
    });
    if paged == Some(true) && by != 0 { page(if by > 0 { -1 } else { 1 }); }
}

unsafe fn part_at(h: HWND, lp: LPARAM) -> (Part, i32) {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    let hit = with(|q| parts(&q.show, (cr.right, cr.bottom)).into_iter().find(|(_, r)| inside(r, x, y)));
    hit.flatten().map_or((Part::None, 0), |(p, r)| (p, (x - r.left) * 1000 / (r.right - r.left).max(1)))
}

unsafe fn press(h: HWND, p: Part, at: i32) {
    match p {
        Part::Close => return close(),
        Part::Open => {
            let Some((root, t)) = with(|q| (q.root as HWND, q.target.clone())) else { return };
            close();
            return activate(root, t.path, t.dir);
        }
        Part::Full => { with(|q| q.full = !q.full); let shown = with(|q| matches!(q.show, Show::Picture(_) | Show::Page(..))); place(); if shown == Some(true) { ask(); } }
        Part::Before | Part::After => { page(if p == Part::Before { -1 } else { 1 }); }
        Part::Play => { with(|q| if let Some(p) = &mut q.player { p.toggle(); }); }
        Part::Sound => { with(|q| if let Some(p) = &mut q.player { p.quiet(); }); }
        Part::Seek => { with(|q| if let Some(p) = &mut q.player { p.seek(f64::from(at) / 1000.0); }); }
        Part::None => {}
    }
    InvalidateRect(h, ptr::null(), 0);
}

unsafe fn tick(h: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    let size = with(|q| {
        let p = q.player.as_mut()?;
        p.tick();
        if q.sized { return None; }
        q.sized = p.size().is_some();
        q.sized.then_some(())
    }).flatten();
    if size.is_some() { return place(); }
    InvalidateRect(h, &ui::rc(0, cr.bottom - sc(BAR), cr.right, cr.bottom), 0);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => { paint::paint(h); 0 }
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT, // the list keeps the keyboard
        crate::wm::WM_QUICK => { loaded(h, crate::wm::QUICK.take(wp)); 0 }
        WM_TIMER => {
            match wp {
                SHOW => place(),
                FOLLOW => { KillTimer(h, FOLLOW); follow(); }
                PLAY => tick(h),
                _ => { InvalidateRect(h, ptr::null(), 0); } // a button lights up
            }
            0
        }
        WM_MOUSEWHEEL => { wheel(h, (wp >> 16) as i16 as i32); 0 }
        WM_NCHITTEST => {
            let hit = DefWindowProcW(h, m, wp, lp);
            let mut p = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
            ScreenToClient(h, &mut p);
            let free = p.y < sc(HEAD) && part_at(h, ((p.y as u16 as isize) << 16) | p.x as u16 as isize).0 == Part::None;
            if hit == HTCLIENT as LRESULT && free { HTCAPTION as LRESULT } else { hit } // the header moves the window
        }
        WM_NCLBUTTONDBLCLK => { press(h, Part::Full, 0); 0 }
        WM_LBUTTONDOWN => {
            let (p, at) = part_at(h, lp);
            if p == Part::Seek { SetCapture(h); }
            press(h, p, at);
            0
        }
        WM_LBUTTONUP => { ReleaseCapture(); 0 }
        WM_MOUSEMOVE => {
            let (p, at) = part_at(h, lp);
            if wp & 1 != 0 && p == Part::Seek { press(h, p, at); }
            if with(|q| std::mem::replace(&mut q.hot, p) != p) == Some(true) { InvalidateRect(h, ptr::null(), 0); }
            TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            0
        }
        WM_MOUSELEAVE => { with(|q| q.hot = Part::None); InvalidateRect(h, ptr::null(), 0); 0 }
        WM_DESTROY => {
            stop();
            load::ask(0, Ask::Close, (0, 0));
            drop(NOW.take());
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
