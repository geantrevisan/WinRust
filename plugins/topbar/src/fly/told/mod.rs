//! What a screen reader is told about the open panel (see `winrust_common::a11y`): everything one can click, from top to
//! bottom, under the name it is drawn with (`names.rs`). A press is the click the mouse would make in the middle of it.

use super::*;
use winrust_common::a11y::{self, Act as Ask, Item, Role, Source, State};

mod names;

const SOURCE: Source = Source { items, act };
/// The text at the top of what is no button: the menu's header, the search field.
const HEAD: i32 = -2;

thread_local! {
    static IDS: RefCell<Vec<Act>> = const { RefCell::new(Vec::new()) }; // an item's id is its action's place here
    static AT: Cell<Option<Act>> = const { Cell::new(None) }; // what the reader was last told the keyboard is on
}

pub(super) unsafe fn message(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    a11y::message(hw, msg, wp, lp, &SOURCE)
}

/// The number of `a`, the same for as long as the program runs.
fn id_of(a: Act) -> i32 {
    IDS.with_borrow_mut(|v| {
        let i = v.iter().position(|x| *x == a).unwrap_or_else(|| { v.push(a); v.len() - 1 });
        i as i32
    })
}

/// Covers its panel only to take the clicks beside a card, or is the card itself: nothing to tell.
fn silent(a: Act) -> bool {
    matches!(a, Act::StartScroll | Act::PinGroupBackdrop | Act::PinGroupCard | Act::PowerMenuClose)
}

/// What can be clicked now: whatever lies under an open card or menu is left out.
fn seen(k: Kind) -> Vec<(RECT, Act)> {
    let mut v = if k == Kind::Cal { calendar::hits() } else { rects(k) };
    if let Some(i) = v.iter().rposition(|(_, a)| matches!(a, Act::PinGroupBackdrop | Act::PowerMenuClose)) { v.drain(..=i); }
    if CTX.with_borrow(Option::is_some) { v.retain(|(_, a)| matches!(a, Act::Ctx(_))); }
    v.retain(|(r, a)| !silent(*a) && r.right > r.left && r.bottom > r.top);
    v
}

/// What the keyboard is on in panel `k`.
fn keyed(k: Kind) -> Option<Act> {
    match k {
        Kind::Start if crate::start_mac() => Some(enter_target(FH.get())),
        Kind::Start if !CHOSEN.get() && QUERY.with_borrow(String::is_empty) => None,
        Kind::Start => {
            let pins = if crate::start_win7() { win7_rows().0 } else { visible_pin_count(QUERY.with_borrow(String::is_empty)) };
            Some(SEL.get().checked_sub(pins).map_or(Act::PinItem(SEL.get()), Act::App))
        }
        _ => OVER.get(),
    }
}

fn items(hw: HWND) -> Option<Vec<Item>> {
    let k = FLY.get().filter(|_| hw == FH.get())?;
    let on = keyed(k);
    let names = unsafe { names::Names::now(k) };
    let mut v: Vec<Item> = heading(k).into_iter().collect();
    v.extend(seen(k).into_iter().filter_map(|(rc, a)| {
        let (role, name, value, state) = unsafe { names.of(a) }?;
        Some(Item::new(id_of(a), role, name, rc).value(value).state(state).focused(on == Some(a)))
    }));
    Some(v)
}

fn heading(k: Kind) -> Option<Item> {
    let (w, _) = size(k);
    match k {
        Kind::Menu if MHEAD_ACT.with_borrow(Option::is_none) => MHEAD.with_borrow(|h| {
            h.as_ref().map(|(_, _, title, sub)| Item::new(HEAD, Role::Heading, title.as_str(), menu_head_rect(w)).value(sub.as_str()))
        }),
        Kind::Start => QUERY.with_borrow(|q| (!q.is_empty()).then(|| {
            Item::new(HEAD, Role::Text, t!("Поиск", "Search", pt: "Pesquisa", es: "Búsqueda", zh: "搜索", tw: "搜尋"), r(0, 0, w, list_y())).value(q.as_str())
        })),
        _ => None,
    }
}

/// A point where a click reaches `a`, not a button that lies on it.
fn point(k: Kind, rc: RECT, a: Act) -> Option<(i32, i32)> {
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    [(2, 2), (1, 2), (3, 2), (2, 1), (2, 3), (1, 1), (3, 3)].iter()
        .map(|&(x, y)| (rc.left + w * x / 4, rc.top + h * y / 4))
        .find(|&(x, y)| act_at(k, x, y).is_some_and(|(_, at)| at == a))
}

unsafe fn act(hw: HWND, id: i32, ask: Ask) {
    let Some(k) = FLY.get().filter(|_| hw == FH.get()) else { return };
    let Some(a) = IDS.with_borrow(|v| usize::try_from(id).ok().and_then(|i| v.get(i).copied())) else { return };
    match ask {
        Ask::Level(v) => {
            let v = (v * 100.0).round() as i32;
            match a {
                Act::VolSlide => set_volume(v),
                Act::BrightSlide => {
                    BRIGHT.set(v.max(1)); // never 0: a black screen
                    set_brightness(v.max(1));
                }
                Act::AppSlide(id) => {
                    let now = mixer::MIXER_APPS.with_borrow(|x| x.iter().find(|x| x.id == id).map(|x| crate::slider::shown_volume((x.vol, x.muted))));
                    if let Some(now) = now { mixer::step_app(id, v - now); }
                }
                _ => {}
            }
            invalidate();
        }
        Ask::Press => {
            let Some((x, y)) = seen(k).into_iter().find(|s| s.1 == a).and_then(|(rc, a)| point(k, rc, a)) else { return };
            let at = (y as LPARAM & 0xFFFF) << 16 | (x as LPARAM & 0xFFFF);
            SendMessageW(hw, WM_LBUTTONDOWN, 1, at);
            // the first half may have closed the panel, or put another in its place
            if FH.get() == hw && FLY.get() == Some(k) { SendMessageW(hw, WM_LBUTTONUP, 0, at); }
        }
        Ask::Focus => {}
    }
}

/// After a key: the reader says what the keyboard is on now.
pub(super) fn follow(hw: HWND) {
    let Some(k) = FLY.get().filter(|_| hw == FH.get()) else { return };
    let now = keyed(k);
    if AT.replace(now) != now && let Some(a) = now { a11y::focus_moved(hw, id_of(a)); }
}

#[test]
fn ids_stay_and_the_covering_parts_are_silent() {
    let (a, b) = (id_of(Act::Net(3)), id_of(Act::BtDev(3)));
    assert!(a != b && a == id_of(Act::Net(3)));
    assert!(silent(Act::PinGroupBackdrop) && !silent(Act::Mute));
}
