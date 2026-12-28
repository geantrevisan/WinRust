//! The corner with the clock: which group stands where, and the order of the symbols in the system group. The user drags
//! them into it; `topbar-corner-order.txt` keeps it, one name per line. The Oxid dock lays its corner out by itself (`mac`).

use super::*;
use winrust_common::corner as names;

const fn named(names: [&'static str; 5], keys: [i32; 5]) -> [(&'static str, i32); 5] {
    [(names[0], keys[0]), (names[1], keys[1]), (names[2], keys[2]), (names[3], keys[3]), (names[4], keys[4])]
}

/// The groups' names in the file and the hit id each goes by, in the order they stand by default.
const GROUPS: [(&str, i32); 5] = named(names::GROUPS, [TAPP, CPU_METER, SYS_GRP, POW_S, CLOCK]);
/// The symbols of the system group.
const SYMBOLS: [(&str, i32); 5] = named(names::SYMBOLS, [LANG, WIFI_I, VOL_I, BAT_I, DEV_I]);
const POWER_ORDERS: [[i32; 3]; 6] = [[POW_R, POW_H, POW_S], [POW_R, POW_S, POW_H], [POW_H, POW_R, POW_S], [POW_H, POW_S, POW_R], [POW_S, POW_H, POW_R], [POW_S, POW_R, POW_H]];

pub(crate) type Order = (Vec<i32>, Vec<i32>);

thread_local! {
    static ORDER: RefCell<Option<Order>> = const { RefCell::new(None) };
    static SLIDES: RefCell<Vec<(i32, f32)>> = const { RefCell::new(Vec::new()) }; // where each group was last drawn, and each symbol in its group
    static SYSTEM_AT: Cell<i32> = const { Cell::new(0) }; // where the main bar's system group is drawn during a drag
    static MOVING: Cell<bool> = const { Cell::new(false) }; // a drag is on, or what it moved has not arrived yet
}

fn file() -> PathBuf {
    appdata_file(names::FILE)
}

fn read(text: &str) -> Order {
    (super::lead::parse_order(text, &GROUPS), super::lead::parse_order(text, &SYMBOLS))
}

pub(crate) fn order() -> Order {
    ORDER.with_borrow_mut(|o| o.get_or_insert_with(|| read(&std::fs::read_to_string(file()).unwrap_or_default())).clone())
}

pub(super) fn set_order(order: Order) {
    ORDER.set(Some(order));
}

pub(super) fn save() {
    let (groups, symbols) = order();
    let name = |k: &i32| GROUPS.iter().chain(&SYMBOLS).find(|i| i.1 == *k).map(|i| format!("{}\n", i.0));
    let _ = std::fs::write(file(), groups.iter().chain(&symbols).filter_map(name).collect::<String>());
}

/// WinRust Settings may have written the file.
pub(crate) fn reload() {
    ORDER.set(None);
}

pub(crate) fn reset() {
    reload();
    let _ = std::fs::remove_file(file());
}

/// Puts the groups, `width` px each, side by side up to `end`; `air` px are kept behind the system group and the power buttons.
fn place(order: &[i32], end: i32, air: i32, width: impl Fn(i32) -> i32) -> Vec<(i32, (i32, i32))> {
    let mut x = end;
    let mut spans: Vec<_> = order.iter().rev().enumerate().map(|(i, &key)| {
        let w = width(key);
        if i > 0 && (key == SYS_GRP || key == POW_S && w > 0) { x -= air; }
        x -= w;
        (key, (x, x + w))
    }).collect();
    spans.reverse();
    spans
}

/// The groups of a bar whose corner ends at `end`: `apps` px of tray icons, the clock, …
pub(super) fn spans(end: i32, apps: i32) -> Vec<(i32, (i32, i32))> {
    place(&order().0, end, sc(4), |key| match key {
        TAPP => apps,
        CPU_METER => widgets::width() + argus::width(),
        SYS_GRP => sys_w(),
        CLOCK => clock_w(),
        _ => sc(32) * power_keys().len() as i32,
    })
}

/// The shown symbols of the system group in their order: hit id, start and length in px.
pub(crate) fn symbols() -> Vec<(i32, i32, i32)> {
    let mut x = 0;
    order().1.into_iter().filter_map(|key| {
        let w = match key {
            LANG => sc(lang_slot()),
            WIFI_I => sc(net_slot()),
            VOL_I => sc(vol_slot()),
            BAT_I => sc(bat_slot()),
            _ if vert() => 0,
            _ => sc(dev_slot()) * devbat::list().len() as i32,
        };
        let at = x;
        x += w;
        (w > 0).then_some((key, at, w))
    }).collect()
}

/// `symbols` as this frame draws them: on their way to their places, the held one under the pointer.
pub(crate) fn drawn_symbols() -> Vec<(i32, i32, i32)> {
    let mut all = symbols();
    if !MOVING.get() { return all; }
    let width = all.last().map_or(0, |s| s.1 + s.2);
    let held = held();
    for s in &mut all {
        s.1 = match held.filter(|h| h.0 == s.0) {
            Some((_, x)) => put(s.0, (x - SYSTEM_AT.get()).clamp(0, (width - s.2).max(0))),
            None => super::drag::glide(&SLIDES, &s.0, s.1),
        };
    }
    all.sort_by_key(|s| held.is_some_and(|h| h.0 == s.0)); // the held one over the others
    all
}

pub(crate) fn system_center(h: i32) -> i32 {
    symbols().iter().find(|s| s.0 == h).map_or(0, |s| s.1 + s.2 / 2)
}

/// The symbol `d` px into the group. The last battery also takes the air behind it.
pub(crate) fn system_hit(d: i32) -> i32 {
    let all = symbols();
    all.iter().find(|s| d < s.1 + s.2).or(all.last().filter(|s| matches!(s.0, BAT_I | DEV_I))).map_or(NONE, |s| s.0)
}

/// The group that `h` stands in.
fn group_of(h: i32) -> Option<i32> {
    match h {
        LANG | WIFI_I | VOL_I | BAT_I | DEV_I => Some(SYS_GRP),
        POW_R | POW_S | POW_H | KEYB => Some(POW_S),
        CLOCK | CPU_METER => Some(h),
        _ => None,
    }
}

/// The item under a pointer that may be dragged to another place.
pub(super) fn movable(h: i32) -> bool {
    group_of(h).is_some() && !mac_dock() && !arrange::locked()
}

fn span(l: &Layout, group: i32) -> (i32, i32) {
    match group {
        TAPP => l.apps,
        CPU_METER => l.wid,
        SYS_GRP => l.sys,
        CLOCK => l.clock,
        _ => l.power,
    }
}

/// Where `h` starts along the bar.
pub(super) fn start_of(l: &Layout, h: i32) -> i32 {
    let Some(group) = group_of(h) else { return 0 };
    span(l, group).0 + symbols().iter().find(|s| s.0 == h).map_or(0, |s| s.1)
}

/// How many of the `others` (start, end) the pointer at `x` has passed: each at its middle.
fn passed(others: &[(i32, i32)], x: i32) -> usize {
    others.iter().take_while(|s| (s.0 + s.1) / 2 < x).count()
}

/// The pointer at `x` carries `h`: inside its group it changes places there, outside it takes the group along. True when
/// something moved.
pub(crate) fn carry(l: &Layout, h: i32, x: i32) -> bool {
    let Some(group) = group_of(h) else { return false };
    MOVING.set(true);
    let (from, to) = span(l, group);
    let inside = x >= from - sc(12) && x < to + sc(12);
    let old = order();
    let mut new = old.clone();
    if inside && group == SYS_GRP {
        let others: Vec<_> = symbols().into_iter().filter(|s| s.0 != h).collect();
        let at = passed(&others.iter().map(|s| (from + s.1, from + s.1 + s.2)).collect::<Vec<_>>(), x);
        new.1 = super::lead::reinsert(&old.1, h, &others.iter().map(|s| s.0).collect::<Vec<_>>(), at);
    } else if inside && group == POW_S {
        return carry_power(h, (x - from) / sc(32).max(1));
    } else {
        let others: Vec<_> = old.0.iter().copied().filter(|&k| k != group).map(|k| (k, span(l, k))).filter(|s| s.1.1 > s.1.0).collect();
        let at = passed(&others.iter().map(|s| s.1).collect::<Vec<_>>(), x);
        new.0 = super::lead::reinsert(&old.0, group, &others.iter().map(|s| s.0).collect::<Vec<_>>(), at);
    }
    if new == old { return false; }
    set_order(new);
    true
}

/// The power buttons keep their own setting: `slot` among the shown ones, the keyboard first.
fn carry_power(h: i32, slot: i32) -> bool {
    if h == KEYB { return false; }
    let keys: Vec<i32> = power_keys().into_iter().filter(|&k| k != KEYB).collect();
    let slot = (slot - i32::from(opt(Opt::Keyboard) != 0)).clamp(0, keys.len().max(1) as i32 - 1) as usize;
    if keys.get(slot).is_none_or(|&k| k == h) { return false; }
    let others: Vec<i32> = keys.iter().copied().filter(|&k| k != h).collect();
    let new = super::lead::reinsert(&POWER_ORDERS[opt(Opt::PowerOrder).min(5) as usize], h, &others, slot);
    let Some(i) = POWER_ORDERS.iter().position(|o| o[..] == new[..]) else { return false };
    set_opt(Opt::PowerOrder, i as u32);
    true
}

/// The dragged item: its hit id and where the pointer puts its start.
fn held() -> Option<(i32, i32)> {
    BUTTON_DRAG.with_borrow(|d| match d.as_ref().filter(|d| d.moved)? {
        ButtonDrag { button: DragButton::Corner(h), cur_x, grab, .. } => Some((*h, cur_x - grab)),
        _ => None,
    })
}

/// `l` as this frame draws it: during a drag and shortly after the groups are on their way to their places, and the held
/// one is under the pointer.
pub(crate) fn in_motion(mut l: Layout) -> Layout {
    if !MOVING.get() { return l; }
    let held = held();
    let mut settled = held.is_none();
    let whole = held.filter(|h| !matches!(group_of(h.0), Some(SYS_GRP | POW_S)));
    let (first, end) = (l.corner, l.corner_end);
    for (_, group) in GROUPS {
        let (at, to) = span(&l, group);
        let x = match whole {
            Some((h, x)) if group_of(h) == Some(group) => put(group, x.clamp(first, (end - (to - at)).max(first))),
            _ => super::drag::glide(&SLIDES, &group, at),
        };
        settled &= x == at;
        let moved = (x, x + to - at);
        match group {
            TAPP => l.apps = moved,
            CPU_METER => l.wid = moved,
            SYS_GRP => l.sys = moved,
            CLOCK => l.clock = moved,
            _ => l.power = moved,
        }
    }
    SYSTEM_AT.set(l.sys.0);
    settled &= symbols().iter().all(|s| SLIDES.with_borrow(|v| v.iter().find(|p| p.0 == s.0).is_none_or(|p| p.1 as i32 == s.1)));
    if settled {
        MOVING.set(false);
        SLIDES.with_borrow_mut(Vec::clear);
    }
    l
}

fn put(key: i32, x: i32) -> i32 {
    SLIDES.with_borrow_mut(|v| match v.iter_mut().find(|s| s.0 == key) { Some(s) => s.1 = x as f32, None => v.push((key, x as f32)) });
    x
}

/// Before the first move: everything starts gliding from where it stands.
pub(super) fn note_places(l: &Layout) {
    if MOVING.get() { return; }
    for (_, group) in GROUPS { put(group, span(l, group).0); }
    for (key, at, _) in symbols() { put(key, at); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_may_be_partial_or_old() {
        assert_eq!(read(""), (vec![TAPP, CPU_METER, SYS_GRP, POW_S, CLOCK], vec![LANG, WIFI_I, VOL_I, BAT_I, DEV_I]));
        assert_eq!(read("clock\nsound\n").0, [TAPP, CPU_METER, SYS_GRP, POW_S, CLOCK], "an item the file lacks follows the one before it");
        assert_eq!(read("clock\nicons\nwidgets\nsystem\npower\nsound\nlanguage\nnetwork\nbattery\ndevices\n"), (vec![CLOCK, TAPP, CPU_METER, SYS_GRP, POW_S], vec![VOL_I, LANG, WIFI_I, BAT_I, DEV_I]));
    }

    #[test]
    fn groups_stand_side_by_side_in_any_order() {
        let width = |k| match k { TAPP => 48, CPU_METER => 0, SYS_GRP => 100, POW_S => 96, _ => 80 };
        let usual = place(&[TAPP, CPU_METER, SYS_GRP, POW_S, CLOCK], 1000, 4, width);
        assert_eq!(usual, [(TAPP, (668, 716)), (CPU_METER, (716, 716)), (SYS_GRP, (716, 816)), (POW_S, (820, 916)), (CLOCK, (920, 1000))]);
        let turned = place(&[CLOCK, TAPP, SYS_GRP, CPU_METER, POW_S], 1000, 4, width);
        assert_eq!(turned.last(), Some(&(POW_S, (904, 1000))), "nothing behind the last one");
        assert!(turned.windows(2).all(|w| w[0].1.1 <= w[1].1.0));
        // no power buttons: the system group keeps its distance from the clock, as before
        let none = place(&[TAPP, CPU_METER, SYS_GRP, POW_S, CLOCK], 1000, 4, |k| if k == POW_S { 0 } else { width(k) });
        assert_eq!((none[2].1, none[3].1), ((816, 916), (920, 920)));
    }

    #[test]
    fn an_item_is_passed_at_its_middle() {
        let others = [(0, 40), (40, 140)];
        assert_eq!([passed(&others, 10), passed(&others, 21), passed(&others, 90), passed(&others, 91)], [0, 1, 1, 2]);
    }
}
