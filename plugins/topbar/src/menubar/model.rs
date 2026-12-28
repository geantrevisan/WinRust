//! The menu bar's arithmetic: which part stands where, and how the menus of other programs read. No Windows calls.

use super::meters::Meter;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Logo,
    App,
    Menu(usize), // a menu of the app itself, by its place in what `appmenus::titles` found
    Go,          // on the desktop: the user's folders
    Window,
    Meter(Meter),
    Network,
    Sound,
    Battery,
    Search,
    Clock,
}

impl Part {
    /// Moving along these with a menu open opens the next one, as menu bars do.
    pub(super) fn drops(self) -> bool {
        matches!(self, Part::Logo | Part::App | Part::Menu(_) | Part::Go | Part::Window)
    }
}

/// The parts at the right end, as they stand by default, and their names in the file that keeps another order.
pub(super) const RIGHT: [(Part, &str); 10] = [
    (Part::Meter(Meter::Cpu), "cpu"),
    (Part::Meter(Meter::Memory), "memory"),
    (Part::Meter(Meter::Gpu), "gpu"),
    (Part::Meter(Meter::Disk), "disk"),
    (Part::Meter(Meter::Traffic), "traffic"),
    (Part::Network, "network"),
    (Part::Sound, "sound"),
    (Part::Battery, "battery"),
    (Part::Search, "search"),
    (Part::Clock, "clock"),
];

/// `order` with `part` carried to where `x` is: past each neighbour whose middle it has crossed. None: it stays.
pub(super) fn carried(order: &[usize], spans: &[(Part, (i32, i32))], part: Part, x: i32) -> Option<Vec<usize>> {
    let place = |p: Part| order.iter().position(|&i| RIGHT[i].0 == p);
    let from = place(part)?;
    let over = spans.iter().filter(|s| s.0 != part).filter_map(|&(p, (a, b))| place(p).map(|at| (at, (a + b) / 2)));
    let to = over.filter(|&(at, mid)| if at < from { x < mid } else { x > mid }).map(|o| o.0);
    // the furthest one crossed; at most one side can match
    let to = to.max_by_key(|&at| at.abs_diff(from))?;
    let mut v = order.to_vec();
    let one = v.remove(from);
    v.insert(to, one);
    Some(v)
}

/// The strip's lower edge bounds the work area; one that is already lower stays.
pub(super) fn below(mon: [i32; 4], work: [i32; 4], h: i32) -> [i32; 4] {
    let top = work[1].max(mon[1] + h);
    if top < work[3] { [work[0], top, work[2], work[3]] } else { work }
}

/// Places the parts of `left` from the left and `right` up to the right end (part and width). What is on the left and would
/// reach the right group is left out, except for the first two: the system menu and the app's name.
pub(super) fn place(width: i32, edge: i32, left: &[(Part, i32)], right: &[(Part, i32)]) -> Vec<(Part, (i32, i32))> {
    let mut at = width - edge - right.iter().map(|p| p.1).sum::<i32>();
    let room = at;
    let mut v = Vec::with_capacity(left.len() + right.len());
    let mut x = edge;
    for (i, &(part, w)) in left.iter().enumerate() {
        if x + w > room && i > 1 { break; }
        v.push((part, (x, (x + w).min(room.max(x)))));
        x += w;
    }
    for &(part, w) in right {
        v.push((part, (at, at + w)));
        at += w;
    }
    v
}

pub(super) fn part_at(spans: &[(Part, (i32, i32))], x: i32) -> Option<Part> {
    spans.iter().find(|s| x >= s.1.0 && x < s.1.1).map(|s| s.0)
}

/// A menu text of a Windows program as it reads on the bar: without its mnemonic, the shortcut apart from it.
/// "&File" -> "File"; "Save &As...\tCtrl+S" -> ("Save As...", "Ctrl+S"); "ファイル(&F)" -> "ファイル".
pub(super) fn label(raw: &str) -> (String, String) {
    let (text, keys) = raw.split_once('\t').unwrap_or((raw, ""));
    let mut text = text.trim().to_string();
    if let Some(i) = text.find("(&") && text[i..].chars().nth(3) == Some(')') {
        let end = i + text[i..].char_indices().nth(4).map_or(text.len() - i, |c| c.0);
        text.replace_range(i..end, "");
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            if chars.peek() == Some(&'&') { out.push('&'); chars.next(); }
            continue;
        }
        out.push(c);
    }
    (out.trim().to_string(), keys.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_is_taken_once_from_the_top() {
        let mon = [0, 0, 1920, 1080];
        assert_eq!(below(mon, [0, 0, 1920, 1040], 28), [0, 28, 1920, 1040]);
        assert_eq!(below(mon, [0, 28, 1920, 1040], 28), [0, 28, 1920, 1040], "asked twice");
        assert_eq!(below(mon, [0, 60, 1920, 1040], 28), [0, 60, 1920, 1040], "another program's strip is taller");
        assert_eq!(below([-1920, -200, 0, 880], [-1920, -200, 0, 840], 28), [-1920, -172, 0, 840]);
    }

    #[test]
    fn menus_that_do_not_fit_are_left_out_and_the_clock_stays() {
        let left = [(Part::Logo, 40), (Part::App, 100), (Part::Menu(0), 60), (Part::Menu(1), 60), (Part::Window, 60)];
        let right = [(Part::Network, 30), (Part::Clock, 120)];
        let wide = place(800, 8, &left, &right);
        assert_eq!(wide.len(), 7);
        assert_eq!(wide.last(), Some(&(Part::Clock, (672, 792))));
        assert_eq!(part_at(&wide, 150), Some(Part::Menu(0)));
        assert_eq!(part_at(&wide, 500), None);
        let narrow = place(420, 8, &left, &right);
        assert!(narrow.iter().all(|s| s.0 != Part::Window && s.0 != Part::Menu(1)));
        assert!(narrow.windows(2).all(|w| w[0].1.1 <= w[1].1.0), "{narrow:?}");
    }

    #[test]
    fn a_carried_part_passes_the_middle_of_its_neighbour() {
        let order: Vec<usize> = (0..RIGHT.len()).collect();
        let (net, sound, clock) = (Part::Network, Part::Sound, Part::Clock);
        let spans = [(net, (100, 130)), (sound, (130, 160)), (clock, (160, 260))]; // the others are switched off
        assert_eq!(carried(&order, &spans, net, 140), None, "not past the middle yet");
        let v = carried(&order, &spans, net, 150).unwrap();
        assert_eq!(v, [0, 1, 2, 3, 4, 6, 5, 7, 8, 9]);
        assert_eq!(carried(&order, &spans, net, 230).unwrap().last(), Some(&5), "to the very end");
        assert_eq!(carried(&order, &spans, clock, 90).unwrap()[5..], [9, 5, 6, 7, 8]);
        assert_eq!(carried(&order, &spans, Part::Logo, 90), None);
    }

    #[test]
    fn program_menus_read_without_their_mnemonics() {
        assert_eq!(label("&File"), ("File".into(), "".into()));
        assert_eq!(label("Save &As...\tCtrl+Shift+S"), ("Save As...".into(), "Ctrl+Shift+S".into()));
        assert_eq!(label("ファイル(&F)"), ("ファイル".into(), "".into()));
        assert_eq!(label("Cut && Paste"), ("Cut & Paste".into(), "".into()));
        assert_eq!(label("Salvar (tudo)"), ("Salvar (tudo)".into(), "".into()));
        assert_eq!(label("(&"), ("(".into(), "".into()));
    }
}
