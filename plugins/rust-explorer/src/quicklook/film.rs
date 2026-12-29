//! Films and sounds, played by Media Foundation's own player (mfplay.dll, found at first use: some editions of Windows lack it).
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::ffi::c_void;
use windows::{
    Win32::{Media::MediaFoundation::*, System::Com::StructuredStorage::PROPVARIANT},
    core::{BOOL, GUID, HRESULT, Interface, PCWSTR},
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

type Create = unsafe extern "system" fn(PCWSTR, BOOL, MFP_CREATION_OPTIONS, *mut c_void, windows::Win32::Foundation::HWND, *mut *mut c_void) -> HRESULT;

const TICKS: i64 = 10_000_000; // the player counts in 100 ns

pub(super) struct Player { player: IMFPMediaPlayer, pub(super) playing: bool, pub(super) mute: bool, ended: bool, began: bool }

fn create() -> Option<Create> {
    static FN: std::sync::OnceLock<Option<Create>> = std::sync::OnceLock::new();
    *FN.get_or_init(|| unsafe {
        let dll = LoadLibraryExW(w("mfplay.dll").as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null() { return None; }
        let f = GetProcAddress(dll, c"MFPCreateMediaPlayer".as_ptr() as *const u8)?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(f))
    })
}

fn secs(v: windows::core::Result<PROPVARIANT>) -> i64 { v.ok().and_then(|v| i64::try_from(&v).ok()).unwrap_or(0) }

impl Player {
    /// Starts `path`; its picture is drawn in window `on`.
    pub(super) fn open(path: &Path, on: HWND) -> Option<Player> {
        let mut raw = ptr::null_mut();
        let url = w(&path.to_string_lossy());
        unsafe { create()?(PCWSTR(url.as_ptr()), true.into(), MFP_OPTION_NONE, ptr::null_mut(), windows::Win32::Foundation::HWND(on as _), &mut raw) }.ok().ok()?;
        if raw.is_null() { return None; }
        Some(Player { player: unsafe { IMFPMediaPlayer::from_raw(raw) }, playing: true, mute: false, ended: false, began: false })
    }

    /// Where it is and how long it is, in 100 ns.
    pub(super) fn times(&self) -> (i64, i64) {
        let unit: *const GUID = &MFP_POSITIONTYPE_100NS;
        unsafe { (secs(self.player.GetPosition(unit)), secs(self.player.GetDuration(unit))) }
    }

    pub(super) fn label(&self) -> String {
        let (at, all) = self.times();
        format!("{} / {}", kind::clock(at / TICKS), kind::clock(all / TICKS))
    }

    /// The size of the film itself, once it is known.
    pub(super) fn size(&self) -> Option<(i32, i32)> {
        let (mut s, mut a) = Default::default();
        unsafe { self.player.GetNativeVideoSize(Some(&mut s), Some(&mut a)).ok()? };
        let _: (windows::Win32::Foundation::SIZE, windows::Win32::Foundation::SIZE) = (s, a);
        (s.cx > 0 && s.cy > 0).then_some((s.cx, s.cy))
    }

    /// Looks whether it came to its end; true when the buttons change.
    pub(super) fn tick(&mut self) -> bool {
        let state = unsafe { self.player.GetState() }.unwrap_or(MFP_MEDIAPLAYER_STATE_EMPTY);
        self.began |= state == MFP_MEDIAPLAYER_STATE_PLAYING; // it is stopped before it starts, too
        let over = self.playing && self.began && state == MFP_MEDIAPLAYER_STATE_STOPPED;
        if over { (self.playing, self.ended, self.began) = (false, true, false); }
        over
    }

    pub(super) fn toggle(&mut self) {
        if self.ended { self.seek(0.0); }
        self.playing = !self.playing;
        let _ = unsafe { if self.playing { self.player.Play() } else { self.player.Pause() } };
    }

    pub(super) fn quiet(&mut self) {
        self.mute = !self.mute;
        let _ = unsafe { self.player.SetMute(self.mute) };
    }

    /// Goes to `part` (0 to 1) of it.
    pub(super) fn seek(&mut self, part: f64) {
        let to = (self.times().1 as f64 * part.clamp(0.0, 1.0)) as i64;
        self.ended = false;
        let _ = unsafe { self.player.SetPosition(&MFP_POSITIONTYPE_100NS, &PROPVARIANT::from(to)) };
    }

    pub(super) fn redraw(&self) { let _ = unsafe { self.player.UpdateVideo() }; }
}

impl Drop for Player { fn drop(&mut self) { let _ = unsafe { self.player.Shutdown() }; } }

/// The window a film is drawn in: a click pauses it, the wheel and everything else belong to its parent.
pub(super) unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_LBUTTONUP => { with(|q| if let Some(p) = &mut q.player { p.toggle(); }); InvalidateRect(GetParent(h), ptr::null(), 0); 0 }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            BeginPaint(h, &mut ps);
            with(|q| if let Some(p) = &q.player { p.redraw(); });
            EndPaint(h, &ps);
            0
        }
        WM_ERASEBKGND => {
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            FillRect(wp as HDC, &r, GetStockObject(BLACK_BRUSH) as HBRUSH);
            1
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
