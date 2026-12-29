//! All settings in one file: `WinRust 2026-12-29.winrust`, to keep or to take to another computer.
//! `list.rs` says which files belong in it. What was used, found or opened, clipboard and notification texts, sign-ins and
//! the settings that name a program to run stay out of it, and `unpack` takes nothing that `list.rs` does not name.

mod list;
use list::{ENHANCEMENTS, enhancement, is_option, wanted};
use std::{io, path::{Path, PathBuf}};

/// A setting: its place (`user/topbar-menu-bar.txt`, `shared/style.txt`, `enhance/IndexSizes`) and its bytes.
pub type Entry = (String, Vec<u8>);

const HEAD: &str = "WinRust settings 1";
const MOST_ONE: u64 = 512 * 1024;
const MOST_ALL: u64 = 8 * 1024 * 1024;
const MOST_FILES: usize = 1000;
/// Extension of the file.
pub const EXT: &str = "winrust";

fn bad() -> io::Error { io::ErrorKind::InvalidData.into() }

/// The two folders the settings live in.
struct Roots { user: PathBuf, shared: PathBuf }

impl Roots {
    fn here() -> io::Result<Roots> {
        let user = std::env::var_os("APPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or(io::ErrorKind::NotFound)?;
        Ok(Roots { user, shared: crate::style::data_dir().ok_or(io::ErrorKind::NotFound)? })
    }

    fn path(&self, place: &str) -> Option<PathBuf> {
        if !wanted(place) { return None; }
        let (root, rest) = place.split_once('/')?;
        match root { "user" => Some(self.user.join(rest)), "shared" => Some(self.shared.join(rest)), _ => None }
    }

    /// Every setting there is now.
    fn read(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        for (dir, root) in [(self.user.clone(), "user/"), (self.user.join("WinRust"), "user/WinRust/"), (self.user.join("rust-explorer"), "user/rust-explorer/"),
            (self.user.join("rtaskmgr"), "user/rtaskmgr/"), (self.shared.clone(), "shared/")] {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let Some(place) = e.file_name().to_str().map(|n| format!("{root}{n}")) else { continue };
                if !wanted(&place) || !e.metadata().is_ok_and(|m| m.is_file() && m.len() <= MOST_ONE) { continue; }
                if let Ok(b) = std::fs::read(e.path()) { out.push((place, b)); }
            }
        }
        out.sort();
        out
    }

    /// Writes `all`. An option that is on now and was not then is taken away, which is its "off"; lists and texts stay.
    fn write(&self, all: &[Entry]) -> io::Result<()> {
        let has = |p: &str| all.iter().any(|(n, _)| n == p);
        let mut failed = None;
        for (place, _) in self.read() {
            if is_option(&place) && !has(&place) && let Some(p) = self.path(&place) && let Err(e) = std::fs::remove_file(p) { failed.get_or_insert(e); }
        }
        for (place, bytes) in all {
            let Some(p) = self.path(place) else { continue };
            if std::fs::read(&p).is_ok_and(|now| now == *bytes) { continue; }
            let done = match place.strip_prefix("shared/") {
                Some(name) => std::str::from_utf8(bytes).map_err(|_| bad()).and_then(|t| crate::style::write_shared(&self.shared, name, t)),
                None => crate::style::write_atomic_bytes(&p, bytes),
            };
            if let Err(e) = done { failed.get_or_insert(e); }
        }
        failed.map_or(Ok(()), Err)
    }
}

/// The file's text: a line per setting with its length, its bytes after it, and at the end what proves that all of it is there.
fn pack(all: &[Entry]) -> Vec<u8> {
    let mut out = format!("{HEAD}\n").into_bytes();
    for (place, bytes) in all {
        out.extend(format!("{} {place}\n", bytes.len()).bytes());
        out.extend(bytes);
        out.push(b'\n');
    }
    let sum = crate::store::sha256_hex(&out);
    out.extend(format!("end {sum}\n").bytes());
    out
}

fn unpack(file: &[u8]) -> io::Result<Vec<Entry>> {
    let line = |at: usize| -> io::Result<(&str, usize)> {
        let n = file[at..].iter().take(400).position(|&b| b == b'\n').ok_or_else(bad)?;
        Ok((std::str::from_utf8(&file[at..at + n]).map_err(|_| bad())?, at + n + 1))
    };
    let (head, mut at) = line(0)?;
    if head != HEAD { return Err(bad()); }
    let mut all: Vec<Entry> = Vec::new();
    loop {
        let (l, next) = line(at)?;
        if let Some(sum) = l.strip_prefix("end ") {
            return if next == file.len() && sum == crate::store::sha256_hex(&file[..at]) { Ok(all) } else { Err(bad()) };
        }
        let (n, place) = l.split_once(' ').ok_or_else(bad)?;
        let end = n.parse::<usize>().ok().and_then(|n| next.checked_add(n)).filter(|&e| file.get(e) == Some(&b'\n')).ok_or_else(bad)?;
        if all.len() >= MOST_FILES { return Err(bad()); }
        // a file from a newer WinRust may hold more than this one knows
        if wanted(place) && !all.iter().any(|(p, _)| p.eq_ignore_ascii_case(place)) { all.push((place.into(), file[next..end].to_vec())); }
        at = end + 1;
    }
}

fn enhancements() -> Vec<Entry> {
    crate::reg::values(ENHANCEMENTS).into_iter().filter_map(|(name, ty, b)| {
        let place = format!("enhance/{name}");
        let n = u32::from_le_bytes(b.try_into().ok()?);
        (ty == 4 && wanted(&place)).then(|| (place, n.to_string().into_bytes()))
    }).collect()
}

fn everything(r: &Roots) -> Vec<Entry> {
    let mut all = r.read();
    all.extend(enhancements());
    all
}

/// Writes every setting into `file`; how many there are.
pub fn save(file: &Path) -> io::Result<usize> {
    let all = everything(&Roots::here()?);
    crate::style::write_atomic_bytes(file, &pack(&all))?;
    Ok(all.len())
}

/// Puts the settings of `file` in place of the ones now, which are kept first: the answer is where.
pub fn restore(file: &Path) -> io::Result<PathBuf> {
    if std::fs::metadata(file)?.len() > MOST_ALL { return Err(bad()); }
    let all = unpack(&std::fs::read(file)?)?;
    if all.is_empty() { return Err(bad()); }
    let roots = Roots::here()?;
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    let before = roots.user.join(r"WinRust\Backups").join(format!("before-{secs}.{EXT}"));
    save(&before)?;
    roots.write(&all)?;
    for (p, _) in enhancements() {
        if !all.iter().any(|(n, _)| *n == p) { crate::reg::delete_value(ENHANCEMENTS, &p["enhance/".len()..]); }
    }
    for (name, v) in all.iter().filter_map(|(p, b)| enhancement(p, b)) { crate::reg::set_dword(ENHANCEMENTS, name, v); }
    Ok(before)
}

#[cfg(test)]
mod tests;
