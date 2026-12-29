//! Screen readers (Narrator, NVDA) in windows that draw everything themselves: UI Automation asks a window what stands in it,
//! and without an answer such a window is one silent rectangle. A program lists its items (`Source`) and calls `message` first
//! in its window procedure; the COM side is in `provider.rs`.
//!
//! Nothing is built until something asks (WM_GETOBJECT), so without a screen reader this costs one comparison a message.

mod provider;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, RegisterWindowMessageW, WM_GETOBJECT, WM_NCDESTROY};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    /// Does something when pressed.
    Button,
    /// Is on or off (`State::On`).
    Switch,
    /// Shows a value and offers others when pressed.
    Choice,
    /// `State::Level`, settable.
    Slider,
    /// `State::Level`, only shown.
    Meter,
    /// A line of a list, a page of a side list (`State::Selected`).
    Line,
    /// One of several views (`State::Selected`).
    Tab,
    Heading,
    Text,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    None,
    On(bool),
    Selected(bool),
    /// 0..=1
    Level(f64),
}

/// One thing on screen, as a screen reader tells it.
#[derive(Clone)]
pub struct Item {
    /// Stays the same while the item is the same; what `Source::act` gets.
    pub id: i32,
    pub role: Role,
    pub name: String,
    /// What it is set to ("1920 × 1080"); empty when there is nothing to say.
    pub value: String,
    /// The explanation under the name.
    pub help: String,
    /// Client px; may lie outside the window when scrolled away.
    pub rect: RECT,
    pub state: State,
    pub focused: bool,
}

impl Item {
    pub fn new(id: i32, role: Role, name: impl Into<String>, rect: RECT) -> Self {
        Item { id, role, name: name.into(), value: String::new(), help: String::new(), rect, state: State::None, focused: false }
    }
    pub fn value(mut self, v: impl Into<String>) -> Self { self.value = v.into(); self }
    pub fn help(mut self, v: impl Into<String>) -> Self { self.help = v.into(); self }
    pub fn state(mut self, s: State) -> Self { self.state = s; self }
    pub fn focused(mut self, on: bool) -> Self { self.focused = on; self }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Press,
    Focus,
    /// 0..=1
    Level(f64),
}

/// What a window tells about itself. Both run on the window's own thread.
#[derive(Clone, Copy)]
pub struct Source {
    /// The items in reading order; None while the state is in use (the last answer stands).
    pub items: fn(HWND) -> Option<Vec<Item>>,
    /// Asked for by the reader. Comes as a posted message, so it may open a menu or a dialog.
    pub act: unsafe fn(HWND, i32, Act),
}

struct Known {
    source: Source,
    items: Rc<Vec<Item>>,
    read: Option<Instant>,
}

thread_local! { static KNOWN: RefCell<HashMap<isize, Known>> = RefCell::new(HashMap::new()); }

/// A reader walks item by item, one call each: this long the same list serves them all.
const FRESH: Duration = Duration::from_millis(120);

fn msg() -> u32 {
    static M: OnceLock<u32> = OnceLock::new();
    *M.get_or_init(|| unsafe { RegisterWindowMessageW("WinRustAccessible\0".encode_utf16().collect::<Vec<u16>>().as_ptr()) })
}

/// What a posted message carries: the kind in the low byte, a level in 1/10000 above it.
fn pack(act: Act) -> LPARAM {
    match act {
        Act::Press => 1,
        Act::Focus => 2,
        Act::Level(v) => 3 | (((v.clamp(0.0, 1.0) * 10_000.0).round() as LPARAM) << 8),
    }
}

fn unpack(lp: LPARAM) -> Option<Act> {
    match lp & 0xFF {
        1 => Some(Act::Press),
        2 => Some(Act::Focus),
        3 => Some(Act::Level(((lp >> 8) as f64 / 10_000.0).clamp(0.0, 1.0))),
        _ => None,
    }
}
const FOCUS_MOVED: LPARAM = 10;
const CHANGED: LPARAM = 11;

fn post(hwnd: isize, id: i32, lp: LPARAM) {
    unsafe { PostMessageW(hwnd as HWND, msg(), id as u32 as WPARAM, lp) };
}

/// To be called first in the window procedure; Some: the message is answered.
///
/// # Safety
/// `hwnd` is the window whose procedure runs, with the message as Windows gave it.
pub unsafe fn message(hwnd: HWND, m: u32, wp: WPARAM, lp: LPARAM, source: &Source) -> Option<LRESULT> {
    if m == WM_GETOBJECT {
        return unsafe { provider::answer(hwnd, wp, lp, source) };
    }
    if m == WM_NCDESTROY {
        if KNOWN.with_borrow_mut(|k| k.remove(&(hwnd as isize))).is_some() { provider::gone(hwnd) }
        return None;
    }
    if m < 0xC000 || m != msg() { return None; }
    let id = wp as u32 as i32;
    match lp {
        FOCUS_MOVED => { forget(hwnd as isize); provider::raise_focus(hwnd, id) }
        CHANGED => { forget(hwnd as isize); provider::raise_changed(hwnd) }
        _ => if let Some(act) = unpack(lp) && items(hwnd as isize).iter().any(|i| i.id == id) {
            unsafe { (source.act)(hwnd, id, act) };
            forget(hwnd as isize);
        }
    }
    Some(0)
}

/// The keyboard went to item `id`: the reader says it. Costs nothing when nothing listens.
pub fn focus_moved(hwnd: HWND, id: i32) {
    if asked(hwnd) { post(hwnd as isize, id, FOCUS_MOVED) }
}

/// Other items are on screen now (a page was opened).
pub fn changed(hwnd: HWND) {
    if asked(hwnd) { post(hwnd as isize, 0, CHANGED) }
}

/// Whether a reader has ever asked about the window.
fn asked(hwnd: HWND) -> bool { KNOWN.with_borrow(|k| k.contains_key(&(hwnd as isize))) }

fn forget(hwnd: isize) {
    KNOWN.with_borrow_mut(|k| if let Some(x) = k.get_mut(&hwnd) { x.read = None });
}

fn meet(hwnd: isize, source: &Source) {
    KNOWN.with_borrow_mut(|k| { k.entry(hwnd).or_insert_with(|| Known { source: *source, items: Rc::default(), read: None }); });
}

/// The items of the window. The program is asked outside the borrow: reading a row may run its window procedure.
fn items(hwnd: isize) -> Rc<Vec<Item>> {
    let (source, old, fresh) = match KNOWN.with_borrow(|k| k.get(&hwnd).map(|x| (x.source, x.items.clone(), x.read.is_some_and(|t| t.elapsed() < FRESH)))) {
        Some(x) => x,
        None => return Rc::default(), // closed, or a call on another thread
    };
    if fresh { return old; }
    let Some(new) = (source.items)(hwnd as HWND) else { return old };
    let new = Rc::new(new);
    KNOWN.with_borrow_mut(|k| if let Some(x) = k.get_mut(&hwnd) { (x.items, x.read) = (new.clone(), Some(Instant::now())) });
    new
}

/// The neighbour of item `id`; None at the ends.
fn beside(list: &[Item], id: i32, back: bool) -> Option<i32> {
    let i = list.iter().position(|x| x.id == id)?;
    let i = if back { i.checked_sub(1)? } else { i + 1 };
    list.get(i).map(|x| x.id)
}

/// The item under a client point: the last one drawn there.
fn under(list: &[Item], p: POINT) -> Option<i32> {
    list.iter().rev().find(|i| p.x >= i.rect.left && p.x < i.rect.right && p.y >= i.rect.top && p.y < i.rect.bottom).map(|i| i.id)
}

/// Whether nothing of `r` can be seen in a client area of this size.
fn off_screen(r: &RECT, w: i32, h: i32) -> bool {
    r.right <= 0 || r.bottom <= 0 || r.left >= w || r.top >= h || r.right <= r.left || r.bottom <= r.top
}
