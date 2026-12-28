//! How the meters of the topbar's menu bar look, one by one: `%APPDATA%\topbar-menu-bar-meters.txt`, a line per meter,
//! `cpu show=2 width=40`. The line `all` holds for every meter that says nothing of its own. The bar draws them, WinRust
//! Settings and the bar's menu change them.

pub const FILE: &str = "topbar-menu-bar-meters.txt";
/// The meters, in the order of topbar's `Meter`.
pub const METERS: [&str; 5] = ["cpu", "memory", "gpu", "disk", "traffic"];
/// "The look's own colour": what a colour is until the user picks one.
pub const AUTO: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    /// 0 the number, 1 the graph, 2 both.
    Show,
    /// The meter's short name before it.
    Tag,
    /// The text's size, percent.
    Text,
    Bold,
    /// 0 bars, 1 a line, 2 a filled line, 3 a ring, 4 one column.
    Kind,
    /// The graph's width, px; its height, percent of the strip.
    Width, Height,
    /// Empty room at each side, px.
    Gap,
    /// COLORREFs of the graph and of the number, or `AUTO`.
    Color, Ink,
    /// The graph turns amber and red when the load is high.
    Alarm,
}
use Field::*;

pub const FIELDS: [Field; 11] = [Show, Tag, Text, Bold, Kind, Width, Height, Gap, Color, Ink, Alarm];
const LEN: usize = FIELDS.len();

impl Field {
    /// Its word in the file, what it is until set, and the values it may have.
    const fn spec(self) -> (&'static str, u32, u32, u32) {
        match self {
            Show => ("show", 0, 0, 2),
            Tag => ("name", 1, 0, 1),
            Text => ("text", 100, 70, 160),
            Bold => ("bold", 0, 0, 1),
            Kind => ("graph", 0, 0, 4),
            Width => ("width", 28, 12, 120),
            Height => ("height", 50, 30, 90),
            Gap => ("gap", 10, 2, 24),
            Color => ("color", AUTO, 0, 0xFF_FFFF),
            Ink => ("ink", AUTO, 0, 0xFF_FFFF),
            Alarm => ("alarm", 0, 0, 1),
        }
    }

    fn valid(self, v: u32) -> bool {
        let (_, start, least, most) = self.spec();
        v == start || (least..=most).contains(&v)
    }

    /// The value one `step` on, inside the range.
    pub fn moved(self, v: u32, step: i32) -> u32 {
        let (_, _, least, most) = self.spec();
        (v as i64 + step as i64).clamp(least as i64, most as i64) as u32
    }
}

/// The user's choices: of all meters, and of each.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Looks {
    all: [Option<u32>; LEN],
    each: [[Option<u32>; LEN]; METERS.len()],
}

impl Looks {
    pub fn parse(text: &str) -> Looks {
        let mut l = Looks::default();
        for line in text.trim_start_matches('\u{FEFF}').lines() {
            let mut words = line.split_whitespace();
            let Some(name) = words.next() else { continue };
            let meter = METERS.iter().position(|m| *m == name);
            if meter.is_none() && name != "all" { continue; }
            for (key, val) in words.filter_map(|w| w.split_once('=')) {
                let Some(f) = FIELDS.into_iter().find(|f| f.spec().0 == key) else { continue };
                let v = if matches!(f, Color | Ink) { crate::meter_look::color(val) } else { val.parse().ok() };
                if let Some(v) = v.filter(|v| f.valid(*v)) { l.set(meter, f, Some(v)); }
            }
        }
        l
    }

    pub fn text(&self) -> String {
        let line = |name: &str, vals: &[Option<u32>; LEN]| {
            let words: String = FIELDS.iter().zip(vals).filter_map(|(f, v)| v.map(|v| match f {
                Color | Ink if v == AUTO => format!(" {}=auto", f.spec().0),
                Color | Ink => format!(" {}={:02X}{:02X}{:02X}", f.spec().0, v & 255, v >> 8 & 255, v >> 16 & 255),
                _ => format!(" {}={v}", f.spec().0),
            })).collect();
            if words.is_empty() { words } else { format!("{name}{words}\n") }
        };
        line("all", &self.all) + &METERS.iter().zip(&self.each).map(|(n, v)| line(n, v)).collect::<String>()
    }

    /// What `f` is for a meter, or (None) for all of them.
    pub fn get(&self, meter: Option<usize>, f: Field) -> u32 {
        let own = meter.and_then(|m| self.each.get(m)).and_then(|e| e[f as usize]);
        own.or(self.all[f as usize]).unwrap_or(f.spec().1)
    }

    /// A choice for all meters takes the place of what single ones had there.
    pub fn set(&mut self, meter: Option<usize>, f: Field, v: Option<u32>) {
        let v = v.filter(|v| f.valid(*v));
        match meter {
            Some(m) => if let Some(e) = self.each.get_mut(m) { e[f as usize] = v },
            None => {
                self.all[f as usize] = v;
                for e in &mut self.each { e[f as usize] = None; }
            }
        }
    }

    /// Every meter looks like this one.
    pub fn spread(&mut self, meter: usize) {
        for f in FIELDS { let v = self.get(Some(meter), f); self.set(None, f, Some(v)); }
    }

    /// The meter goes back to what all have; None: everything to the start.
    pub fn clear(&mut self, meter: Option<usize>) {
        match meter {
            Some(m) => if let Some(e) = self.each.get_mut(m) { *e = [None; LEN] },
            None => *self = Looks::default(),
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Looks::default()
    }
}

/// `RRGGBB` or `auto` as a COLORREF.
fn color(s: &str) -> Option<u32> {
    if s == "auto" { return Some(AUTO); }
    let v = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6)?;
    Some(v >> 16 & 255 | v & 0xFF00 | (v & 255) << 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meter_has_its_own_choices_over_those_of_all() {
        let mut l = Looks::default();
        assert_eq!((l.get(Some(0), Show), l.get(Some(0), Width), l.get(None, Color)), (0, 28, AUTO));
        l.set(None, Show, Some(2));
        l.set(Some(1), Show, Some(1));
        l.set(Some(1), Color, Some(0x0080FF));
        assert_eq!((l.get(Some(0), Show), l.get(Some(1), Show), l.get(Some(1), Color)), (2, 1, 0x0080FF));
        assert_eq!(l.text(), "all show=2\nmemory show=1 color=FF8000\n");
        assert_eq!(Looks::parse(&l.text()), l);
        l.set(None, Show, Some(0));
        assert_eq!(l.get(Some(1), Show), 0, "a choice for all is for all");
        l.spread(1);
        assert_eq!(l.get(Some(4), Color), 0x0080FF);
        l.clear(None);
        assert!(l.is_default() && l.text().is_empty());
    }

    #[test]
    fn a_damaged_file_leaves_what_can_be_read() {
        let l = Looks::parse("\u{FEFF}cpu show=9 width=40 color=xyz ink=auto\nwhat show=1\nall text=999 gap=4 name\n");
        assert_eq!((l.get(Some(0), Show), l.get(Some(0), Width), l.get(Some(0), Text), l.get(Some(3), Gap)), (0, 40, 100, 4));
        assert_eq!(l.get(Some(0), Ink), AUTO);
        assert_eq!((Text.moved(155, 10), Gap.moved(3, -4)), (160, 2));
        for (i, f) in FIELDS.iter().enumerate() { assert_eq!(*f as usize, i); }
    }
}
