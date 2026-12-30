//! The desktop's icons, read in the background. A program, a shortcut and a customized folder carry their icon on the
//! disk, and the big picture of it is cut out of the file as well: with the whole desktop asked for at once (at
//! sign-in, on a cold disk) the desktop did not answer the mouse for seconds. The names show at once now, and the icons
//! come as they are read. One or two of them, as after a new file, are still read on the spot: nothing blinks then.
#![allow(unsafe_op_in_unsafe_fn)]

use std::{cell::RefCell, collections::{HashMap, VecDeque}, path::{Path, PathBuf}, sync::{Condvar, Mutex, OnceLock}};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::{GA_ROOT, GetAncestor}};
use crate::{ST, State, desk_alpha, desk_icons, icon_of, wm};

const READERS: usize = 3;
/// So many icons are read on the spot.
const FEW: usize = 2;

struct Job { era: u32, main: isize, dir: PathBuf, name: String, is_dir: bool, px: i32 }
struct Found { era: u32, dir: PathBuf, name: String, is_dir: bool, px: i32, idx: i32, pixels: Option<Box<[u32]>> }

static WORK: (Mutex<VecDeque<Job>>, Condvar) = (Mutex::new(VecDeque::new()), Condvar::new());
static DONE: Mutex<(Vec<Found>, bool)> = Mutex::new((Vec::new(), false)); // what is ready, and whether the window was told

#[derive(Default)]
struct Asked {
    era: u32,
    sizes: HashMap<String, i32>, // the row and the size its icon was asked in, until it comes; one that cannot be drawn stays
    last: HashMap<String, i32>,  // the icons of the listing before: shown until the new ones are there
}
thread_local! { static ASKED: RefCell<Asked> = RefCell::new(Asked::default()); }

/// Whether the desktop reads `missing` icons in the background.
pub(crate) fn many(missing: usize) -> bool { missing > FEW }

/// Whether the icon of this row is being read, in any size.
pub(crate) fn asked(name: &str) -> bool {
    ASKED.with_borrow_mut(|a| { a.begin(wm::LISTING.current()); a.sizes.contains_key(name) })
}

/// The icon the row had in the listing before this one, or -1.
pub(crate) fn before(name: &str) -> i32 { ASKED.with_borrow(|a| a.last.get(name).copied().unwrap_or(-1)) }

pub(crate) fn remember(name: &str, icon: i32) {
    ASKED.with_borrow_mut(|a| if a.last.get(name) != Some(&icon) { a.last.insert(name.to_string(), icon); });
}

/// Asks for the icon of a row in the size `px`, once. False: nobody can read it, the caller does.
pub(crate) unsafe fn ask(list: HWND, dir: &Path, name: &str, is_dir: bool, px: i32) -> bool {
    let main = GetAncestor(list, GA_ROOT) as isize;
    if main == 0 || !reading() { return false; }
    let era = wm::LISTING.current();
    let new = ASKED.with_borrow_mut(|a| { a.begin(era); a.sizes.insert(name.to_string(), px) != Some(px) });
    if new {
        WORK.0.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job { era, main, dir: dir.to_path_buf(), name: name.to_string(), is_dir, px });
        WORK.1.notify_one();
    }
    true
}

impl Asked {
    /// The rows were replaced: what was asked for the old ones does not come any more.
    fn begin(&mut self, era: u32) {
        if self.era != era { self.era = era; self.sizes.clear(); }
    }

    fn came(&mut self, f: &Found) {
        self.last.insert(f.name.clone(), f.idx);
        if f.pixels.is_some() && self.sizes.get(&f.name) == Some(&f.px) { self.sizes.remove(&f.name); }
    }
}

fn reading() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| (0..READERS).filter(|_| std::thread::Builder::new().spawn(|| unsafe { read() }).is_ok()).count() > 0)
}

unsafe fn read() {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    loop {
        let job = {
            let mut q = WORK.0.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                match q.pop_front() { Some(j) => break j, None => q = WORK.1.wait(q).unwrap_or_else(|e| e.into_inner()) }
            }
        };
        let Job { era, main, dir, name, is_dir, px } = job;
        if !wm::LISTING.is_live(era) { continue; }
        let idx = number_of(&dir.join(&name), is_dir);
        let pixels = desk_icons::icon_pixels(idx, px);
        let tell = {
            let mut d = DONE.lock().unwrap_or_else(|e| e.into_inner());
            d.0.push(Found { era, dir, name, is_dir, px, idx, pixels });
            !std::mem::replace(&mut d.1, true)
        };
        if tell { wm::wake_or_retry(main, wm::WM_DESK_ICONS, waiting, |_| DONE.lock().unwrap_or_else(|e| e.into_inner()).1 = false); }
    }
}

/// The icon's number in the system's list. While a process makes that list, at its first icon, the shell answers -1 to
/// the other threads: the first one is read alone, and a -1 is asked again. The row would stay without an icon.
fn number_of(path: &PathBuf, is_dir: bool) -> i32 {
    static LIST: OnceLock<i32> = OnceLock::new();
    LIST.get_or_init(|| crate::general_icon("x.txt", false));
    for pause in [20, 100, 300] {
        let idx = icon_of(path, is_dir);
        if idx >= 0 { return idx; }
        std::thread::sleep(std::time::Duration::from_millis(pause));
    }
    icon_of(path, is_dir)
}

fn waiting() -> bool { !DONE.lock().unwrap_or_else(|e| e.into_inner()).0.is_empty() }

fn place(st: &mut State, f: &Found) {
    if st.dir != f.dir { return; }
    if let Some(r) = st.rows.iter_mut().find(|r| r.name == f.name && r.dir == f.is_dir && r.icon < 0) { r.icon = f.idx; }
}

/// `WM_DESK_ICONS`: takes over all that is ready, and draws the desktop once for it.
pub(crate) unsafe fn arrived() {
    let found = { let mut d = DONE.lock().unwrap_or_else(|e| e.into_inner()); d.1 = false; std::mem::take(&mut d.0) };
    let mut news = false;
    for mut f in found.into_iter().filter(|f| wm::LISTING.is_live(f.era)) {
        ASKED.with_borrow_mut(|a| { a.begin(f.era); a.came(&f); });
        ST.with_borrow_mut(|st| place(st, &f));
        if let Some(px) = f.pixels.take() { desk_icons::keep(f.idx, f.px, px); }
        news = true;
    }
    let list = ST.with_borrow(|st| st.list);
    if news && !list.is_null() { desk_alpha::request_render(list); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, px: i32, pixels: bool) -> Found {
        Found { era: 1, dir: r"C:\Desktop".into(), name: name.into(), is_dir: false, px, idx: 7, pixels: pixels.then(|| Box::from([0u32; 4])) }
    }

    #[test]
    fn a_row_is_free_again_once_its_icon_came_in_the_size_asked_last() {
        let mut a = Asked { era: 1, ..Default::default() };
        a.sizes = [("a.lnk".into(), 72), ("b.lnk".into(), 48)].into();
        a.came(&found("a.lnk", 48, true)); // the size before the desktop's icons were made bigger
        assert_eq!(a.sizes.get("a.lnk"), Some(&72));
        a.came(&found("a.lnk", 72, true));
        assert!(!a.sizes.contains_key("a.lnk"));
        a.came(&found("b.lnk", 48, false)); // cannot be drawn: not asked again and again
        assert!(a.sizes.contains_key("b.lnk"));
        a.begin(2);
        assert!(a.sizes.is_empty() && a.last["a.lnk"] == 7, "a new listing asks again and shows the old icon meanwhile");
    }

    unsafe fn gdiplus() {
        let input = windows_sys::Win32::Graphics::GdiPlus::GdiplusStartupInput { GdiplusVersion: 1, ..std::mem::zeroed() };
        let mut token = 0;
        windows_sys::Win32::Graphics::GdiPlus::GdiplusStartup(&mut token, &input, std::ptr::null_mut());
    }

    /// From the question to the picture: the readers fill the rows and the icon cache of the desktop's thread.
    #[test]
    fn the_readers_bring_icons_to_the_rows() {
        let _lock = wm::LISTING_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, DispatchMessageW, PM_REMOVE, PeekMessageW, WS_POPUP};
            gdiplus();
            wm::LISTING.bump();
            let dir = PathBuf::from(std::env::var_os("windir").unwrap()).join("System32");
            let names = ["notepad.exe", "cmd.exe", "taskmgr.exe", "x.txt"];
            let prev = ST.replace(crate::sample_state(&dir.to_string_lossy(), &names).into_inner());
            let none = std::ptr::null_mut();
            let hwnd = CreateWindowExW(0, crate::w("STATIC").as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 10, 10, none, none, none, std::ptr::null());
            let from = std::time::Instant::now();
            let blank = || ST.with_borrow(|st| st.rows.iter().any(|r| r.icon < 0 || desk_icons::get_cached(r.icon, 72).is_null()));
            // asked again each time, as the drawing does: another test may put a new listing in between
            let mut m = std::mem::zeroed();
            while blank() && from.elapsed().as_secs() < 20 {
                while PeekMessageW(&mut m, none, 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); } // as the desktop's thread does
                for n in names { assert!(ask(hwnd, &dir, n, false, 72)); }
                arrived();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let icons = ST.with_borrow(|st| st.rows.iter().map(|r| r.icon).collect::<Vec<_>>());
            for (n, &i) in names.iter().zip(&icons) {
                assert!(i >= 0 && before(n) >= 0 && !desk_icons::get_cached(i, 72).is_null(), "{n}: {i}");
                // the picture of this very file: its number may be another one when it is read twice at once
                assert!(desk_icons::icon_pixels(i, 72) == desk_icons::icon_pixels(icon_of(&dir.join(n), false), 72), "{n}");
            }
            desk_icons::clear_cache(32);
            ST.set(prev);
            DestroyWindow(hwnd);
        }
    }

    /// What the desktop's thread waited for before: `cargo test -p rust-explorer desktop_icon_costs -- --ignored --nocapture`
    #[test]
    #[ignore = "measures this PC"]
    fn desktop_icon_costs() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            gdiplus();
            let from = std::time::Instant::now();
            let files: Vec<PathBuf> = ["USERPROFILE", "PUBLIC"].iter().filter_map(std::env::var_os)
                .flat_map(|d| std::fs::read_dir(PathBuf::from(d).join("Desktop")).into_iter().flatten().flatten().map(|e| e.path())).collect();
            let icons: Vec<i32> = files.iter().map(|p| icon_of(p, p.is_dir())).collect();
            let found = from.elapsed();
            let made: Vec<_> = icons.iter().map(|&i| (i, desk_icons::icon_pixels(i, 72))).collect();
            let all = from.elapsed();
            let t = std::time::Instant::now();
            for (i, px) in made { if let Some(px) = px { desk_icons::keep(i, 72, px); } }
            eprintln!("{} items: found {found:.1?}, drawn {all:.1?}; the desktop's thread now {:.1?}", files.len(), t.elapsed());
        }
    }

    #[test]
    fn an_icon_goes_to_its_row_wherever_that_is_now() {
        let mut st = crate::sample_state(r"C:\Desktop", &["new.txt", "a.lnk"]).into_inner();
        place(&mut st, &found("a.lnk", 48, true));
        assert_eq!((st.rows[0].icon, st.rows[1].icon), (-1, 7));
        place(&mut st, &Found { idx: 9, ..found("a.lnk", 48, true) });
        assert_eq!(st.rows[1].icon, 7, "one that is known stays");
        st.dir = r"C:\Other".into();
        place(&mut st, &found("new.txt", 48, true));
        assert_eq!(st.rows[0].icon, -1);
    }
}
