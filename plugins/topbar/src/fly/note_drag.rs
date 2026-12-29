//! A notification under the calendar dragged sideways with the left button goes, as its card does (`notify_ui/swipe.rs`). A press
//! on one therefore acts when the button comes up: until then it may be a drag.

use super::*;
use crate::notify_ui::swipe::Swipe;
use std::time::Instant;

thread_local! {
    static SWIPE: RefCell<Swipe> = RefCell::default();
    static PRESSED: Cell<Option<Act>> = const { Cell::new(None) };
}

fn width() -> f32 { sc(CAL_W - 28) as f32 }
fn scale() -> f32 { sc(100) as f32 / 100.0 }
fn note_of(a: Act) -> Option<u32> { if let Act::Note(id) | Act::NoteOpen(id) = a { Some(id) } else { None } }

/// How far a drag starts: a hand shakes on the close button.
fn start(a: Act) -> f32 { if matches!(a, Act::Note(_)) { 14.0 * scale() } else { 6.0 * scale() } }

/// The button went down on `a`. True when that is a notification, which waits for the button to come up.
pub(super) unsafe fn press(hw: HWND, a: Act, x: i32) -> bool {
    let Some(id) = note_of(a) else { return false };
    if SWIPE.with_borrow_mut(|s| { s.press(id as u64, x, start(a), Instant::now()); s.holding() }) {
        PRESSED.set(Some(a));
        SetCapture(hw);
    }
    true
}

/// The pointer moved. True while a notification is held: nothing else is under the pointer then.
pub(super) unsafe fn moved(hw: HWND, x: i32, y: i32, down: bool) -> bool {
    if !SWIPE.with_borrow(Swipe::holding) { return false; }
    if !down { return release(hw, x, y); } // the button came up unseen
    if SWIPE.with_borrow_mut(|s| s.drag(x, Instant::now())) { InvalidateRect(hw, null(), 0); }
    true
}

/// The button came up. True when it held a notification.
pub(super) unsafe fn release(hw: HWND, x: i32, y: i32) -> bool {
    let Some(pressed) = PRESSED.take() else { return false };
    let reduced = !winrust_common::motion::enabled();
    let end = SWIPE.with_borrow_mut(|s| s.release(x, width(), scale(), Instant::now(), reduced));
    ReleaseCapture();
    match end {
        // it leaves Windows' list at once, and the picture of the panel when it is out of sight
        Some((id, true)) => { crate::notif::dismiss(id as u32); step(hw); }
        Some(_) => {}
        None => if let Some((rc, a)) = act_at(Kind::Cal, x, y).filter(|h| h.1 == pressed) {
            run_act(a, rc, x);
            if FLY.get() == Some(Kind::Cal) && refresh_calendar() { hover_calendar(hw); }
        },
    }
    if FLY.get().is_some() { InvalidateRect(hw, null(), 0); }
    true
}

/// The pointer was taken away: the notification goes back to its place.
pub(super) fn cancel() {
    PRESSED.set(None);
    SWIPE.with_borrow_mut(|s| s.cancel(Instant::now()));
}

/// Between two frames: a notification that is out of sight leaves the panel.
pub(super) unsafe fn step(hw: HWND) {
    let now = Instant::now();
    if SWIPE.with_borrow_mut(|s| { let gone = s.drop_gone(width(), now); s.tidy(now, |_| true); gone }) && refresh_calendar() { hover_calendar(hw); }
}

/// How far a notification is from its place, and how much of it still shows (1 = all). None: it is in its place.
pub(super) fn offset(id: u32) -> Option<(i32, f32)> {
    SWIPE.with_borrow(|s| {
        let dx = s.offset(id as u64, Instant::now());
        (dx != 0.0).then(|| (dx.round() as i32, 1.0 - (dx / width()).powi(2).min(1.0)))
    })
}

/// One of them moves by itself: the panel needs another frame.
pub(super) fn moving() -> bool { SWIPE.with_borrow(|s| s.any() && !s.holding()) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notif::{LIST, Note};
    use std::time::Duration;

    const FIRST: u32 = 0xFFFF_FF00; // no notification of Windows has these: nothing real can be closed here

    unsafe fn pump(ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if !(WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m.message) && m.message != 0x02A3 { DispatchMessageW(&m); } // not the user's own mouse
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    }

    /// Opens the calendar with made-up notifications and drags them with messages of the mouse. Run alone with `--ignored`.
    #[test]
    #[ignore]
    fn notifications_under_the_calendar_go_when_dragged() {
        unsafe {
            crate::SCALE.set(1.0);
            PREVIEW.store(true, Relaxed); // it stays open without the focus
            init(GetModuleHandleW(null()));
            toggle(Kind::Cal);
            let hw = FH.get();
            assert!(!hw.is_null());
            pump(1500); // what is really there has been read: the made-up ones take its place
            let fake = || {
                *LIST.lock().unwrap() = Some((0..3).map(|i| Note { id: FIRST + i, aumid: "test".into(), app: format!("Programa {i}"), text: "Uma mensagem de teste".into() }).collect());
                refresh_calendar();
            };
            let at = |a: Act| hits().into_iter().find(|h| h.1 == a).map(|h| h.0);
            let send = |msg: u32, down: bool, x: i32, y: i32| { SendMessageW(hw, msg, down as usize, (x & 0xFFFF | (y & 0xFFFF) << 16) as isize); };
            let known = |id: u32| LIST.lock().unwrap().as_ref().is_some_and(|l| l.iter().any(|n| n.id == id));

            fake();
            pump(60);
            let rc = at(Act::NoteOpen(FIRST + 1)).expect("a row");
            let (x, y) = (rc.left + 60, (rc.top + rc.bottom) / 2);
            send(WM_LBUTTONDOWN, true, x, y);
            assert!(READING.get().is_none(), "a press alone opens nothing");
            for i in 1..=5 { pump(16); send(WM_MOUSEMOVE, true, x + 24 * i, y); }
            pump(30);
            assert!(offset(FIRST + 1).is_some_and(|o| o.0 == 120));
            send(WM_LBUTTONUP, false, x + 130, y);
            assert!(!known(FIRST + 1), "it left the list");
            pump(500);
            assert!(at(Act::NoteOpen(FIRST + 1)).is_none() && !moving() && offset(FIRST + 1).is_none());

            // a short slow move brings it back, and is no click
            fake();
            let rc = at(Act::NoteOpen(FIRST)).expect("a row");
            let (x, y) = (rc.left + 60, (rc.top + rc.bottom) / 2);
            send(WM_LBUTTONDOWN, true, x, y);
            send(WM_MOUSEMOVE, true, x + 40, y);
            pump(200);
            send(WM_LBUTTONUP, false, x + 40, y);
            assert!(known(FIRST) && READING.get().is_none());
            pump(400);
            fake();
            // the close button, with a hand that shakes
            let rc = at(Act::Note(FIRST)).expect("its button");
            send(WM_LBUTTONDOWN, true, rc.left + 8, rc.top + 8);
            send(WM_MOUSEMOVE, true, rc.left + 17, rc.top + 10);
            send(WM_LBUTTONUP, false, rc.left + 17, rc.top + 10);
            assert!(!known(FIRST));
            close_now();
            pump(300);
        }
    }
}
