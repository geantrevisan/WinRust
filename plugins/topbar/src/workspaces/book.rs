//! The saved workspaces as text, where a window stood on its monitor, and which open window takes which place. Pure.

/// The place of one window. `app` is the program's path or a Store app's id; `folder` what a window of the file manager showed.
/// `at` is in ten-thousandths of the monitor's work area, so it fits another resolution or scale; `screen` is that monitor's corner.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Spot { pub(super) app: String, pub(super) folder: String, pub(super) max: bool, pub(super) screen: (i32, i32), pub(super) at: [i32; 4] }

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Space { pub(super) name: String, pub(super) spots: Vec<Spot> }

const NAME: usize = 60;

/// A name that fits on one line of the file.
pub(super) fn clean(name: &str) -> String {
    name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim_matches(['[', ']', ' ']).chars().take(NAME).collect()
}

pub(super) fn parse(text: &str) -> Vec<Space> {
    let mut all: Vec<Space> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            all.push(Space { name: clean(name), spots: vec![] });
        } else if let (Some(space), Some(spot)) = (all.last_mut(), spot(line)) {
            space.spots.push(spot);
        }
    }
    all.retain(|s| !s.name.is_empty() && !s.spots.is_empty());
    all
}

fn spot(line: &str) -> Option<Spot> {
    let f: Vec<&str> = line.split('\t').collect();
    let [app, folder, how, numbers] = f[..] else { return None };
    let n: Vec<i32> = numbers.split(' ').map(str::parse).collect::<Result<_, _>>().ok()?;
    let [sx, sy, l, t, r, b] = n[..] else { return None };
    let sane = !app.is_empty() && l < r && t < b && [l, t, r, b].iter().all(|v| (-10_000..=20_000).contains(v));
    sane.then(|| Spot { app: app.into(), folder: folder.into(), max: how == "max", screen: (sx, sy), at: [l, t, r, b] })
}

pub(super) fn text(all: &[Space]) -> String {
    let mut out = String::new();
    for s in all {
        out.push_str(&format!("[{}]\r\n", s.name));
        for p in &s.spots {
            let [l, t, r, b] = p.at;
            out.push_str(&format!("{}\t{}\t{}\t{} {} {l} {t} {r} {b}\r\n", p.app, p.folder, if p.max { "max" } else { "normal" }, p.screen.0, p.screen.1));
        }
    }
    out
}

/// Keeps `space`, in the place of the one with the same name.
pub(super) fn put(all: &mut Vec<Space>, space: Space) {
    match all.iter_mut().find(|s| s.name.to_lowercase() == space.name.to_lowercase()) {
        Some(old) => *old = space,
        None => all.push(space),
    }
}

/// `r` in ten-thousandths of the work area `work`, and back.
pub(super) fn share(r: [i32; 4], work: [i32; 4]) -> [i32; 4] {
    let part = |v: i32, from: i32, to: i32| ((v - from) as i64 * 10_000 / (to - from).max(1) as i64) as i32;
    [part(r[0], work[0], work[2]), part(r[1], work[1], work[3]), part(r[2], work[0], work[2]), part(r[3], work[1], work[3])]
}

pub(super) fn back(at: [i32; 4], work: [i32; 4]) -> [i32; 4] {
    let whole = |v: i32, from: i32, to: i32| from + ((v as i64 * (to - from) as i64 + 5_000).div_euclid(10_000)) as i32;
    [whole(at[0], work[0], work[2]), whole(at[1], work[1], work[3]), whole(at[2], work[0], work[2]), whole(at[3], work[1], work[3])]
}

/// The same program: another case, or the version folder that an update gave another name.
pub(super) fn same_app(a: &str, b: &str) -> bool {
    let key = |s: &str| crate::unversioned(&s.replace('/', "\\").to_lowercase());
    key(a) == key(b)
}

/// The open window that goes to each place, each of them once. A folder's place only takes a window with that folder in it.
pub(super) fn pair(spots: &[Spot], open: &[(isize, String, String)]) -> Vec<Option<isize>> {
    let mut left: Vec<&(isize, String, String)> = open.iter().collect();
    spots.iter().map(|s| {
        let i = left.iter().position(|(_, app, folder)| same_app(app, &s.app) && folder.eq_ignore_ascii_case(&s.folder))?;
        Some(left.remove(i).0)
    }).collect()
}

/// "Chrome, Terminal, Discord +2": the programs, each once.
pub(super) fn names(all: &[String], most: usize) -> String {
    let mut once: Vec<&str> = Vec::new();
    for n in all { if !n.is_empty() && !once.contains(&n.as_str()) { once.push(n); } }
    let more = once.len().saturating_sub(most);
    let list = once[..once.len() - more].join(", ");
    if more > 0 { format!("{list} +{more}") } else { list }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(app: &str, folder: &str) -> Spot { Spot { app: app.into(), folder: folder.into(), max: false, screen: (0, 0), at: [0, 0, 5000, 10_000] } }

    #[test]
    fn what_is_saved_is_read_again() {
        let mut all = vec![];
        put(&mut all, Space { name: clean(" [Work]\t "), spots: vec![at(r"C:\a\Code.exe", ""), Spot { max: true, screen: (-1920, 0), ..at("App_1!x", r"C:\my files") }] });
        assert_eq!(all[0].name, "Work");
        assert_eq!(parse(&text(&all)), all);
        // the same name replaces, whatever its case; broken lines and empty workspaces are left out
        put(&mut all, Space { name: "work".into(), spots: vec![at("b.exe", "")] });
        assert_eq!((all.len(), all[0].spots.len()), (1, 1));
        assert_eq!(parse("a\tb\n[x]\n[y]\nbad\nz.exe\t\tmax\t0 0 9 0 1 1\n").len(), 0);
    }

    #[test]
    fn a_place_fits_another_screen() {
        let (full, half_right) = ([0, 0, 1920, 1040], [960, 0, 1920, 1040]);
        assert_eq!(back(share(half_right, full), full), half_right);
        assert_eq!(back(share(half_right, full), [-2560, 0, 0, 1400]), [-1280, 0, 0, 1400]);
        // the invisible borders lie outside of the work area
        assert_eq!(back(share([-7, 0, 967, 1047], full), full), [-7, 0, 967, 1047]);
    }

    #[test]
    fn open_windows_are_taken_once() {
        let open = [(1, r"c:\a\app-1.2\discord.exe".to_string(), String::new()), (2, "x.exe".into(), r"C:\One".into()), (3, "x.exe".into(), r"C:\Two".into())];
        let spots = [at("x.exe", r"c:\two"), at(r"C:\a\app-1.0\Discord.exe", ""), at(r"C:\a\app-1.0\Discord.exe", ""), at("x.exe", "")];
        assert_eq!(pair(&spots, &open), [Some(3), Some(1), None, None]);
    }

    #[test]
    fn a_name_lists_each_program_once() {
        let v: Vec<String> = ["A", "B", "A", "", "C", "D"].map(String::from).into();
        assert_eq!((names(&v, 3), names(&v, 9)), ("A, B, C +1".into(), "A, B, C, D".into()));
    }
}
