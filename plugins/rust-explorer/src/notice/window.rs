//! One card: a popup owned by the file manager window. It never takes the focus; the pointer on it stops its time.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{*, rules::{AFTER_HOVER_MS, MOST, life_ms, stack}};
use crate::ui::{WM_MOUSELEAVE, error_red, fill, inside, kept_font, mix, pal, rc, sc, text};
use windows_sys::Win32::{Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*}, UI::{Accessibility::NotifyWinEvent, Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent}}};

const LIFE: usize = 1;
const FRAME: usize = 2;
const FADE_MS: f32 = 160.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part { None, Undo, Close }

struct Card {
    hwnd: isize,
    owner: isize,
    tone: Tone,
    text: String,
    undo: Option<u64>,
    since: u64, // when it began to appear, or to leave
    leaving: bool,
    hot: Part,
    size: (i32, i32),
    at: (i32, i32),
}

thread_local! { static CARDS: RefCell<Vec<Card>> = const { RefCell::new(Vec::new()) }; }

/// The parts of a card `w` x `h`, its text `undo_w` px short of the button when there is one.
struct Parts { icon: RECT, text: RECT, undo: Option<RECT>, close: RECT }

fn parts((w, h): (i32, i32), undo_w: Option<i32>) -> Parts {
    let close = rc(w - sc(36), (h - sc(28)) / 2, w - sc(8), (h + sc(28)) / 2);
    let undo = undo_w.map(|u| rc(close.left - sc(4) - u, (h - sc(28)) / 2, close.left - sc(4), (h + sc(28)) / 2));
    let end = undo.map_or(close.left, |u| u.left) - sc(8);
    Parts { icon: rc(sc(14), 0, sc(34), h), text: rc(sc(44), sc(12), end, h - sc(12)), undo, close }
}

fn live(undo: Option<u64>) -> bool { undo.is_some_and(|u| u == undo::edition()) }

unsafe fn measured(text: &str, weight: i32, max_w: i32) -> (i32, i32) {
    let dc = GetDC(ptr::null_mut());
    let old = SelectObject(dc, kept_font(13, weight, ui::ui_face()) as HFONT);
    let mut r = rc(0, 0, max_w, 0);
    DrawTextW(dc, w(text).as_ptr(), -1, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX);
    SelectObject(dc, old);
    ReleaseDC(ptr::null_mut(), dc);
    (r.right, r.bottom)
}

fn edge() -> u32 { mix(pal().line, pal().text, 0.12) }

unsafe fn undo_width() -> i32 { measured(undo_label(), 600, sc(200)).0 + sc(24) }

/// Shows `n` in window `root`, over its file list. The same text twice is one card whose time starts again.
pub(super) fn show(root: HWND, n: Notice) {
    unsafe {
        let same = CARDS.with_borrow(|c| c.iter().find(|c| !c.leaving && c.text == n.text && c.undo.is_none() && n.undo.is_none()).map(|c| c.hwnd));
        if let Some(h) = same {
            SetTimer(h as HWND, LIFE, life_ms(n.tone, &n.text), None);
            return;
        }
        expire();
        let inst = GetModuleHandleW(ptr::null());
        let class = w("RxNotice");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(card_proc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() });
        // the title is what a screen reader says when the alert below is raised
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, class.as_ptr(), w(&n.text).as_ptr(), WS_POPUP, 0, 0, 1, 1, root, ptr::null_mut(), inst, ptr::null());
        if h.is_null() {
            if n.tone == Tone::Error { MessageBoxW(root, w(&n.text).as_ptr(), w("WinRust Explorer").as_ptr(), MB_ICONWARNING); }
            return;
        }
        let corners: i32 = if winrust_common::style::style().square() { 1 } else { 2 };
        DwmSetWindowAttribute(h, 33, &corners as *const _ as _, 4); // with rounded corners Windows adds its shadow, too
        DwmSetWindowAttribute(h, 34, &edge() as *const _ as _, 4);
        SetLayeredWindowAttributes(h, 0, if winrust_common::motion::enabled() { 0 } else { 255 }, LWA_ALPHA);
        let life = life_ms(n.tone, &n.text);
        let extra = CARDS.with_borrow_mut(|c| {
            c.push(Card { hwnd: h as isize, owner: root as isize, tone: n.tone, text: n.text, undo: n.undo, since: ui::now(), leaving: false, hot: Part::None, size: (0, 0), at: (0, 0) });
            let here: Vec<isize> = c.iter().filter(|c| !c.leaving).map(|c| c.hwnd).collect();
            here[..here.len().saturating_sub(MOST)].to_vec()
        });
        for old in extra { leave(old as HWND); }
        place(root);
        SetTimer(h, LIFE, life, None);
        winrust_common::frames::next(h, FRAME);
        NotifyWinEvent(EVENT_SYSTEM_ALERT, h, OBJID_ALERT, 0);
    }
}

/// Closes the cards whose button would now take back something else.
pub(crate) fn expire() {
    let stale: Vec<isize> = CARDS.with_borrow(|c| c.iter().filter(|c| c.undo.is_some() && !live(c.undo)).map(|c| c.hwnd).collect());
    for h in stale { unsafe { leave(h as HWND); } }
}

/// Puts the cards of `root` over its file list again: the window moved, changed its size or its scale.
pub(crate) fn place(root: HWND) {
    unsafe {
        if CARDS.with_borrow(|c| c.is_empty()) || IsIconic(root) != 0 { return; }
        let list = ST.with(|s| s.try_borrow().map_or(ptr::null_mut(), |s| s.list));
        let mut area: RECT = std::mem::zeroed();
        if list.is_null() || GetWindowRect(list, &mut area) == 0 { return; }
        let widest = (area.right - area.left - sc(32)).clamp(sc(200), sc(460));
        let undo_w = undo_width();
        let cards: Vec<(isize, String, bool)> = CARDS.with_borrow(|c| c.iter().filter(|c| c.owner == root as isize && !c.leaving).map(|c| (c.hwnd, c.text.clone(), live(c.undo))).collect());
        let sizes: Vec<(i32, i32)> = cards.iter().map(|(_, text, undo)| {
            let around = sc(44) + sc(8) + sc(36) + if *undo { undo_w + sc(4) } else { 0 };
            let (tw, th) = measured(text, 400, widest - around);
            ((tw + around + 1).clamp(sc(200), widest), (th + sc(24)).max(sc(48)))
        }).collect();
        for ((&(h, _, _), &(cw, ch)), at) in cards.iter().zip(&sizes).zip(stack(area, &sizes, sc(16), sc(8))) {
            let Some((x, y)) = at else { ShowWindow(h as HWND, SW_HIDE); continue };
            CARDS.with_borrow_mut(|c| if let Some(c) = c.iter_mut().find(|c| c.hwnd == h) { (c.size, c.at) = ((cw, ch), (x, y)); });
            SetWindowPos(h as HWND, ptr::null_mut(), x, y, cw, ch, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_SHOWWINDOW);
            InvalidateRect(h as HWND, ptr::null(), 0);
        }
    }
}

unsafe fn leave(h: HWND) {
    KillTimer(h, LIFE);
    let owner = CARDS.with_borrow_mut(|c| c.iter_mut().find(|c| c.hwnd == h as isize && !c.leaving).map(|c| { (c.leaving, c.since) = (true, ui::now()); c.owner }));
    let Some(owner) = owner else { return };
    if winrust_common::motion::enabled() && IsWindowVisible(h) != 0 { winrust_common::frames::next(h, FRAME); } else { DestroyWindow(h); }
    place(owner as HWND); // the others close the gap
}

/// One frame of appearing (rises and fades in) or leaving (fades out).
unsafe fn step(h: HWND) {
    let Some((since, leaving, at)) = CARDS.with_borrow(|c| c.iter().find(|c| c.hwnd == h as isize).map(|c| (c.since, c.leaving, c.at))) else { return };
    let t = if winrust_common::motion::enabled() { (ui::now().saturating_sub(since) as f32 / FADE_MS).min(1.0) } else { 1.0 };
    let eased = ui::ease(t);
    let shown = if leaving { 1.0 - eased } else { eased };
    SetLayeredWindowAttributes(h, 0, (shown * 255.0) as u8, LWA_ALPHA);
    if !leaving { SetWindowPos(h, ptr::null_mut(), at.0, at.1 + (sc(10) as f32 * (1.0 - eased)) as i32, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER); }
    if t < 1.0 { winrust_common::frames::next(h, FRAME); } else { KillTimer(h, FRAME); if leaving { DestroyWindow(h); } }
}

unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(h, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    thread_local!(static PICTURE: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });
    let dc = PICTURE.with(|p| p.get(wdc, cr.right, cr.bottom));
    let card = CARDS.with_borrow(|c| c.iter().find(|c| c.hwnd == h as isize).map(|c| (c.tone, c.text.clone(), live(c.undo), c.hot)));
    if let (false, Some((tone, message, undo, hot))) = (dc.is_null(), card) {
        let p = parts((cr.right, cr.bottom), undo.then(|| undo_width()));
        let ground = mix(pal().bg, pal().text, 0.05);
        fill(dc, cr, edge(), 0);
        fill(dc, rc(1, 1, cr.right - 1, cr.bottom - 1), ground, 0);
        SetBkMode(dc, TRANSPARENT as i32);
        let (glyph, ink) = match tone { Tone::Done => ("\u{E73E}", pal().accent), Tone::Error => ("\u{E783}", error_red()) };
        let old = SelectObject(dc, kept_font(16, 400, winrust_common::style::icon_face()) as HFONT);
        text(dc, glyph, p.icon, ink, DT_CENTER);
        SelectObject(dc, kept_font(13, 400, ui::ui_face()) as HFONT);
        // one line stands in the middle of the card, like the glyph and the buttons
        let mut need = p.text;
        let wide = w(&message);
        DrawTextW(dc, wide.as_ptr(), -1, &mut need, DT_CALCRECT | DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX);
        let top = (cr.bottom - (need.bottom - need.top)) / 2;
        let mut at = rc(p.text.left, top.max(p.text.top), p.text.right, cr.bottom - sc(8));
        SetTextColor(dc, pal().text);
        DrawTextW(dc, wide.as_ptr(), -1, &mut at, DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX | DT_END_ELLIPSIS);
        if let Some(b) = p.undo {
            fill(dc, b, mix(ground, pal().accent, if hot == Part::Undo { 0.30 } else { 0.16 }), sc(8));
            SelectObject(dc, kept_font(13, 600, ui::ui_face()) as HFONT);
            text(dc, undo_label(), b, mix(pal().accent, pal().text, 0.25), DT_CENTER);
        }
        if hot == Part::Close { fill(dc, p.close, mix(ground, pal().text, 0.10), sc(8)); }
        SelectObject(dc, kept_font(11, 400, winrust_common::style::icon_face()) as HFONT);
        text(dc, "\u{E711}", p.close, if hot == Part::Close { pal().text } else { pal().dim }, DT_CENTER);
        SelectObject(dc, old);
        PICTURE.with(|p| p.show(wdc, &cr));
    }
    EndPaint(h, &ps);
}

unsafe fn part_at(h: HWND, lp: LPARAM) -> Part {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    let Some((size, undo)) = CARDS.with_borrow(|c| c.iter().find(|c| c.hwnd == h as isize).map(|c| (c.size, live(c.undo)))) else { return Part::None };
    let p = parts(size, undo.then(|| undo_width()));
    if inside(&p.close, x, y) { Part::Close } else if p.undo.is_some_and(|u| inside(&u, x, y)) { Part::Undo } else { Part::None }
}

unsafe fn set_hot(h: HWND, part: Part) {
    let changed = CARDS.with_borrow_mut(|c| c.iter_mut().find(|c| c.hwnd == h as isize).is_some_and(|c| std::mem::replace(&mut c.hot, part) != part));
    if changed { InvalidateRect(h, ptr::null(), 0); }
}

unsafe extern "system" fn card_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
        WM_TIMER if wp == LIFE => leave(h),
        WM_TIMER if wp == FRAME => step(h),
        WM_MOUSEMOVE => {
            KillTimer(h, LIFE);
            let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut leave);
            set_hot(h, part_at(h, lp));
        }
        WM_MOUSELEAVE => {
            set_hot(h, Part::None);
            SetTimer(h, LIFE, AFTER_HOVER_MS, None);
        }
        WM_LBUTTONUP => match part_at(h, lp) {
            Part::Close => leave(h),
            Part::Undo => {
                let to = CARDS.with_borrow(|c| c.iter().find(|c| c.hwnd == h as isize).and_then(|c| Some((c.owner, c.undo?))));
                leave(h);
                if let Some((owner, edition)) = to { PostMessageW(owner as HWND, wm::WM_UI, 31, edition as isize); }
            }
            Part::None => {}
        },
        WM_NCDESTROY => {
            CARDS.with_borrow_mut(|c| c.retain(|c| c.hwnd != h as isize));
            return DefWindowProcW(h, m, wp, lp);
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}
