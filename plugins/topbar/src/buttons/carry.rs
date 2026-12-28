//! A button held and dragged along the bar: it lifts, the others make room, and the drop keeps the place. A running app
//! dropped among the pins is pinned there. Esc or the right button puts everything back.

use super::*;

/// What a drag changes, as it was when the button was pressed.
struct Before { apps: Vec<DragButton>, system: Vec<i32>, corner: corner::Order, power: u32, at: u64 }

thread_local! {
    static BEFORE: RefCell<Option<Before>> = const { RefCell::new(None) };
    static PINS_HERE: Cell<bool> = const { Cell::new(false) }; // a drop now would pin the app
    static TOLD: Cell<Option<i32>> = const { Cell::new(None) }; // the button whose "drop to pin" tip shows
}

/// What a press on `h` takes hold of: an app's button, or a system item that may be moved.
pub(crate) fn key_at(h: i32) -> Option<DragButton> {
    button_key(h).or_else(|| lead::movable(h).then_some(DragButton::System(h))).or_else(|| corner::movable(h).then_some(DragButton::Corner(h)))
}

/// The x along the bar, whichever way it stands.
fn axis(x: i32, y: i32) -> i32 {
    if vert() { y } else { x }
}

pub(crate) unsafe fn begin(hwnd: HWND, h: i32, button: DragButton, new_instance: bool, x: i32, y: i32) {
    let l = bar_layout(hwnd);
    let at = match button {
        DragButton::Corner(_) => corner::start_of(&l, h),
        _ => l.lead_pos(h).unwrap_or_else(|| l.btn_pos(h)),
    };
    GetAsyncKeyState(VK_ESCAPE as i32); // forgets an Esc from before the press
    BEFORE.set(Some(Before { apps: BUTTON_ORDER.with_borrow(Clone::clone), system: lead::order(), corner: corner::order(), power: opt(Opt::PowerOrder), at: now_ms() }));
    BUTTON_DRAG.set(Some(ButtonDrag { button, new_instance, start_x: x, start_y: y, moved: false, grab: (axis(x, y) - at).max(0), cur_x: axis(x, y) }));
    SetCapture(hwnd);
}

/// The pointer moved. True while a button follows it.
pub(crate) unsafe fn moving(hwnd: HWND, x: i32, y: i32) -> bool {
    let started = BUTTON_DRAG.with_borrow(|d| d.as_ref().map(|d| d.moved));
    let Some(started) = started else { return false };
    let h = if started { NONE } else { hit(hwnd, x, y) };
    let Some(from) = BUTTON_DRAG.with_borrow_mut(|d| d.as_mut()?.track(x, y, || key_at(h))) else { return false };
    let left = BUTTON_DRAG.with_borrow_mut(|d| d.as_mut().map_or(0, |d| { d.cur_x = axis(x, y); d.cur_x - d.grab }));
    if GetAsyncKeyState(VK_ESCAPE as i32) != 0 {
        cancel(hwnd);
        return true;
    }
    if !started { hide_tip(hwnd); }
    if !arrange::locked() {
        match &from {
            DragButton::System(key) => {
                let l = bar_layout(hwnd);
                if lead::carry(*key, left - l.x0, l.bw + l.gap) { second::invalidate(); }
            }
            DragButton::Corner(key) => {
                let l = bar_layout(hwnd);
                corner::note_places(&l);
                if corner::carry(&l, *key, axis(x, y)) { second::invalidate(); }
            }
            _ => {
                if let Some(to) = drag_target(hwnd, x, y) { reorder_buttons(from.clone(), to); }
                tell(hwnd, &from);
            }
        }
    }
    InvalidateRect(hwnd, null(), 0);
    true
}

/// The tip over the free slot that a drop pins the app.
unsafe fn tell(hwnd: HWND, key: &DragButton) {
    let moved = BEFORE.with_borrow(|b| b.as_ref().is_some_and(|b| BUTTON_ORDER.with_borrow(|o| *o != b.apps)));
    let pins = moved && BUTTON_ORDER.with_borrow(|o| pins_at(o, key));
    PINS_HERE.set(pins);
    let slot = pins.then(|| BTNS.with_borrow(|b| b.iter().take(primary_n()).position(|b| key_for_button(b).as_ref() == Some(key)))).flatten().map(|i| i as i32);
    if TOLD.replace(slot) == slot { return; }
    match slot {
        Some(i) => { show_tip(t!("Отпустите, чтобы закрепить здесь", "Drop to pin here", ar: "أفلت للتثبيت هنا", ja: "ドロップしてここにピン留め", pt: "Solte para fixar aqui", zh: "松开以固定到此处", cs: "Puštěním připnete sem", es: "Suelta para anclar aquí", de: "Loslassen, um hier anzuheften", fr: "Relâchez pour épingler ici", tr: "Buraya sabitlemek için bırakın", tw: "放開以釘選到這裡", ko: "놓으면 여기에 고정", uk: "Відпустіть, щоб закріпити тут", pl: "Upuść, aby przypiąć tutaj").into(), tip_cx(&bar_layout(hwnd), i), false); }
        None => hide_tip(hwnd),
    }
}

/// An app dropped where `key` stands in `order` becomes a pin: a running one that is first, right behind a pin, or has one behind it.
fn pins_at(order: &[DragButton], key: &DragButton) -> bool {
    let pin = |k: &DragButton| matches!(k, DragButton::Pin(_));
    let Some(at) = order.iter().position(|k| k == key).filter(|_| matches!(key, DragButton::Window(_))) else { return false };
    at == 0 || pin(&order[at - 1]) || order[at + 1..].iter().any(pin)
}

/// Whether the held app would be pinned if it were dropped now.
pub(crate) fn will_pin() -> bool { PINS_HERE.get() }

/// The button was let go. True when it took part in a press or a drag, so nothing else handles it.
pub(crate) unsafe fn drop_at(hwnd: HWND, x: i32, y: i32) -> bool {
    if BUTTON_DRAG.with_borrow(|d| d.is_none()) { return false; }
    if GetAsyncKeyState(VK_ESCAPE as i32) != 0 && BUTTON_DRAG.with_borrow(|d| d.as_ref().is_some_and(|d| d.moved)) {
        cancel(hwnd);
        return true;
    }
    if BUTTON_DRAG.with_borrow(|d| d.as_ref().is_some_and(|d| d.moved)) { moving(hwnd, x, y); }
    let Some(drag) = BUTTON_DRAG.take() else { return true };
    let since = BEFORE.take().map_or(0, |b| b.at);
    let pin = PINS_HERE.replace(false);
    if TOLD.take().is_some() { hide_tip(hwnd); }
    ReleaseCapture();
    if drag.moved {
        clear_toggle();
        if !arrange::locked() {
            match drag.button {
                DragButton::System(_) => lead::save(),
                DragButton::Corner(_) => corner::save(),
                DragButton::Window(w) if pin => pin_in_place(w as HWND),
                _ => save_button_order(),
            }
            second::invalidate();
        }
    } else {
        let h = hit(hwnd, x, y);
        if key_at(h).as_ref() == Some(&drag.button) {
            match drag.button {
                DragButton::System(_) | DragButton::Corner(_) => { fly::note_held_press(since); click(h, true, false); }
                button if drag.new_instance => { clear_toggle(); launch_instance(button); }
                _ => click(h, true, false),
            }
        }
    }
    InvalidateRect(hwnd, null(), 0);
    true
}

/// Pins the running app of `w` and gives the pin the button's place.
unsafe fn pin_in_place(w: HWND) {
    let old: Vec<Vec<u16>> = PINS.with_borrow(|p| p.iter().map(|p| p.lnk.clone()).collect());
    pin_running(w);
    let new = PINS.with_borrow(|p| p.iter().find(|p| !old.contains(&p.lnk)).map(|p| p.lnk.clone()));
    if let Some(lnk) = new {
        let (from, to) = (DragButton::Window(w as isize), DragButton::Pin(lnk));
        BUTTON_ORDER.with_borrow_mut(|o| take_place(o, &from, &to));
        SLIDE.with_borrow_mut(|v| v.iter_mut().filter(|s| s.0 == from).for_each(|s| s.0 = to.clone())); // it stays under the pointer's last place
        sort_pins();
    }
    save_button_order(); // also when it was pinned already or could not be: the drop still moved it
    refresh_buttons();
}

fn take_place(order: &mut Vec<DragButton>, from: &DragButton, to: &DragButton) {
    order.retain(|k| k != to);
    if let Some(slot) = order.iter_mut().find(|k| *k == from) { *slot = to.clone(); }
}

/// Lets go without keeping anything: every button goes back to where it was at the press.
pub(crate) unsafe fn cancel(hwnd: HWND) {
    if BUTTON_DRAG.take().is_none() { return; }
    PINS_HERE.set(false);
    TOLD.set(None);
    hide_tip(hwnd);
    if let Some(before) = BEFORE.take() {
        BUTTON_ORDER.set(before.apps);
        lead::set_order(before.system);
        corner::set_order(before.corner);
        if opt(Opt::PowerOrder) != before.power { set_opt(Opt::PowerOrder, before.power); }
        sort_pins();
        refresh_buttons();
        second::invalidate();
    }
    clear_toggle();
    if GetCapture() == hwnd { ReleaseCapture(); }
    InvalidateRect(hwnd, null(), 0);
}

/// The capture went to another window: what was moved so far stays.
pub(crate) unsafe fn lost(hwnd: HWND) {
    BEFORE.take();
    PINS_HERE.set(false);
    if TOLD.take().is_some() { hide_tip(hwnd); }
    match BUTTON_DRAG.take() {
        Some(ButtonDrag { button: DragButton::System(_), moved: true, .. }) => lead::save(),
        Some(ButtonDrag { button: DragButton::Corner(_), moved: true, .. }) => corner::save(),
        Some(d) if d.moved => save_button_order(),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DragButton::{Pin, System, Window};

    #[test]
    fn a_running_app_is_pinned_only_among_the_pins() {
        let (a, b) = (Pin(vec![1]), Pin(vec![2]));
        let row = |k: &[&DragButton]| k.iter().map(|&k| k.clone()).collect::<Vec<_>>();
        let w = Window(7);
        assert!(pins_at(&row(&[&w, &a, &b]), &w));
        assert!(pins_at(&row(&[&a, &w, &b]), &w));
        assert!(pins_at(&row(&[&a, &b, &w, &Window(8)]), &w));
        assert!(!pins_at(&row(&[&a, &b, &Window(8), &w]), &w));
        assert!(!pins_at(&row(&[&a, &b]), &a)); // it is pinned already
        assert!(!pins_at(&row(&[&a, &b]), &w)); // it closed meanwhile
        assert!(!pins_at(&row(&[&a]), &System(SEARCH)));
    }

    #[test]
    fn a_new_pin_takes_the_buttons_place() {
        let mut order = vec![Pin(vec![1]), Window(7), Pin(vec![2]), Pin(vec![3])];
        take_place(&mut order, &Window(7), &Pin(vec![3]));
        assert!(order == [Pin(vec![1]), Pin(vec![3]), Pin(vec![2])]);
    }
}
