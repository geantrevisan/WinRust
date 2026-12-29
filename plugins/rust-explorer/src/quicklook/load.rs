//! Reads what the quick look shows, on its own thread. Every file is let go of as soon as it is read, so it can be renamed, moved or
//! deleted while it is on screen.
use super::kind::{self, Kind};
use super::pdf;
use crate::wm::{Epoch, QUICK};
use std::{io::Read, path::{Path, PathBuf}, sync::{OnceLock, mpsc}};
use windows_sys::Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW};

const TEXT_BYTES: u64 = 1 << 20; // more of a file nobody reads in a preview

/// A bitmap that goes with its owner.
pub(crate) struct Pic { pub(super) bmp: isize, pub(super) size: (i32, i32) }

impl Pic {
    pub(super) fn new(bmp: isize) -> Option<Pic> {
        let mut b: BITMAP = unsafe { std::mem::zeroed() };
        let read = bmp != 0 && unsafe { GetObjectW(bmp as _, size_of::<BITMAP>() as i32, &mut b as *mut _ as _) } != 0;
        read.then(|| Pic { bmp, size: (b.bmWidth, b.bmHeight.abs()) })
    }
}

impl Drop for Pic { fn drop(&mut self) { unsafe { DeleteObject(self.bmp as _); } } }

/// What came of a request.
pub(crate) enum What {
    Picture(Pic),
    /// One page, its number (from 0) and how many there are.
    Page(Pic, u32, u32),
    Text(Vec<String>, bool),
    /// Films and sounds are opened by the player itself.
    Media,
    /// The number of things in a folder, or None for a file without a picture of its own.
    Card(Option<Pic>, Option<usize>),
}

pub(crate) struct Loaded { pub(super) era: u32, pub(super) what: What }

pub(super) enum Ask { Open(PathBuf, Kind), Page(u32), Close }
struct Request { era: u32, hwnd: isize, ask: Ask, room: (i32, i32) }

pub(super) static ERA: Epoch = Epoch::new();

/// Asks for something new: whatever was asked before is no longer waited for.
pub(super) fn ask(hwnd: isize, ask: Ask, room: (i32, i32)) {
    static TX: OnceLock<mpsc::Sender<Request>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || work(rx));
        tx
    });
    let _ = tx.send(Request { era: ERA.bump(), hwnd, ask, room });
}

fn work(rx: mpsc::Receiver<Request>) {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut doc: Option<pdf::Doc> = None;
    for r in rx {
        if !ERA.is_live(r.era) && !matches!(r.ask, Ask::Open(..)) { continue; }
        if !matches!(r.ask, Ask::Page(_)) { doc = None; }
        if !ERA.is_live(r.era) { continue; }
        let what = match r.ask {
            Ask::Close => continue,
            Ask::Page(n) => match doc.as_ref().and_then(|d| Some((d.page(n, r.room)?, d.pages()))) {
                Some((pic, of)) => What::Page(pic, n, of),
                None => continue,
            },
            Ask::Open(path, Kind::Pdf) => {
                doc = pdf::Doc::open(&path);
                match doc.as_ref().and_then(|d| Some((d.page(0, r.room)?, d.pages()))) {
                    Some((pic, of)) => What::Page(pic, 0, of),
                    None => What::Card(picture(&path, (256, 256)), None), // locked with a password, or damaged
                }
            }
            Ask::Open(path, kind) => read(&path, kind, r.room),
        };
        if ERA.is_live(r.era) { let _ = QUICK.post(r.hwnd, Loaded { era: r.era, what }); }
    }
}

fn picture(path: &Path, room: (i32, i32)) -> Option<Pic> { crate::sh::image_in(&path.to_path_buf(), room).and_then(Pic::new) }

fn read(path: &Path, kind: Kind, room: (i32, i32)) -> What {
    let card = |n| What::Card(picture(path, (256, 256)), n);
    match kind {
        Kind::Picture => picture(path, room).map_or_else(|| card(None), What::Picture),
        Kind::Text => text(path, false).unwrap_or_else(|| card(None)),
        Kind::Film | Kind::Sound => What::Media,
        Kind::Folder => card(std::fs::read_dir(crate::exact::exact(path)).ok().map(|d| d.take(100_000).count())),
        Kind::Other => text(path, true).unwrap_or_else(|| card(None)),
        Kind::Pdf => card(None),
    }
}

/// The start of a text file. With `unsure` only when its first bytes read as text.
fn text(path: &Path, unsure: bool) -> Option<What> {
    let f = std::fs::File::open(crate::exact::exact(path)).ok()?;
    let whole = f.metadata().ok()?.len();
    let mut f = f.take(TEXT_BYTES);
    let mut b = Vec::new();
    if unsure {
        f.by_ref().take(4096).read_to_end(&mut b).ok()?;
        if !kind::looks_text(&b) { return None; }
    }
    f.read_to_end(&mut b).ok()?;
    let cut = whole > b.len() as u64;
    Some(What::Text(kind::lines(&kind::decode(&b).unwrap_or_else(|| code_page(&b))), cut))
}

/// Bytes in the code page of the system.
fn code_page(b: &[u8]) -> String {
    use windows_sys::Win32::Globalization::{CP_ACP, MultiByteToWideChar};
    let len = b.len() as i32;
    let mut wide = vec![0u16; b.len()];
    let n = unsafe { MultiByteToWideChar(CP_ACP, 0, b.as_ptr(), len, wide.as_mut_ptr(), len) };
    String::from_utf16_lossy(&wide[..n.max(0) as usize])
}
