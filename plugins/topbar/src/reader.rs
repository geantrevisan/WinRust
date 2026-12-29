//! What a screen reader is told about the bar (see `winrust_common::a11y`). The bar has no list of
//! its parts: `hit` alone knows where they are, so the bar is walked from end to end and every stretch with one answer is a
//! part. Its name is the one the tooltip shows. The panels are in `fly/told/`, the
//! menu bar in `menubar/told.rs`. Bars of other monitors are not told.

use super::*;
use winrust_common::a11y::{self, Act, Item, Role, Source};

const BAR_SOURCE: Source = Source { items: bar_items, act: bar_act };

pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    a11y::message(hwnd, msg, wp, lp, &BAR_SOURCE)
}

/// The stretches of `0..len` where `at` gives one key, looked at every `step` px; its first stretch counts for a key.
fn stretches(len: i32, step: i32, none: i32, at: impl Fn(i32) -> i32) -> Vec<(i32, i32, i32)> {
    let mut out: Vec<(i32, i32, i32)> = Vec::new();
    let mut before = none;
    for p in (0..len).step_by(step.max(1) as usize) {
        let k = at(p);
        if k != none {
            if k == before {
                if let Some(l) = out.last_mut().filter(|l| l.0 == k) { l.2 = (p + step).min(len); }
            } else if !out.iter().any(|s| s.0 == k) {
                out.push((k, p, (p + step).min(len)));
            }
        }
        before = k;
    }
    out
}

fn bar_items(hwnd: HWND) -> Option<Vec<Item>> {
    unsafe {
        let mut r: RECT = zeroed();
        GetClientRect(hwnd, &mut r);
        let (len, across) = if vert() { (r.bottom, r.right) } else { (r.right, r.bottom) };
        let found = stretches(len, sc(4).max(1), NONE, |p| if vert() { hit(hwnd, across / 2, p) } else { hit(hwnd, p, across / 2) });
        Some(found.into_iter().filter_map(|(key, from, to)| {
            let name = popups::tip_text(key);
            if name.is_empty() { return None; }
            let rect = if vert() { RECT { left: 0, top: from, right: across, bottom: to } } else { RECT { left: from, top: 0, right: to, bottom: across } };
            let open = (1..SHOWN).contains(&key) && BTNS.with_borrow(|b| b.get(key as usize).is_some_and(|b| !b.wins.is_empty()));
            let value = if open { t!("Открыто", "Open", pt: "Aberto", es: "Abierto", zh: "已打开", tw: "已開啟") } else { "" };
            Some(Item::new(key, Role::Button, name, rect).value(value))
        }).collect())
    }
}

/// More buttons than any bar has: above it no key is a window's button.
const SHOWN: i32 = 10_000;

unsafe fn bar_act(hwnd: HWND, key: i32, act: Act) {
    if act != Act::Press { return; }
    hide_tip(hwnd);
    thumbs::hide_preview();
    if fly::any_open() && key != 0 { fly::close(); }
    click(key, true, false);
    InvalidateRect(hwnd, null(), 0);
}

#[test]
fn a_bar_is_told_part_by_part() {
    // air, a wide button, one right after it, air, and the first one's key once more (Start reaches the corner)
    let at = |p: i32| match p { 10..=49 => 1, 50..=69 => 2, 90..=99 => 1, _ => NONE };
    assert_eq!(stretches(100, 2, NONE, at), [(1, 10, 50), (2, 50, 70)]);
    assert_eq!(stretches(0, 0, NONE, at), []);
}
