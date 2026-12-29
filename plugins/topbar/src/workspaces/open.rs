//! Reading the windows on the screen, and opening a workspace: moving what runs, starting what does not.

use super::*;
use super::book::{back, pair, same_app, share};

const TICK: u32 = 250;
const WAIT: u64 = 30_000; // how long a program that was started may take to show its window
const SETTLE: u64 = 1_500; // a new window is put in place again until then: many restore their own size at first

struct Coming { left: Vec<Spot>, known: Vec<isize>, placed: Vec<(isize, u64, Spot)>, until: u64 }

thread_local! {
    static COMING: RefCell<Option<Coming>> = const { RefCell::new(None) };
    static TIMER: Cell<usize> = const { Cell::new(0) };
}

unsafe fn screen_of(m: HMONITOR) -> Option<([i32; 2], [i32; 4])> {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(m, &mut mi) == 0 { return None; }
    let (r, w) = (mi.rcMonitor, mi.rcWork);
    Some(([r.left, r.top], [w.left, w.top, w.right, w.bottom]))
}

/// A Store app by its id, else the program. "" for what cannot be started again: a script's or a dialog's host.
unsafe fn app_of(w: HWND) -> String {
    let id = win_text_prop(w, 5);
    if packaged(&id) { return id; }
    let exe = exe_raw(w);
    if is_host(&exe) { String::new() } else { exe }
}

fn file_window(app: &str) -> bool {
    std::path::Path::new(app).file_name().is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe") || n.eq_ignore_ascii_case("rust-explorer.exe"))
}

/// The folder each window of a file manager shows.
unsafe fn folders() -> Vec<(isize, String)> {
    use windows::Win32::UI::Shell::{IShellWindows, IWebBrowser2, PathCreateFromUrlW, ShellWindows};
    use windows::Win32::System::Variant::VARIANT;
    let Ok(sw) = CoCreateInstance::<_, IShellWindows>(&ShellWindows, None, CLSCTX_ALL) else { return vec![] };
    (0..sw.Count().unwrap_or(0)).filter_map(|i| {
        let b = sw.Item(&VARIANT::from(i)).ok()?.cast::<IWebBrowser2>().ok()?;
        let (h, url) = (b.HWND().ok()?.0, b.LocationURL().ok()?);
        let (mut path, mut n) = ([0u16; 1024], 1024u32);
        PathCreateFromUrlW(PCWSTR(url.as_ptr()), windows::core::PWSTR(path.as_mut_ptr()), &mut n, 0).ok()?;
        let path = wstr_of(&path);
        std::path::Path::new(&path).is_absolute().then_some((h, path))
    }).collect()
}

/// (window, program, folder) of the windows that have a button on the bar, the one in front first.
unsafe fn windows(minimized: bool) -> Vec<(isize, String, String)> {
    let mut all: Vec<(isize, String, String)> = arrange::collect(minimized).into_iter().map(|w| (w as isize, app_of(w), String::new())).filter(|w| !w.1.is_empty()).collect();
    if all.iter().any(|w| file_window(&w.1)) {
        let shown = folders();
        for w in &mut all { if let Some((_, dir)) = shown.iter().find(|f| f.0 == w.0) { w.2 = dir.clone(); } }
    }
    all
}

/// The windows on the screen now. The last of them is the one in front, so opening them in turn gives the same order.
pub(super) unsafe fn now() -> Vec<Spot> {
    windows(false).into_iter().rev().filter_map(|(w, app, folder)| {
        let w = w as HWND;
        let (corner, work) = screen_of(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST))?;
        let max = IsZoomed(w) != 0;
        let mut r: RECT = zeroed();
        GetWindowRect(w, &mut r);
        if max {
            let mut wp: WINDOWPLACEMENT = zeroed();
            wp.length = size_of::<WINDOWPLACEMENT>() as u32;
            if GetWindowPlacement(w, &mut wp) != 0 { r = wp.rcNormalPosition; }
        }
        (r.right > r.left && r.bottom > r.top).then(|| Spot { app, folder, max, screen: (corner[0], corner[1]), at: share([r.left, r.top, r.right, r.bottom], work) })
    }).collect()
}

/// Puts `w` in its place, on top of what was put before. Everything is posted: a program that hangs must not hold the bar.
unsafe fn place(w: HWND, s: &Spot) {
    let monitor = MonitorFromPoint(POINT { x: s.screen.0 + 1, y: s.screen.1 + 1 }, MONITOR_DEFAULTTOPRIMARY);
    let Some((_, work)) = screen_of(monitor) else { return };
    let there = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == monitor;
    let top = SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    if s.max && there && IsZoomed(w) != 0 { SetWindowPos(w, HWND_TOP, 0, 0, 0, 0, top | SWP_NOMOVE | SWP_NOSIZE); return; }
    if IsIconic(w) != 0 || IsZoomed(w) != 0 { ShowWindowAsync(w, SW_RESTORE); }
    let [l, t, r, b] = back(s.at, work);
    let size = if GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME == 0 { SWP_NOSIZE } else { 0 };
    SetWindowPos(w, HWND_TOP, l, t, r - l, b - t, top | size);
    if s.max { ShowWindowAsync(w, SW_MAXIMIZE); }
}

/// The program where it is now: an update moves some of them into a folder of the new version.
fn current(exe: &str) -> Option<String> {
    let p = std::path::Path::new(exe);
    if p.is_file() { return Some(exe.to_string()); }
    let (name, up) = (p.file_name()?, p.parent()?.parent()?);
    std::fs::read_dir(up).ok()?.flatten().map(|d| d.path().join(name))
        .filter(|f| f.is_file() && same_app(&f.to_string_lossy(), exe))
        .max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok()).map(|f| f.to_string_lossy().into_owned())
}

unsafe fn start(s: &Spot) -> bool {
    AllowSetForegroundWindow(u32::MAX);
    if packaged(&s.app) { return activate_app(&s.app); }
    if file_window(&s.app) {
        if !s.folder.is_empty() && !std::path::Path::new(&s.folder).is_dir() { return false; }
        match file_manager::replacement() {
            Some(rx) if s.folder.is_empty() => open_file_manager(&rx, true),
            Some(rx) => match file_manager::target(&s.folder, &rx) { Some(t) => _ = t.launch(&rx, true), None => return false },
            None => activate::open(&wide(if s.folder.is_empty() { "explorer.exe" } else { &s.folder })),
        }
        return true;
    }
    current(&s.app).is_some_and(|exe| i18n::launch::new_instance(&exe, "", ""))
}

/// Reading the folders asks other programs: on a thread, then the bar goes on with `go`.
pub(super) fn open(space: Space) {
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let ready = Box::into_raw(Box::new((space, windows(true))));
        if PostMessageW(BAR.load(Relaxed) as HWND, WORKSPACE, 0, ready as isize) == 0 { drop(Box::from_raw(ready)); }
    });
}

/// WORKSPACE with `lp` from `open`: running programs to their places, the others are started.
pub(super) unsafe fn go(lp: LPARAM) {
    let (space, running) = *Box::from_raw(lp as *mut (Space, Vec<(isize, String, String)>));
    let mut left = Vec::new();
    for (s, w) in space.spots.iter().zip(pair(&space.spots, &running)) {
        match w {
            Some(w) => place(w as HWND, s),
            None => if start(s) { left.push(s.clone()); },
        }
    }
    if left.is_empty() { return; }
    let known = arrange::collect(true).into_iter().map(|w| w as isize).chain(running.iter().map(|w| w.0)).collect();
    COMING.set(Some(Coming { left, known, placed: vec![], until: now_ms() + WAIT }));
    if TIMER.get() == 0 { TIMER.set(SetTimer(null_mut(), 0, TICK, Some(look))); }
}

unsafe extern "system" fn look(_: HWND, _: u32, id: usize, _: u32) {
    let now = now_ms();
    let waits = |c: &Coming| now < c.until && (!c.left.is_empty() || c.placed.iter().any(|p| now - p.1 < SETTLE));
    let Some(mut c) = COMING.take().filter(waits) else {
        KillTimer(null_mut(), id);
        TIMER.set(0);
        return;
    };
    let held = GetAsyncKeyState(VK_LBUTTON as i32) < 0; // the user may be moving a window: it is theirs
    for w in arrange::collect(true) {
        if c.known.contains(&(w as isize)) { continue; }
        c.known.push(w as isize);
        let app = app_of(w);
        // folders were opened in this order; the window does not say yet which one it shows
        let mine = |s: &Spot| same_app(&s.app, &app) || (file_window(&s.app) && file_window(&app));
        if let Some(i) = c.left.iter().position(mine) { let s = c.left.remove(i); c.placed.push((w as isize, now, s)); }
    }
    if held { c.placed.clear(); }
    for (w, since, s) in &c.placed { if now - since < SETTLE && IsWindow(*w as HWND) != 0 { place(*w as HWND, s); } }
    COMING.set(Some(c));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window of this test goes to its saved place and back to full size. Run by hand: it shows for a moment.
    #[test]
    #[ignore]
    fn a_window_takes_its_place() {
        unsafe {
            let w = CreateWindowExW(WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), wide("workspaces test").as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 50, 60, 500, 400, null_mut(), null_mut(), null_mut(), null());
            let settle = || { let mut m: MSG = zeroed(); for _ in 0..30 { while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(10)); } };
            settle();
            let (corner, work) = screen_of(MonitorFromWindow(w, MONITOR_DEFAULTTOPRIMARY)).unwrap();
            let spot = Spot { app: "x".into(), folder: String::new(), max: false, screen: (corner[0], corner[1]), at: [1000, 2000, 6000, 8000] };
            place(w, &spot);
            settle();
            let mut r: RECT = zeroed();
            GetWindowRect(w, &mut r);
            let half = [r.left, r.top, r.right, r.bottom];
            place(w, &Spot { max: true, ..spot.clone() });
            settle();
            let max = IsZoomed(w) != 0;
            place(w, &spot);
            settle();
            GetWindowRect(w, &mut r);
            DestroyWindow(w);
            assert_eq!((half, max, [r.left, r.top, r.right, r.bottom]), (back(spot.at, work), true, back(spot.at, work)));
            println!("windows read: {}", now().len());
        }
    }
}
