//! Windows' own notification banners while our bar is the taskbar. Windows 11 draws them without Explorer too, over the bar and
//! its clock. The bar shows its card instead and makes the banner see-through, but leaves it alive: a click on the card is
//! passed on to it, so the app opens the very message, and its buttons and reply field are on the card too. A banner with
//! something the card cannot show (a list to choose from) is shown, beside the bar, and so is one that no card came for: no
//! notification is lost. No setting of Windows is changed.
//!
//! `rules.rs` = the decisions (pure), `read.rs` = what a banner says and its click (UI Automation), `live.rs` = the questions
//! that cards show, `picture.rs` = who wrote or the site's icon.

use super::*;
use std::sync::atomic::{AtomicIsize, AtomicU64};

mod live;
mod picture;
mod read;
mod rules;
pub(crate) use live::{Act, Change, act, changes, hand_back, of};
pub(crate) use rules::{same_note, takes_over};

const LATE_TIMER: usize = 62; // on the bar, with a procedure of its own
const LATE_MS: u64 = 1500; // a banner nobody took by now is shown
const OWED_LATE_MS: u64 = 700; // or goes to its card, when that was shown before: Windows shows one notification after the other
const WAIT_MS: u64 = 1200; // how long a new notification waits for its banner
const OWED_MS: u64 = 60_000; // how late a banner may still come for a card that did not wait any longer
const MUTED_MS: u64 = 5000; // the banner of a muted notification comes within this time
const LOCATION: u32 = 0x800B; // EVENT_OBJECT_LOCATIONCHANGE

static TAKE: AtomicBool = AtomicBool::new(false); // our cards replace the banners
static LIFT: AtomicBool = AtomicBool::new(false); // the bar is the taskbar: a banner in sight stands beside it
static SHOWN: AtomicBool = AtomicBool::new(false); // the banner on the screen is Windows' to show
static UP_SINCE: AtomicU64 = AtomicU64::new(0); // when the banner came up, 0 = none
static TAKEN_AT: AtomicU64 = AtomicU64::new(0); // when a card last took a banner's place
static OWED_AT: AtomicU64 = AtomicU64::new(0); // when a card was shown before its banner
static MUTED_AT: AtomicU64 = AtomicU64::new(0); // when a notification came that the user muted
static HOOKED: AtomicIsize = AtomicIsize::new(0); // the process whose moves are followed

thread_local! {
    static MOVES: Cell<windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK> = const { Cell::new(null_mut()) };
}

unsafe fn rect_of(w: HWND) -> [i32; 4] {
    let mut r: RECT = zeroed();
    GetWindowRect(w, &mut r);
    [r.left, r.top, r.right, r.bottom]
}

unsafe fn monitor_of(w: HWND) -> [i32; 4] {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi);
    [mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom]
}

fn pid_of(w: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(w, &mut pid) };
    pid
}

pub(crate) unsafe fn is_banner(w: HWND) -> bool {
    let mut cls = [0u16; 40];
    let n = GetClassNameW(w, cls.as_mut_ptr(), 40).max(0) as usize;
    String::from_utf16_lossy(&cls[..n]) == "Windows.UI.Core.CoreWindow"
        && rules::is_banner(rect_of(w), monitor_of(w), windows_sys::Win32::UI::HiDpi::GetDpiForWindow(w) as f32 / 96.0)
        && i18n::proc::exe_name(pid_of(w)).is_some_and(|n| n.eq_ignore_ascii_case("ShellExperienceHost.exe"))
}

/// The banner windows. EnumWindows leaves them out, FindWindowEx does not.
unsafe fn banners() -> Vec<HWND> {
    let (cls, mut out, mut w) = (wide("Windows.UI.Core.CoreWindow"), Vec::new(), null_mut());
    loop {
        w = FindWindowExW(null_mut(), w, cls.as_ptr(), null());
        if w.is_null() || out.len() > 64 { break; }
        out.push(w);
    }
    out.retain(|&w| is_banner(w));
    out
}

/// On the screen, as far as Windows is concerned: whether it is see-through does not count.
unsafe fn is_up(w: HWND) -> bool {
    let mut cloaked = 0u32;
    windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(w, 14, &mut cloaked as *mut _ as *mut _, 4);
    cloaked == 0 && IsWindowVisible(w) != 0
}

/// See-through, and so transparent to clicks too. Only for a banner that is up: Windows suspends its process between two
/// notifications, and a new style is a message to it, which would wait and hold up the next notification. The style then stays;
/// the opacity needs no message.
unsafe fn hide(w: HWND) {
    let w = w as isize;
    shared::spawn(move || {
        let w = w as HWND;
        let ex = GetWindowLongW(w, GWL_EXSTYLE) as u32;
        if ex & WS_EX_LAYERED == 0 { SetWindowLongW(w, GWL_EXSTYLE, (ex | WS_EX_LAYERED) as i32); }
        SetLayeredWindowAttributes(w, 0, 0, LWA_ALPHA);
        if SHOWN.load(Relaxed) || !TAKE.load(Relaxed) { show(w); } // meanwhile it was to be seen
    });
}

unsafe fn show(w: HWND) {
    if GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0 { SetLayeredWindowAttributes(w, 0, 255, LWA_ALPHA); }
}

/// Moves a banner in sight off our bars.
unsafe fn lift(w: HWND) {
    if !LIFT.load(Relaxed) { return; }
    let mon = monitor_of(w);
    for cls in ["topbar", "topbar_second"] {
        let (cls, mut bar) = (wide(cls), null_mut());
        loop {
            bar = FindWindowExW(null_mut(), bar, cls.as_ptr(), null());
            if bar.is_null() { break; }
            if IsWindowVisible(bar) == 0 || monitor_of(bar) != mon { continue; }
            if let Some((x, y)) = rules::beside(rect_of(w), rect_of(bar), mon) {
                SetWindowPos(w, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
                return;
            }
        }
    }
}

unsafe fn reveal(w: HWND) {
    SHOWN.store(true, Relaxed);
    lift(w);
    show(w);
}

/// A banner lays itself out after it came up, and again with each further notification: every time at the edge of the screen.
unsafe extern "system" fn moved(_: windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, w: HWND, id: i32, _: i32, _: u32, _: u32) {
    if id == 0 && !w.is_null() && (SHOWN.load(Relaxed) || !TAKE.load(Relaxed)) && is_up(w) && is_banner(w) { lift(w); }
}

unsafe fn follow(w: HWND) {
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent};
    let pid = pid_of(w);
    if HOOKED.swap(pid as isize, Relaxed) == pid as isize { return; }
    let old = MOVES.replace(SetWinEventHook(LOCATION, LOCATION, null_mut(), Some(moved), pid, 0, 2));
    if !old.is_null() { UnhookWinEvent(old); }
}

/// `win_event`: a window was cloaked (0x8017) or uncloaked (0x8018).
pub(crate) unsafe fn on_event(ev: u32, w: HWND) {
    if !matches!(ev, 0x8017 | 0x8018) || !(TAKE.load(Relaxed) || LIFT.load(Relaxed)) || !is_banner(w) { return; }
    if ev == 0x8017 { gone() } else { came(w) }
}

unsafe fn came(w: HWND) {
    follow(w);
    UP_SINCE.store(now_ms(), Relaxed);
    if !TAKE.load(Relaxed) { return lift(w); }
    if FULLSCREEN.load(Relaxed) { return reveal(w); } // no card comes over a full-screen program, and Windows let this one through
    hide(w);
    SetTimer(BAR.load(Relaxed) as HWND, LATE_TIMER, late_ms() as u32, Some(late));
}

unsafe fn owed() -> bool { now_ms().saturating_sub(OWED_AT.load(Relaxed)) < OWED_MS }

unsafe fn late_ms() -> u64 { if owed() { OWED_LATE_MS } else { LATE_MS } }

fn gone() {
    UP_SINCE.store(0, Relaxed);
    SHOWN.store(false, Relaxed);
}

unsafe extern "system" fn late(bar: HWND, _: u32, id: usize, _: u32) {
    KillTimer(bar, id);
    show_untaken();
}

/// Shows a banner that no card came for. "Do not disturb" keeps it hidden: it waits under the calendar.
unsafe fn show_untaken() {
    let up = UP_SINCE.load(Relaxed);
    if up == 0 || !TAKE.load(Relaxed) || SHOWN.load(Relaxed) || quiet::on() || TAKEN_AT.load(Relaxed) >= up || now_ms().saturating_sub(up) < late_ms() - 50 { return; }
    let owed = owed();
    shared::spawn(move || {
        let _com = crate::notif_activate::com_guard(windows::Win32::System::Com::COINIT_MULTITHREADED);
        for w in banners() {
            if !is_up(w) { continue; }
            match read::look(w, &[]) {
                read::Look::Plain(_) if owed => {}
                read::Look::Cards(seen) if owed && replies() => {
                    let notes: Vec<_> = seen.iter().map(read::Toast::texts).collect();
                    keep_pictures(w, &seen, &notes);
                    live::add(&seen, &notes, true);
                }
                _ if now_ms().saturating_sub(MUTED_AT.load(Relaxed)) < MUTED_MS => {}
                _ => {
                    reveal(w);
                    continue;
                }
            }
            TAKEN_AT.store(now_ms(), Relaxed);
        }
    });
}

#[cfg(test)]
pub(crate) unsafe fn look_costs() { for w in banners() { is_up(w); } }

/// Once a second: `take` = the cards replace the banners, `lift_up` = the bar is the taskbar.
pub(crate) unsafe fn tick(take: bool, lift_up: bool) {
    LIFT.store(lift_up, Relaxed);
    if TAKE.swap(take, Relaxed) && !take { return restore(); }
    if !take { return; }
    for w in banners() {
        // also a banner whose event was missed
        match (is_up(w), UP_SINCE.load(Relaxed)) {
            (true, 0) => came(w),
            (false, up) if up != 0 => gone(),
            _ => {}
        }
    }
    show_untaken();
}

/// Gives the banners back to Windows: the bar ends, or stops showing cards.
pub(crate) unsafe fn restore() {
    TAKE.store(false, Relaxed);
    for w in banners() { show(w); }
}

/// Windows' own "Do not disturb" (priority only or alarms only). There is no documented way to ask; unknown is off.
fn windows_quiet() -> bool {
    #[link(name = "ntdll", kind = "raw-dylib")]
    unsafe extern "system" {
        fn NtQueryWnfStateData(name: *const u64, kind: *const u8, scope: *const u8, stamp: *mut u32, data: *mut u32, size: *mut u32) -> i32;
    }
    const QUIET_HOURS_PROFILE: u64 = 0x0D83_063E_A3BF_1C75; // WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED
    let (mut stamp, mut profile, mut size) = (0u32, 0u32, 4u32);
    let ok = unsafe { NtQueryWnfStateData(&QUIET_HOURS_PROFILE, null(), null(), &mut stamp, &mut profile, &mut size) } >= 0;
    ok && size == 4 && matches!(profile, 1 | 2)
}

/// A notification came that the user does not want to see: its banner stays hidden, now or when it comes.
pub(crate) fn swallow() {
    if !TAKE.load(Relaxed) { return; }
    let now = unsafe { now_ms() };
    for at in [&MUTED_AT, &OWED_AT, &TAKEN_AT] { at.store(now, Relaxed); }
}

/// The buttons and the reply field of a notification are on the card (a setting).
fn replies() -> bool { opt(Opt::NoToastReply) == 0 }

unsafe fn keep_pictures(w: HWND, seen: &[read::Toast], notes: &[(String, String)]) {
    if opt(Opt::NoToastPicture) != 0 { return; }
    for (title, body) in notes {
        if let Some(p) = seen.iter().find(|t| t.says(title, body)).and_then(|t| picture::of(w, t)) { live::keep_picture(title, body, p); }
    }
}

/// A late question found no card: Windows shows it.
pub(crate) unsafe fn show_all() {
    for w in banners() { if is_up(w) { reveal(w); } }
}

/// On the reading thread, for new notifications with these titles and texts: whether the bar's card shows them. `muted`: the
/// user switched off the banners of their app, so that no banner means no card either.
pub(crate) unsafe fn leaves_card(notes: &[(String, String)], muted: bool) -> bool {
    if !TAKE.load(Relaxed) { return true; }
    let from = now_ms();
    let w = loop {
        if let Some(w) = banners().into_iter().find(|&w| { let r = rect_of(w); is_up(w) && r[3] > r[1] }) { break w; }
        if now_ms() - from > WAIT_MS {
            let muted = muted || windows_quiet();
            if !muted { OWED_AT.store(now_ms(), Relaxed); }
            return !muted;
        }
        thread::sleep(std::time::Duration::from_millis(30));
    };
    if SHOWN.load(Relaxed) { return false; } // in sight already
    let seen = match read::look(w, notes) {
        read::Look::Plain(seen) => seen,
        // a question in the banner that belongs to no card would be lost: Windows shows them then
        read::Look::Cards(seen) if replies() && seen.iter().all(|t| !t.asks() || live::knows(t) || notes.iter().any(|(a, b)| t.says(a, b))) => seen,
        _ => {
            reveal(w);
            return false;
        }
    };
    if !notes.is_empty() && notes.iter().all(|(t, b)| live::shown_late(t, b)) { return false; } // read slower than its banner was
    // the banner of another notification is up, theirs wait behind it
    let queued = !notes.iter().all(|(a, b)| seen.iter().any(|t| t.says(a, b)));
    if queued { OWED_AT.store(now_ms(), Relaxed); }
    keep_pictures(w, &seen, notes);
    live::add(&seen, notes, false);
    if queued { live::watch(true); }
    TAKEN_AT.store(now_ms(), Relaxed);
    true
}

/// Clicks the banner with this title, if it is still there: the app opens what the notification is about.
pub(crate) unsafe fn open(title: &str) -> bool {
    TAKE.load(Relaxed) && banners().into_iter().any(|w| is_up(w) && read::click(w, title))
}
