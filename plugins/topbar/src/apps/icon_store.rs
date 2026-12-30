//! The pictures of the app icons from the last run, %LOCALAPPDATA%\WinRust\bar-icons.bin: the bar shows them at once when it
//! starts, while `loader` asks the shell for them again. Only a cache: a missing or damaged file means icons that come a
//! moment later.

use super::*;

const MAGIC: &[u8; 4] = b"WRI1";
const MAX_SIDE: usize = 256;
const MAX_KEY: usize = 2048;
const MAX_ICONS: usize = 128;
const MAX_BYTES: u64 = 32 << 20;

/// A square 32-bit picture (BGRA rows, top first).
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Picture { pub(super) side: usize, pub(super) px: Vec<[u8; 4]> }

impl Picture {
    /// The pixels of `icon`; None for one that is not square, too large, or has no alpha of its own (it would come back empty).
    pub(super) unsafe fn of(icon: HICON) -> Option<Picture> {
        let (px, side) = even::pixels(icon)?;
        (side <= MAX_SIDE && px.iter().any(|p| p[3] != 0)).then_some(Picture { side, px })
    }

    pub(super) unsafe fn icon(&self) -> HICON {
        even::icon_of_pixels(&self.px, self.side)
    }
}

pub(super) fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\bar-icons.bin"))
}

/// The icons as one file: each key and picture behind its length and side.
fn pack<'a>(icons: impl Iterator<Item = (&'a String, &'a Picture)>) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    for (key, p) in icons.filter(|(k, _)| k.len() <= MAX_KEY).take(MAX_ICONS) {
        out.extend((key.len() as u16).to_le_bytes());
        out.extend((p.side as u16).to_le_bytes());
        out.extend(key.as_bytes());
        out.extend(p.px.as_flattened());
    }
    out
}

/// What `pack` wrote; the icons before the first damaged one.
fn unpack(data: &[u8]) -> HashMap<String, Picture> {
    let mut out = HashMap::new();
    let Some(mut b) = data.strip_prefix(MAGIC) else { return out };
    while out.len() < MAX_ICONS {
        let Some((head, rest)) = b.split_first_chunk::<4>() else { break };
        let (len, side) = (u16::from_le_bytes([head[0], head[1]]) as usize, u16::from_le_bytes([head[2], head[3]]) as usize);
        if len > MAX_KEY || side == 0 || side > MAX_SIDE { break; }
        let Some((key, rest)) = rest.split_at_checked(len) else { break };
        let Some((px, rest)) = rest.split_at_checked(side * side * 4) else { break };
        let Ok(key) = std::str::from_utf8(key) else { break };
        out.insert(key.to_string(), Picture { side, px: px.as_chunks::<4>().0.to_vec() });
        b = rest;
    }
    out
}

pub(super) fn read(file: &std::path::Path) -> HashMap<String, Picture> {
    if std::fs::metadata(file).is_ok_and(|m| m.len() > MAX_BYTES) { return HashMap::new(); }
    std::fs::read(file).map_or_else(|_| HashMap::new(), |b| unpack(&b))
}

/// Writes the icons, those `used` in this run first: the file keeps `MAX_ICONS` of them.
pub(super) fn write(file: &std::path::Path, icons: &HashMap<String, Picture>, used: impl Fn(&str) -> bool) -> bool {
    let (now, before): (Vec<_>, Vec<_>) = icons.iter().partition(|(k, _)| used(k));
    let data = pack(now.into_iter().chain(before));
    let tmp = file.with_extension("tmp");
    let _ = file.parent().map(std::fs::create_dir_all);
    std::fs::write(&tmp, data).is_ok() && std::fs::rename(&tmp, file).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(side: usize, c: u8) -> Picture { Picture { side, px: vec![[c, 1, 2, 255]; side * side] } }

    #[test]
    fn icons_come_back_as_they_were_written() {
        let icons: HashMap<_, _> = [("pin:C:\\Ação.lnk".to_string(), picture(24, 7)), ("b".into(), picture(3, 9))].into();
        assert_eq!(unpack(&pack(icons.iter())), icons);
    }

    #[test]
    fn a_damaged_file_gives_what_is_whole() {
        let icons: HashMap<_, _> = [("a".to_string(), picture(4, 7))].into();
        let mut b = pack(icons.iter());
        assert!(unpack(&b[..b.len() - 1]).is_empty());
        b.extend([5, 0, 0xff, 0xff, 1, 2, 3]); // a side no icon has
        assert_eq!(unpack(&b), icons);
        assert!(unpack(b"").is_empty() && unpack(b"something else").is_empty());
    }

    #[test]
    fn the_icons_in_use_are_kept_first() {
        let icons: HashMap<_, _> = (0..MAX_ICONS + 20).map(|i| (format!("{i}"), picture(1, i as u8))).collect();
        let file = std::env::temp_dir().join(format!("bar-icons-{}.bin", std::process::id()));
        assert!(write(&file, &icons, |k| k.parse::<usize>().unwrap() >= MAX_ICONS));
        let back = read(&file);
        let _ = std::fs::remove_file(&file);
        assert_eq!(back.len(), MAX_ICONS);
        assert!((MAX_ICONS..MAX_ICONS + 20).all(|i| back.contains_key(&format!("{i}"))));
    }

    #[test]
    fn a_picture_makes_the_same_icon_again() {
        let p = Picture { side: 8, px: (0..64).map(|i| [i, 2, 3, if i % 2 == 0 { 255 } else { 90 }]).collect() };
        unsafe {
            let ic = p.icon();
            assert_eq!(Picture::of(ic), Some(p));
            DestroyIcon(ic);
        }
    }
}
