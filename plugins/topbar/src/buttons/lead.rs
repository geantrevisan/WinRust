//! The system items in front of the apps (Start, Search, Task View, Recycle Bin, the gear): which show, and in what order.
//! The user drags them into it; `topbar-system-order.txt` keeps it, one name per line.

use super::*;

/// The items and their names in the file, in the order they stand by default.
const ITEMS: [(&str, i32); 5] = [("gear", GEAR), ("search", SEARCH), ("taskview", TASKVIEW), ("trash", TRASH), ("start", START)];
/// Start's hit id: button 0 of the row.
pub(crate) const START: i32 = 0;

thread_local! {
    static ORDER: RefCell<Option<Vec<i32>>> = const { RefCell::new(None) };
    static SLIDES: RefCell<Vec<(i32, f32)>> = const { RefCell::new(Vec::new()) }; // where each was last drawn
}

fn file() -> PathBuf {
    appdata_file("topbar-system-order.txt")
}

fn parse(text: &str) -> Vec<i32> { parse_order(text, &ITEMS) }

/// The order that a file with a name per line gives `items`. An item it does not name follows the one it follows by default.
pub(super) fn parse_order(text: &str, items: &[(&str, i32)]) -> Vec<i32> {
    let names: Vec<&str> = items.iter().map(|i| i.0).collect();
    winrust_common::corner::parse(text, &names).into_iter().map(|i| items[i].1).collect()
}

/// "Start before Search and Task View" puts Start first; without it a Start that the file has first goes last.
fn with_start(mut order: Vec<i32>, first: bool) -> Vec<i32> {
    let at = order.iter().position(|&k| k == START).unwrap_or(0);
    if first != (at == 0) {
        order.retain(|&k| k != START);
        order.insert(if first { 0 } else { order.len() }, START);
    }
    order
}

/// Every item in its order, the hidden ones too.
pub(crate) fn order() -> Vec<i32> {
    let saved = ORDER.with_borrow_mut(|o| o.get_or_insert_with(|| parse(&std::fs::read_to_string(file()).unwrap_or_default())).clone());
    with_start(saved, opt(Opt::StartFirst) != 0)
}

/// Takes `order` for this session; `save` writes it.
pub(crate) fn set_order(order: Vec<i32>) {
    let first = order.iter().find(|&&k| slots_of(k) > 0) == Some(&START);
    if (opt(Opt::StartFirst) != 0) != first { set_opt(Opt::StartFirst, first as u32); }
    ORDER.set(Some(order));
}

pub(crate) fn save() {
    let text: String = order().iter().filter_map(|k| ITEMS.iter().find(|i| i.1 == *k)).map(|(name, _)| format!("{name}\n")).collect();
    let _ = std::fs::write(file(), text);
}

pub(crate) fn reset() {
    ORDER.set(None);
    let _ = std::fs::remove_file(file());
}

/// The slots an item takes in the row, 0 for one that is hidden or stands elsewhere.
fn slots_of(key: i32) -> i32 {
    match key {
        START => i32::from(!i18n::style::start_left()),
        SEARCH => search_slots() as i32,
        TASKVIEW => i32::from(opt(Opt::NoTaskView) == 0),
        TRASH => i32::from(opt(Opt::RecycleBin) != 0),
        GEAR => i32::from(gear_on_bar()),
        _ => 0,
    }
}

/// The row's items with the slots each takes. The Oxid dock lays its own out (`mac`).
fn row() -> Vec<(i32, i32)> {
    if win7() {
        // Windows 7: the tools sit behind one dropdown button next to Start; none of them takes a bar slot
        let mut row = vec![(START, slots_of(START)), (TOOLS, i32::from(!tools_keys().is_empty()))];
        if opt(Opt::StartFirst) == 0 { row.reverse(); }
        return row;
    }
    if mac_dock() { return vec![(START, slots_of(START))]; }
    order().into_iter().map(|k| (k, slots_of(k))).filter(|i| i.1 > 0).collect()
}

/// The buttons that share the row with Start and the apps, once for each slot, without the hidden ones (#277).
pub(crate) fn lead_keys() -> Vec<i32> {
    row().into_iter().filter(|i| i.0 != START).flat_map(|(k, n)| std::iter::repeat_n(k, n as usize)).collect()
}

/// How many of `lead_keys` stand before Start; None with Start in the screen's corner, out of the row.
pub(crate) fn start_slot() -> Option<i32> {
    (!i18n::style::start_left()).then(|| row().iter().take_while(|i| i.0 != START).map(|i| i.1).sum())
}

/// Start stands before Search, on every monitor's bar.
pub(crate) fn start_before_search() -> bool {
    order().into_iter().find(|&k| k == START || k == SEARCH) == Some(START)
}

/// The item under a pointer that may be dragged: the bar's own row, unlocked.
pub(crate) fn movable(h: i32) -> bool {
    !win7() && !mac_dock() && !arrange::locked() && ITEMS.iter().any(|i| i.1 == h) && slots_of(h) > 0
}

/// How many of the others, `widths` in slots, stand before an item whose start is `left` slots into the row: an item
/// passes another one half way over it, whatever their widths are.
fn place_of(widths: &[i32], left: f32) -> usize {
    let mut x = 0.0;
    widths.iter().take_while(|&&w| { let middle = x + w as f32 / 2.0; x += w as f32; middle < left }).count()
}

/// `order` with `key` moved before the `at`-th of the shown `others`. The hidden items keep their neighbours: only the place
/// among the shown ones counts.
pub(super) fn reinsert(order: &[i32], key: i32, others: &[i32], at: usize) -> Vec<i32> {
    let mut new: Vec<i32> = order.iter().copied().filter(|&k| k != key).collect();
    let to = match others.get(at) {
        Some(next) => new.iter().position(|k| k == next),
        None => others.last().and_then(|last| new.iter().position(|k| k == last)).map(|i| i + 1),
    };
    new.insert(to.unwrap_or(0), key);
    new
}

/// Puts `key` where its start, `left` px into the row of slots `step` px long, belongs. True when that moved it.
pub(crate) fn carry(key: i32, left: i32, step: i32) -> bool {
    let others: Vec<(i32, i32)> = row().into_iter().filter(|i| i.0 != key).collect();
    let at = place_of(&others.iter().map(|i| i.1).collect::<Vec<_>>(), left as f32 / step.max(1) as f32);
    let old = order();
    let new = reinsert(&old, key, &others.iter().map(|i| i.0).collect::<Vec<_>>(), at);
    if new == old { return false; }
    set_order(new);
    true
}

/// Where `key` is drawn now: on its way to `target`, or under the pointer that holds it. The second value: it is held.
pub(crate) fn drawn_at(l: &Layout, key: i32, target: i32) -> (i32, bool) {
    let held = BUTTON_DRAG.with_borrow(|d| d.as_ref().filter(|d| d.moved && d.button == DragButton::System(key)).map(|d| d.cur_x - d.grab));
    let Some(x) = held else { return (super::drag::glide(&SLIDES, &key, target), false) };
    let (row, own) = (l.lead + 1, slots_of(key).max(1));
    let x = x.clamp(l.x0, l.x0 + (row - own).max(0) * (l.bw + l.gap));
    SLIDES.with_borrow_mut(|v| match v.iter_mut().find(|s| s.0 == key) { Some(s) => s.1 = x as f32, None => v.push((key, x as f32)) }); // dropped, it glides from here
    (x, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_partial_file_keeps_every_item() {
        assert_eq!(parse(""), [GEAR, SEARCH, TASKVIEW, TRASH, START]);
        assert_eq!(parse("start\nsearch\nstart\nnonsense\n"), [GEAR, START, SEARCH, TASKVIEW, TRASH]);
        assert_eq!(parse("trash\r\nstart\r\ngear\r\nsearch\r\ntaskview\r\n"), [TRASH, START, GEAR, SEARCH, TASKVIEW]);
    }

    #[test]
    fn the_start_first_setting_wins_over_the_file() {
        assert_eq!(with_start(vec![GEAR, START, SEARCH], true), [START, GEAR, SEARCH]);
        assert_eq!(with_start(vec![GEAR, START, SEARCH], false), [GEAR, START, SEARCH]);
        assert_eq!(with_start(vec![START, GEAR, SEARCH], false), [GEAR, SEARCH, START]);
        assert_eq!(with_start(vec![START, GEAR, SEARCH], true), [START, GEAR, SEARCH]);
    }

    #[test]
    fn an_item_passes_another_half_way() {
        assert_eq!(place_of(&[1, 1, 1], 0.0), 0);
        assert_eq!(place_of(&[1, 1, 1], 0.5), 0);
        assert_eq!(place_of(&[1, 1, 1], 0.6), 1);
        assert_eq!(place_of(&[1, 1, 1], 9.0), 3);
        // the wide search field: passed at its own half, and it does not jump back once passed
        assert_eq!(place_of(&[4, 1], 1.9), 0);
        assert_eq!(place_of(&[4, 1], 2.1), 1);
        assert_eq!(place_of(&[], 3.0), 0);
    }
}
