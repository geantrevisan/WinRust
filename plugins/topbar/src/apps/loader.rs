//! App icons loaded away from the bar's thread. The shell takes 5 to 400 ms for one (a Store app also lists the Apps folder),
//! and the bar can neither draw nor answer meanwhile: it used to come up seconds late and stop whenever an app opened.
//!
//! `start` turns it on for the running bar. The previews, the tests and other threads have no messages to wait for and load
//! at once, as before. An icon not known yet is the last run's (`icon_store`) or a stand-in; `ICONS_READY` brings the real one.

use super::*;
use super::icon_store::{self, Picture};
use std::{collections::VecDeque, sync::{Condvar, Mutex}};

pub(crate) const ICONS_READY: u32 = WM_APP + 96;
const WORKERS: usize = 3;
const MAX_TRIES: u8 = 3;

type Load = Box<dyn FnOnce() -> HICON + Send>;

/// `slot`: 0 for the main bar's icons, else the scale of `second::ICONS` they belong to.
struct Job { generation: u64, slot: i32, key: String, px: i32, dock: bool, load: Load }
struct Done { generation: u64, slot: i32, key: String, icon: isize, picture: Option<Picture> }

static JOBS: Mutex<VecDeque<Job>> = Mutex::new(VecDeque::new());
static WAKE: Condvar = Condvar::new();
static DONE: Mutex<Vec<Done>> = Mutex::new(Vec::new());

/// How far one icon is: asked for and not here yet, or how often the shell had none.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ask { Waiting(u8), Here, Missing(u8) }

/// Whether to ask the shell (again): a new icon, or one that failed fewer than `MAX_TRIES` times (the shell is slow at sign-in).
fn next(now: Option<Ask>) -> Option<Ask> {
    match now {
        None => Some(Ask::Waiting(0)),
        Some(Ask::Missing(n)) if n < MAX_TRIES => Some(Ask::Waiting(n)),
        _ => None,
    }
}

fn answered(now: Option<Ask>, found: bool) -> Ask {
    let tries = match now { Some(Ask::Waiting(n) | Ask::Missing(n)) => n, _ => 0 };
    if found { Ask::Here } else { Ask::Missing(tries + 1) }
}

thread_local! {
    static LIVE: Cell<bool> = const { Cell::new(false) };
    static SLOT: Cell<i32> = const { Cell::new(0) };
    static WANT: Cell<Option<(i32, bool)>> = const { Cell::new(None) }; // a worker: the size and the look of the bar that asked
    static ASKED: RefCell<HashMap<(i32, String), Ask>> = RefCell::new(HashMap::new());
    static STORE: RefCell<HashMap<String, Picture>> = RefCell::new(HashMap::new()); // the main bar's icons as pictures
    static GENERATION: Cell<u64> = const { Cell::new(0) }; // icons asked for before a new size do not count
    static UNSAVED: Cell<bool> = const { Cell::new(false) };
    static LOG: Cell<bool> = const { Cell::new(false) };
}

/// The size (px) and whether for an Oxid dock, on a worker's thread: it draws no bar to ask.
pub(super) fn wanted() -> Option<(i32, bool)> { WANT.get() }

pub(crate) fn live() -> bool { LIVE.get() }

/// From here on this thread, the bar's, gets its icons from the workers.
pub(crate) fn start() {
    start_from(icon_store::file());
}

pub(crate) fn start_from(file: Option<PathBuf>) {
    if LIVE.replace(true) { return; }
    STORE.set(file.map(|f| icon_store::read(&f)).unwrap_or_default());
    // without a worker no icon would ever come
    if (0..WORKERS).filter(|_| shared::spawn(work)).count() == 0 { LIVE.set(false); }
}

fn work() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        loop {
            let first = {
                let mut jobs = JOBS.lock().unwrap();
                loop {
                    if let Some(j) = jobs.pop_front() { break j; }
                    jobs = WAKE.wait(jobs).unwrap();
                }
            };
            // the Store apps of one run of icons share a listing of the Apps folder
            super::icons::one_pass(|| {
                let mut job = Some(first);
                while let Some(j) = job {
                    finish(j);
                    job = JOBS.lock().unwrap().pop_front();
                }
            });
        }
    }
}

unsafe fn finish(j: Job) {
    WANT.set(Some((j.px, j.dock)));
    let icon = (j.load)();
    let picture = if j.slot == 0 { Picture::of(icon) } else { None };
    let first = {
        let mut done = DONE.lock().unwrap();
        done.push(Done { generation: j.generation, slot: j.slot, key: j.key, icon: icon as isize, picture });
        done.len() == 1
    };
    // one message for all that wait; before the bar has its window `run` looks by itself
    let bar = BAR.load(Relaxed);
    if first && bar != 0 { PostMessageW(bar as HWND, ICONS_READY, 0, 0); }
}

fn ask(slot: i32, key: &str, load: impl FnOnce() -> HICON + Send + 'static) {
    let due = ASKED.with_borrow_mut(|a| {
        let at = (slot, key.to_string());
        next(a.get(&at).copied()).map(|n| a.insert(at, n)).is_some()
    });
    if due {
        let job = Job { generation: GENERATION.get(), slot, key: key.to_string(), px: icon_px(), dock: mac_dock(), load: Box::new(load) };
        JOBS.lock().unwrap().push_back(job);
        WAKE.notify_one();
    }
}

/// The last run's picture of `key` as an icon of its own.
unsafe fn stored(key: &str) -> Option<HICON> {
    STORE.with_borrow(|s| s.get(key).map(|p| p.icon())).filter(|ic| !ic.is_null())
}

/// The icon `key` of `EXE_ICONS`: null when the shell has none, None while it is loaded for the first time.
pub(super) unsafe fn icon(key: &str, load: impl FnOnce() -> HICON + Send + 'static) -> Option<HICON> {
    let slot = SLOT.get();
    let mut have = EXE_ICONS.with_borrow(|m| m.get(key).copied());
    if have.is_none() && slot == 0 {
        have = stored(key);
        if let Some(ic) = have { EXE_ICONS.with_borrow_mut(|m| m.insert(key.to_string(), ic)); }
    }
    ask(slot, key, load);
    have
}

fn pin_name(lnk: &[u16], target: &str) -> String { format!("pin:{}|{target}", wstr_of(lnk)) }

/// What the icon of a pin is loaded from: a file manager that replaces Explorer has its program's, not the old shortcut's.
fn pin_source(p: &Pin) -> (Vec<u16>, String) {
    (if p.file_manager { wide(&p.target) } else { p.lnk.clone() }, p.target.clone())
}

fn ask_pin((lnk, target): (Vec<u16>, String)) {
    ask(0, &pin_name(&lnk, &target), move || unsafe { lnk_icon(&lnk, &target) });
}

/// The icon of a pin, which owns it; null until it is loaded.
pub(crate) unsafe fn pin_icon(lnk: &[u16], target: &str) -> HICON {
    if !live() { return lnk_icon(lnk, target); }
    let key = pin_name(lnk, target);
    let have = stored(&key).unwrap_or(null_mut());
    // the pins are read again: so are their icons
    ASKED.with_borrow_mut(|a| { let at = (0, key); if !matches!(a.get(&at), Some(Ask::Waiting(_))) { a.remove(&at); } });
    ask_pin((lnk.to_vec(), target.to_string()));
    have
}

/// Runs `f`, which looks for icons, for a bar of another scale (`second::ICONS`).
pub(crate) unsafe fn at_slot<R>(slot: i32, f: impl FnOnce() -> R) -> R {
    let was = SLOT.replace(slot);
    let out = f();
    SLOT.set(was);
    out
}

/// The icon `key` of another scale for a pin, None while it is loaded.
pub(crate) unsafe fn slot_pin_icon(key: String, lnk: Vec<u16>, target: String) -> Option<HICON> {
    icon(&key, move || lnk_icon(&lnk, &target))
}

/// The icons of the other scales are gone (`second::clear_icons`): they are asked for again when a bar draws them.
pub(crate) fn forget_slots() {
    ASKED.with_borrow_mut(|a| a.retain(|k, _| k.0 == 0));
}

/// Every icon is asked for again, at a new size or look. Those shown stay until the new ones are here.
pub(super) unsafe fn renew() {
    GENERATION.set(GENERATION.get() + 1);
    JOBS.lock().unwrap().clear();
    ASKED.with_borrow_mut(|a| a.clear());
    PINS.with_borrow(|p| p.iter().map(pin_source).for_each(ask_pin));
}

/// Puts the new icon on its pins, each its own copy. The icons they had go to `old`.
unsafe fn give_pins(key: &str, icon: HICON, same: bool, old: &mut Vec<HICON>) -> bool {
    let mut left = Some(icon);
    let mut news = false;
    PINS.with_borrow_mut(|pins| for p in pins.iter_mut().filter(|p| { let (lnk, target) = pin_source(p); pin_name(&lnk, &target) == key }) {
        if same && !p.icon.is_null() { continue; }
        let ic = left.take().unwrap_or_else(|| CopyIcon(icon));
        old.push(std::mem::replace(&mut p.icon, ic));
        news = true;
    });
    old.extend(left);
    news
}

/// Takes one loaded icon in; true when a bar shows another picture now.
unsafe fn take(d: Done, old: &mut Vec<HICON>) -> bool {
    let icon = d.icon as HICON;
    if d.generation != GENERATION.get() {
        old.push(icon);
        return false;
    }
    ASKED.with_borrow_mut(|a| { let at = (d.slot, d.key.clone()); let n = answered(a.get(&at).copied(), !icon.is_null()); a.insert(at, n); });
    if d.slot != 0 {
        old.extend(second::take_icon(d.slot, d.key, icon));
        return true;
    }
    let pin = d.key.starts_with("pin:");
    if icon.is_null() {
        // the shell had none: the last run's icon stays, and without one the next guess of `win_icon` is due
        return !pin && EXE_ICONS.with_borrow_mut(|m| {
            let std::collections::hash_map::Entry::Vacant(e) = m.entry(d.key) else { return false };
            e.insert(null_mut());
            true
        });
    }
    let same = d.picture.is_some() && STORE.with_borrow(|s| s.get(&d.key) == d.picture.as_ref());
    if !same {
        UNSAVED.set(true);
        STORE.with_borrow_mut(|s| match d.picture { Some(p) => { s.insert(d.key.clone(), p); } None => { s.remove(&d.key); } });
    }
    if pin { return give_pins(&d.key, icon, same, old); }
    EXE_ICONS.with_borrow_mut(|m| match m.get(&d.key).copied() {
        Some(shown) if same && !shown.is_null() => { old.push(icon); false }
        shown => { m.insert(d.key, icon); old.extend(shown); true }
    })
}

/// The loaded icons go on the bars. For `ICONS_READY`, and once a second for one that found no window to go to.
pub(crate) unsafe fn arrived() {
    let ready = std::mem::take(&mut *DONE.lock().unwrap());
    if ready.is_empty() { return; }
    let mut old = Vec::new();
    let mut news = false;
    for d in ready { news |= take(d, &mut old); }
    if news {
        META.with_borrow_mut(|m| m.clear());
        second::forget_crisp();
        mac::forget_icons();
        icon_contrast::clear_cache();
        refresh_buttons(); // no button holds an old icon after this
        let bar = BAR.load(Relaxed) as HWND;
        if !bar.is_null() { InvalidateRect(bar, null(), 0); }
        second::invalidate();
    }
    for ic in old { if !ic.is_null() { DestroyIcon(ic); } }
}

/// The list of pins (`pins::log`) says which have no icon: it is written once they are loaded.
pub(crate) fn log_later() { LOG.set(true); }

/// Once a second: writes the pictures for the next start once nothing is being loaded.
pub(crate) unsafe fn tick() {
    if !live() { return; }
    arrived();
    PINS.with_borrow(|p| p.iter().filter(|p| p.icon.is_null()).map(pin_source).for_each(ask_pin)); // the shell may have it by now
    if !(UNSAVED.get() || LOG.get()) || ASKED.with_borrow(|a| a.values().any(|a| matches!(a, Ask::Waiting(_)))) { return; }
    if LOG.replace(false) { pins::log(); }
    if !UNSAVED.replace(false) { return; }
    let Some(file) = icon_store::file() else { return };
    let icons = STORE.with_borrow(|s| s.clone());
    let used: std::collections::HashSet<String> = ASKED.with_borrow(|a| a.keys().filter(|k| k.0 == 0).map(|k| k.1.clone()).collect());
    shared::spawn(move || { icon_store::write(&file, &icons, |k| used.contains(k)); });
}

/// Whether nothing is being loaded, for the measuring test.
#[cfg(test)]
pub(crate) fn idle() -> bool { !ASKED.with_borrow(|a| a.values().any(|a| matches!(a, Ask::Waiting(_)))) }

#[cfg(test)]
pub(crate) fn save_to(file: &std::path::Path) { STORE.with_borrow(|s| icon_store::write(file, s, |_| true)); }

#[cfg(test)]
#[path = "loader_tests.rs"]
mod tests;
