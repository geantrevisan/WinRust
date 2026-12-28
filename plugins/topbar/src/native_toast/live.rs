//! The notifications whose buttons and reply field our card shows. Windows still holds them, in the banner made see-through:
//! a click on the card presses the button there, and what is written goes into the field there, so the app gets the answer as
//! if it had come from Windows. While such a banner is up this file reads it again and again and tells the card what changed.

use super::*;
use crate::notify_ui::model::{Ask, Picture};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Act { Press(u8), Write, Send, Close }

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Change {
    Is(Ask),
    /// The banner came after the card; with the text it is about.
    Late(Ask, String),
    Gone, Done, Failed }

struct Live { title: String, body: String, ask: Ask, misses: u8, late: bool }

static LIVE: Mutex<Vec<Live>> = Mutex::new(Vec::new());
static PICTURES: Mutex<Vec<(String, String, Picture)>> = Mutex::new(Vec::new());
static CHANGES: Mutex<Vec<(u64, String, Change)>> = Mutex::new(Vec::new());
static RUNNING: AtomicBool = AtomicBool::new(false);
static BEFORE: AtomicIsize = AtomicIsize::new(0); // the window in front when the user went to write

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

fn tell(id: u64, title: &str, change: Change) {
    lock(&CHANGES).push((id, title.to_string(), change));
    unsafe { PostMessageW(BAR.load(Relaxed) as HWND, TOAST, 0, 0) };
}

/// What happened since the last call, for the cards: whose question, and its title.
pub(crate) fn changes() -> Vec<(u64, String, Change)> { std::mem::take(&mut lock(&CHANGES)) }

/// The question and the picture of a notification whose card is being made.
pub(crate) fn of(title: &str, body: &str) -> (Option<Ask>, Option<Picture>) {
    let ask = lock(&LIVE).iter().find(|l| rules::same_note((&l.title, &l.body), (title, body))).map(|l| l.ask.clone());
    let mut pictures = lock(&PICTURES);
    let at = pictures.iter().position(|p| rules::same_note((&p.0, &p.1), (title, body)));
    (ask, at.map(|i| pictures.remove(i).2))
}

pub(super) fn keep_picture(title: &str, body: &str, picture: Picture) {
    let mut all = lock(&PICTURES);
    if all.len() >= 16 { all.remove(0); }
    all.push((title.to_string(), body.to_string(), picture));
}

/// Takes over the questions of `toasts` for the cards of `wanted`; `late` when those cards are up already.
pub(super) unsafe fn add(toasts: &[read::Toast], wanted: &[(String, String)], late: bool) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    for (title, body) in wanted {
        let Some(toast) = toasts.iter().find(|t| t.asks() && t.says(title, body)) else { continue };
        let Ok(ask) = toast.ask(NEXT.fetch_add(1, Relaxed)) else { continue };
        let mut live = lock(&LIVE);
        live.retain(|l| l.title != *title || l.body != *body); // said again: the newest one is on the screen
        if late { tell(ask.id, title, Change::Late(ask.clone(), body.clone())); }
        live.push(Live { title: title.clone(), body: body.clone(), ask, misses: 0, late });
    }
    watch(false);
}

/// Whether a notification of the banner still waits for an answer on one of our cards.
pub(super) fn knows(toast: &read::Toast) -> bool {
    lock(&LIVE).iter().any(|l| toast.says(&l.title, &l.body))
}

pub(super) fn shown_late(title: &str, body: &str) -> bool {
    lock(&LIVE).iter().any(|l| l.late && rules::same_note((&l.title, &l.body), (title, body)))
}

/// `queued`: the banner on the screen is another one's, and the one of a card shown just now follows it.
pub(super) fn watch(queued: bool) {
    if (!queued && lock(&LIVE).is_empty()) || RUNNING.swap(true, Relaxed) { return; }
    if !shared::spawn(|| unsafe { follow_all() }) { give_up(); }
}

fn give_up() {
    let left = std::mem::take(&mut *lock(&LIVE));
    RUNNING.store(false, Relaxed);
    for l in left { tell(l.ask.id, &l.title, Change::Gone); }
}

unsafe fn follow_all() {
    let _com = crate::notif_activate::com_guard(windows::Win32::System::Com::COINIT_MULTITHREADED);
    let Ok(a) = read::automation() else { return give_up() };
    let (mut toasts, mut round, mut strange) = (Vec::new(), 0u32, 0u8);
    loop {
        let up = banners().into_iter().find(|&w| is_up(w));
        let writing = lock(&LIVE).iter().any(|l| l.ask.typing);
        // what is being written is read often, the rest of the banner seldom
        if up.is_none() { toasts.clear(); } else if !writing || round.is_multiple_of(8) || toasts.is_empty() { toasts = up.and_then(|w| read::toasts(&a, w).ok()).unwrap_or_default(); }
        round += 1;
        // Windows puts the next notification into the same banner without a word: its card is up, or was
        strange = if owed() && toasts.iter().any(|t: &read::Toast| t.asks() && !knows(t)) { strange + 1 } else { 0 };
        if strange > 2 && let Some(w) = up {
            strange = 0;
            let next: Vec<read::Toast> = toasts.drain(..).filter(|t| !knows(t)).collect();
            if replies() && matches!(read::look(w, &[]), read::Look::Cards(_)) {
                let notes: Vec<_> = next.iter().map(read::Toast::texts).collect();
                keep_pictures(w, &next, &notes);
                add(&next, &notes, true);
            } else {
                reveal(w);
            }
        }
        let known: Vec<(String, String, u64)> = lock(&LIVE).iter().map(|l| (l.title.clone(), l.body.clone(), l.ask.id)).collect();
        for (title, body, id) in known {
            let now = toasts.iter().find(|t: &&read::Toast| t.says(&title, &body)).and_then(|t| t.ask(id).ok());
            let mut live = lock(&LIVE);
            let Some(at) = live.iter().position(|l| l.ask.id == id) else { continue };
            match now {
                Some(ask) => {
                    live[at].misses = 0;
                    if live[at].ask != ask {
                        live[at].ask = ask.clone();
                        tell(id, &title, Change::Is(ask));
                    }
                }
                None => {
                    live[at].misses += 1;
                    if up.is_none() || live[at].misses > 2 {
                        live.remove(at);
                        tell(id, &title, Change::Gone);
                    } else {
                        toasts.clear();
                    }
                }
            }
        }
        {
            let live = lock(&LIVE);
            if live.is_empty() && (up.is_none() || !owed() || SHOWN.load(Relaxed)) {
                RUNNING.store(false, Relaxed);
                return;
            }
        }
        thread::sleep(std::time::Duration::from_millis(if writing { 40 } else { 200 }));
    }
}

/// Does `act` in the notification with this question.
pub(crate) fn act(id: u64, act: Act) {
    let Some((title, body)) = lock(&LIVE).iter().find(|l| l.ask.id == id).map(|l| (l.title.clone(), l.body.clone())) else {
        if act != Act::Close { tell(id, "", Change::Failed); }
        return;
    };
    let front = unsafe { GetForegroundWindow() };
    if act == Act::Write && !front.is_null() && unsafe { !is_banner(front) } { BEFORE.store(front as isize, Relaxed); }
    shared::spawn(move || unsafe {
        let _com = crate::notif_activate::com_guard(windows::Win32::System::Com::COINIT_MULTITHREADED);
        let run = || -> windows_core::Result<bool> {
            let a = read::automation()?;
            for w in banners().into_iter().filter(|&w| is_up(w)) {
                if let Some(t) = read::toasts(&a, w)?.iter().find(|t| t.says(&title, &body)) { return t.act(act); }
            }
            Ok(false)
        };
        match (act, run().unwrap_or(false)) {
            (Act::Write | Act::Close, true) | (Act::Close, false) => {}
            (_, true) => tell(id, &title, Change::Done),
            (_, false) => tell(id, &title, Change::Failed),
        }
    });
}

/// No window of the user's: the banner, or what Windows puts in front while it closes.
unsafe fn nobody(front: HWND) -> bool {
    let mut cls = [0u16; 64];
    let n = GetClassNameW(front, cls.as_mut_ptr(), 64).max(0) as usize;
    front.is_null() || String::from_utf16_lossy(&cls[..n]) == "ApplicationManager_DesktopShellWindow" || is_banner(front)
}

/// After writing: the window the user came from is in front again, unless another one already is. The banner takes a moment to
/// leave, so it is looked at more than once.
pub(crate) unsafe fn hand_back() {
    let to = BEFORE.swap(0, Relaxed);
    if to == 0 { return; }
    shared::spawn(move || {
        for wait in [0, 150, 300] {
            thread::sleep(std::time::Duration::from_millis(wait));
            if IsWindow(to as HWND) != 0 && nobody(GetForegroundWindow()) { force_fg(to as HWND); }
        }
    });
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
