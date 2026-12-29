//! The answer to a notification on its card: the app's buttons, the field to write in, and the picture of who wrote.
//! The question itself lives in Windows' banner (`native_toast/live.rs`); the card shows it and passes the clicks on.

use super::*;
use super::card::{CardFonts, Dib};
use super::draw::CardTheme;
use super::icons::{argb, island_rrect, island_rrect_stroke};
use super::model::{Ask, CardAction, Picture, ToastCard};
use super::place::s;
use super::wnd::{HOST, tick_and_render};
use crate::native_toast::{self, Act, Change};
use winrust_common::style::mix;
use std::time::{Duration, Instant};

const LEFT_MS: f32 = 1500.0; // a card stays this long after Windows has taken the question away

/// How long Windows shows its banners (Settings, Accessibility), and a card with them.
pub(super) fn card_ms() -> u64 {
    let mut secs = 0u32;
    let ok = unsafe { SystemParametersInfoW(0x2016 /* SPI_GETMESSAGEDURATION */, 0, &mut secs as *mut _ as *mut _, 0) } != 0;
    if ok { secs.clamp(5, 300) as u64 * 1000 + 1000 } else { 0 }
}

pub(super) unsafe fn answer(card: &ToastCard, action: CardAction) {
    let Some(ask) = &card.ask else { return };
    let act = match action {
        CardAction::Write => Act::Write,
        CardAction::Send if ask.hint.is_some() && ask.text.is_empty() => Act::Write, // nothing to send yet
        CardAction::Send => Act::Send,
        CardAction::Press(i) => Act::Press(i),
        _ => return,
    };
    native_toast::act(ask.id, act);
}

/// The card is closed by hand: so is the banner, or a call would go on ringing.
pub(super) fn close(card: &ToastCard) {
    match &card.ask {
        Some(ask) => native_toast::act(ask.id, Act::Close),
        None => CLOSED.with_borrow_mut(|c| c.add(card, Instant::now())),
    }
}

/// Cards closed by hand before the buttons of their notification came: those must not bring the card back.
#[derive(Default)]
struct Closed(Vec<(ToastCard, Instant)>);

thread_local! { static CLOSED: RefCell<Closed> = RefCell::default(); }

impl Closed {
    const KEPT: Duration = Duration::from_secs(30); // Windows shows its banners one after the other

    fn add(&mut self, card: &ToastCard, now: Instant) {
        if !matches!(card.source, ToastSource::App { .. }) { return; }
        self.0.retain(|c| now.saturating_duration_since(c.1) < Self::KEPT);
        self.0.push((card.clone(), now));
    }

    /// Whether the notification with these texts was closed a moment ago. It says so once: the same words may come again.
    fn take(&mut self, title: &str, body: &str, now: Instant) -> bool {
        self.0.retain(|c| now.saturating_duration_since(c.1) < Self::KEPT);
        let Some(at) = self.0.iter().position(|(c, _)| about(c, title, body)) else { return false };
        self.0.remove(at);
        true
    }
}

pub(super) unsafe fn close_uid(uid: u64) {
    if let Some(card) = HOST.with_borrow(|h| h.queue.find(uid).cloned()) { close(&card); }
}

pub(super) unsafe fn close_all(waiting: &[ToastCard]) {
    let shown = HOST.with_borrow(|h| h.queue.visible.clone());
    shown.iter().chain(waiting).for_each(close);
}

/// What `change` makes of `card`; whether the user was writing in it until now.
fn change_card(card: &mut ToastCard, change: Change) -> bool {
    let typing = card.ask.as_ref().is_some_and(|a| a.typing);
    match change {
        Change::Is(ask) | Change::Late(ask, _) => {
            let stopped = typing && !ask.typing;
            card.ask = Some(ask);
            return stopped;
        }
        Change::Done => {
            card.ask = None;
            card.close();
        }
        Change::Gone => {
            let unsent = card.ask.take().is_some_and(|a| !a.text.is_empty() && !a.typing);
            if typing {
                card.close(); // sent with Enter, or given up with Esc
            } else if unsent {
                card.feedback = Some(t!("Windows закрыла уведомление, ответьте в приложении", "Windows closed the notification, answer in the app", pt: "O Windows fechou o aviso, responda no app", es: "Windows cerró el aviso, responde en la app", zh: "Windows 已关闭通知，请在应用中回复", tw: "Windows 已關閉通知，請在應用程式中回覆").into());
                card.remaining_ms = 6000.0;
            } else {
                card.remaining_ms = LEFT_MS;
            }
        }
        Change::Failed => {
            card.feedback = Some(t!("Не удалось ответить отсюда", "Couldn't answer from here", pt: "Não deu para responder por aqui", es: "No se pudo responder desde aquí", zh: "无法在此处回复", tw: "無法在此處回覆").into());
            card.ask = None;
            card.remaining_ms = 6000.0;
        }
    }
    typing
}

/// A card shown before the banner with this title and text came. Its own text may be switched off.
fn belongs(c: &ToastCard, title: &str, body: &str) -> bool {
    c.ask.is_none() && !c.leaving && matches!(c.source, ToastSource::App { .. }) && about(c, title, body)
}

fn about(c: &ToastCard, title: &str, body: &str) -> bool {
    if c.body.is_empty() { c.title == title } else { native_toast::same_note((title, body), (&c.title, &c.body)) }
}

/// Brings the cards up to date with what happened to their questions.
pub(super) unsafe fn apply(changes: Vec<(u64, String, Change)>) {
    if changes.is_empty() { return; }
    let mut lost = Vec::new();
    let (hwnd, back) = HOST.with_borrow_mut(|h| {
        let mut back = false;
        h.flush_elapsed(Instant::now());
        for (id, title, change) in changes {
            let mut cards: Vec<&mut ToastCard> = h.queue.visible.iter_mut().chain(h.queue.pending.iter_mut()).collect();
            if let Change::Late(_, body) = &change {
                match cards.iter().position(|c| belongs(c, &title, body)) {
                    Some(i) => {
                        cards[i].picture = native_toast::of(&title, body).1.or(cards[i].picture.take());
                        change_card(cards[i], change);
                    }
                    None if CLOSED.with_borrow_mut(|c| c.take(&title, body, Instant::now())) => native_toast::act(id, Act::Close),
                    None => lost.push((title, body.clone())),
                }
            } else if let Some(i) = cards.iter().position(|c| c.ask.as_ref().is_some_and(|a| a.id == id)) {
                back |= change_card(cards[i], change);
            }
        }
        h.dirty = true;
        (h.hwnd, back)
    });
    if back { native_toast::hand_back(); }
    // its card has left already: it comes back with the buttons
    for (title, body) in lost {
        if !super::api::show_late(&title, &body) { native_toast::show_all(); }
    }
    if !hwnd.is_null() { tick_and_render(hwnd); }
}

/// The end of `text` that fits: what is being written shows, not how it began. `fits` tells whether a text does.
fn visible_tail(text: &str, fits: impl Fn(&str) -> bool) -> &str {
    let mut from = text.char_indices().map(|c| c.0);
    let mut rest = text;
    while !rest.is_empty() && !fits(rest) {
        let Some(i) = from.next() else { break };
        rest = &text[i..];
    }
    rest
}

pub(super) unsafe fn draw_field(dc: HDC, r: RECT, card: &ToastCard, hot: bool, theme: &CardTheme, fonts: &CardFonts, scale: f32) {
    let Some(ask) = &card.ask else { return };
    let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let radius = if theme.square { 0.5 } else { 14.0 * scale };
    let fill = if theme.light { mix(theme.bg, rgb(255, 255, 255), 0.7) } else { mix(theme.bg, rgb(0, 0, 0), 0.28) };
    island_rrect(dc, r.left as f32, r.top as f32, w, h, radius, argb(fill, 255));
    let line = if ask.typing { theme.accent } else { mix(theme.bg, theme.text, if hot { 0.34 } else { 0.18 }) };
    island_rrect_stroke(dc, r.left as f32 + 0.5, r.top as f32 + 0.5, w - 1.0, h - 1.0, radius, argb(line, 255), if ask.typing { 1.5 } else { 1.0 });
    SelectObject(dc, fonts.body);
    let inner = RECT { left: r.left + s(12, scale), right: r.right - s(12, scale), ..r };
    let width = |t: &str| if t.is_empty() { 0 } else { winrust_common::dwrite::measure_text(dc, t, 0, DT_SINGLELINE | DT_NOPREFIX).0 };
    let (before, after) = split_at_caret(ask);
    let room = inner.right - inner.left - s(2, scale);
    let shown = visible_tail(before, |t| width(t) <= room);
    if ask.text.is_empty() {
        let hint = RECT { left: inner.left + if ask.typing { s(3, scale) } else { 0 }, ..inner };
        winrust_common::dwrite::draw_text(dc, ask.hint.as_deref().unwrap_or_default(), hint, theme.dim, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
    } else {
        winrust_common::dwrite::draw_text(dc, &format!("{shown}{after}"), inner, theme.text, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
    }
    if ask.typing {
        // a space at the end has no width of its own
        let x = inner.left + if shown.ends_with(' ') { width(&format!("{shown}|")) - width("|") } else { width(shown) };
        let gap = (h * 0.24) as i32;
        island_rrect(dc, x as f32, (r.top + gap) as f32, s(1, scale).max(1) as f32 + 0.5, (r.bottom - r.top - 2 * gap) as f32, 0.5, argb(theme.accent, 255));
    }
}

fn split_at_caret(ask: &Ask) -> (&str, &str) {
    let at = ask.text.char_indices().nth(ask.caret).map_or(ask.text.len(), |c| c.0);
    ask.text.split_at(at)
}

/// `px` (a square, `from` px wide) made `to` px wide: each new pixel is the mean of what it covers.
fn scaled(px: &[u32], from: i32, to: i32) -> Vec<u32> {
    let (f, t) = (from.max(1) as usize, to.max(1) as usize);
    let span = |i: usize| (i * f / t, ((i + 1) * f).div_ceil(t).max(i * f / t + 1).min(f));
    let mut out = Vec::with_capacity(t * t);
    for y in 0..t {
        let (y0, y1) = span(y);
        for x in 0..t {
            let (x0, x1) = span(x);
            let (mut sum, mut n) = ([0u32; 3], 0);
            for p in (y0..y1).flat_map(|y| (x0..x1).map(move |x| y * f + x)).filter_map(|i| px.get(i)) {
                for (k, c) in sum.iter_mut().enumerate() { *c += p >> (16 - 8 * k) & 255; }
                n += 1;
            }
            let c = sum.map(|c| c / n.max(1));
            out.push(c[0] << 16 | c[1] << 8 | c[2]);
        }
    }
    out
}

/// Who wrote, in the place of the app's icon, which goes small to its corner.
pub(super) unsafe fn draw_picture(dib: &mut Dib, badge: RECT, picture: &Picture, app: Option<HICON>, theme: &CardTheme, scale: f32) {
    let side = badge.right - badge.left;
    let px = scaled(&picture.0.1, picture.0.0, side);
    GdiFlush();
    let (w, h) = (dib.w, dib.h);
    let out = dib.slice_mut();
    for y in 0..side {
        for x in 0..side {
            let (tx, ty) = (badge.left + x, badge.top + y);
            if tx >= 0 && ty >= 0 && tx < w && ty < h { out[(ty * w + tx) as usize] = px[(y * side + x) as usize]; }
        }
    }
    super::card::stamp_rrect_alpha(dib, badge, if theme.square { 0.25 } else { side as f32 * 0.5 });
    if let Some(icon) = app {
        let (small, ring) = (s(14, scale), s(2, scale));
        let (x, y) = (badge.right - small + s(3, scale), badge.bottom - small + s(3, scale));
        let r = (small + 2 * ring) as f32;
        island_rrect(dib.dc, (x - ring) as f32, (y - ring) as f32, r, r, if theme.square { 0.5 } else { r / 2.0 }, argb(theme.bg, 255));
        if !crate::mac::draw_icon_temp(dib.dc, icon, x as f32, y as f32, small as f32) { DrawIconEx(dib.dc, x, y, icon, small, small, 0, null_mut(), 3); }
    }
}

#[cfg(test)]
#[path = "reply_tests.rs"]
mod tests;
