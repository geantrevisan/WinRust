//! The order of what stands in the bar's corner beside the clock (`%APPDATA%\topbar-corner-order.txt`, one name per line).
//! Shared by `topbar`, where the user drags the items, and `rust-settings`.

pub const FILE: &str = "topbar-corner-order.txt";
/// The groups, as they stand by default.
pub const GROUPS: [&str; 5] = ["icons", "widgets", "system", "power", "clock"];
/// The symbols inside the "system" group.
pub const SYMBOLS: [&str; 5] = ["language", "network", "sound", "battery", "devices"];

/// The order that a file with a name per line gives `names`, by their numbers. A name it lacks follows the one it follows
/// by default.
pub fn parse(text: &str, names: &[&str]) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::with_capacity(names.len());
    for i in text.lines().filter_map(|l| names.iter().position(|n| *n == l.trim())) {
        if !order.contains(&i) { order.push(i); }
    }
    for i in 0..names.len() {
        if order.contains(&i) { continue; }
        let after = (0..i).rev().find_map(|k| order.iter().position(|&x| x == k));
        order.insert(after.map_or(0, |at| at + 1), i);
    }
    order
}

/// The file's text for both orders.
pub fn text(groups: &[usize], symbols: &[usize]) -> String {
    let name = |names: &[&str; 5], i: &usize| names.get(*i).map(|n| format!("{n}\n"));
    groups.iter().filter_map(|i| name(&GROUPS, i)).chain(symbols.iter().filter_map(|i| name(&SYMBOLS, i))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_keeps_both_orders() {
        let text = text(&[4, 0, 1, 3, 2], &[1, 0, 2, 3, 4]);
        assert_eq!((parse(&text, &GROUPS), parse(&text, &SYMBOLS)), (vec![4, 0, 1, 3, 2], vec![1, 0, 2, 3, 4]));
    }

    #[test]
    fn a_missing_partial_or_damaged_file_keeps_every_item() {
        assert_eq!(parse("", &GROUPS), [0, 1, 2, 3, 4]);
        assert_eq!(parse("clock\r\nclock\nnonsense\nsystem\n", &GROUPS), [0, 1, 4, 2, 3]);
    }
}
