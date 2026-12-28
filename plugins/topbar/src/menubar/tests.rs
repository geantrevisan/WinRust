//! A program's menu line is read from its window, and the strip paints itself. `WINRUST_BAR_VIEW=<folder>` keeps the pictures.

use super::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{AppendMenuW, CreateMenu, CreatePopupMenu, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING};

unsafe fn a_window() -> HWND {
    let (line, file, recent) = (CreateMenu(), CreatePopupMenu(), CreatePopupMenu());
    let add = |m, flags, id: usize, s: &str| AppendMenuW(m, flags, id, wide(s).as_ptr());
    add(recent, MF_STRING, 30, "&1 notes.txt");
    add(file, MF_STRING, 10, "&Open...\tCtrl+O");
    add(file, MF_STRING | MF_GRAYED, 11, "&Save\tCtrl+S");
    AppendMenuW(file, MF_SEPARATOR, 0, null());
    add(file, MF_STRING | MF_CHECKED, 12, "Word &Wrap");
    add(file, MF_POPUP, recent as usize, "&Recent");
    add(line, MF_POPUP, file as usize, "&File");
    add(line, MF_POPUP, recent as usize, "ウィンドウ(&W)");
    add(line, MF_STRING, 99, "?"); // a command on the line itself opens nothing
    CreateWindowExW(WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), wide("menus").as_ptr(), WS_OVERLAPPEDWINDOW, -32000, -32000, 200, 100, null_mut(), line, null_mut(), null())
}

#[test]
fn a_programs_menus_are_read_from_its_window() {
    unsafe {
        let w = a_window();
        assert!(!w.is_null());
        let found = appmenus::titles(w);
        assert_eq!(found.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["File", "ウィンドウ"]);
        assert_eq!(appmenus::outline(&found[0]), ["Open... [Ctrl+O]", "Save [Ctrl+S] grey", "-Word Wrap [] on", "Recent [] >"]);
        DestroyWindow(w);
    }
}

/// The strip as on a Mac over a wallpaper, dark and light, its meters each in a look of their own.
unsafe fn clear_strips(screen: HDC, c: &Content, cr: RECT) {
    use winrust_common::meter_look::Looks;
    let all = [(Meter::Cpu, "23%"), (Meter::Memory, "61%"), (Meter::Gpu, "93%"), (Meter::Disk, "8%"), (Meter::Traffic, "↓2K ↑15K")];
    let wave: Vec<u8> = (0..60).map(|i| (50.0 + 45.0 * (i as f32 / 4.0).sin()) as u8).collect();
    let c = Content { status: all.iter().map(|&(m, s)| (Part::Meter(m), s.to_string())).chain(c.status.iter().filter(|s| !matches!(s.0, Part::Meter(_))).cloned()).collect(),
        trails: all.iter().map(|&(m, _)| (m, wave.clone())).collect(), ..c.clone() };
    let looks = ["", "all show=2", "all show=1 name=0 width=60\ncpu graph=0\nmemory graph=1\ngpu graph=2 alarm=1\ndisk graph=3\ntraffic graph=4",
        "all show=2 bold=1 text=120 height=70\ncpu graph=3 color=30D158\nmemory graph=1 color=FF9F0A\ngpu graph=2 alarm=1\ndisk graph=4 ink=64D2FF\ntraffic show=0 name=0 text=80"];
    let mut sheet: Vec<u32> = Vec::new();
    for light in [false, true] {
        let skin = skin::Skin { on: if light { 0xFFFFFF } else { 0 }, text: if light { 0 } else { 0xFFFFFF }, line: None, ..skin::Skin::now() };
        for l in looks {
            meters::strip::pretend(Looks::parse(l));
            let mut s = crate::surface::Surface::default();
            assert!(s.resize(screen, cr.right, cr.bottom, true));
            let px = std::slice::from_raw_parts_mut(s.bits, (cr.right * cr.bottom) as usize);
            let spans = draw::clear(s.dc, px, cr, &c, Some(Part::Meter(Meter::Memory)), None, &skin, 40);
            assert!(all.iter().all(|a| spans.iter().any(|s| s.0 == Part::Meter(a.0))), "every meter has room");
            assert!(px[(cr.right * 2 - 1) as usize] >> 24 == 40 && px.iter().any(|p| p >> 24 == 255), "clear, with solid texts");
            sheet.extend(px.iter().enumerate().map(|(i, p)| {
                let under = if light { 0xC8_D8E8 } else { 0x20_3050 } + (i as i32 % cr.right / 40) as u32 * 0x01_0000;
                [16, 8, 0].map(|k| (((p >> k & 255) + (under >> k & 255) * (255 - (p >> 24)) / 255).min(255)) << k).iter().sum::<u32>()
            }));
        }
    }
    meters::strip::pretend(Looks::default());
    crate::paint::bar_view::keep(&sheet, cr.right, "menubar-clear");
}

#[test]
fn the_strip_shows_the_app_and_its_menus() {
    unsafe {
        let mut token = 0usize;
        let si = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: 0, SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
        GdiplusStartup(&mut token, &si, null_mut());
        let w = a_window();
        let status = vec![(Part::Meter(Meter::Cpu), "23%".into()), (Part::Meter(Meter::Traffic), "↓2K ↑15K".into()), (Part::Network, "\u{E839}".into()), (Part::Sound, "\u{E767}".into()), (Part::Search, "\u{E721}".into()), (Part::Clock, "17/01/2026   07:59".into())];
        let c = Content { app: 1, name: "Bloco de Notas".into(), menus: appmenus::titles(w), status, trails: vec![(Meter::Cpu, vec![10, 40, 90])] };
        DestroyWindow(w);
        let cr = RECT { left: 0, top: 0, right: 1200, bottom: sc(HEIGHT) };
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, cr.right, cr.bottom);
        let old = SelectObject(dc, bmp);
        let spans = draw::picture(dc, cr, &c, Some(Part::Menu(1)), Some(Part::Menu(0)), &skin::Skin::now());
        let has = |p| spans.iter().any(|s| s.0 == p);
        assert!(has(Part::Logo) && has(Part::App) && has(Part::Menu(1)) && has(Part::Window) && has(Part::Clock) && has(Part::Meter(Meter::Traffic)) && !has(Part::Go));
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: cr.right, biHeight: -cr.bottom, biPlanes: 1, biBitCount: 32, biCompression: 0, ..zeroed() };
        let mut px = vec![0u32; (cr.right * cr.bottom) as usize];
        SelectObject(dc, old);
        GetDIBits(screen, bmp, 0, cr.bottom as u32, px.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
        SelectObject(dc, bmp);
        assert!(px.iter().any(|p| p & 0xFF_FFFF != px[0] & 0xFF_FFFF), "nothing was painted");
        crate::paint::bar_view::keep(&px, cr.right, "menubar");
        clear_strips(screen, &c, cr);
        let desk = draw::picture(dc, cr, &Content { app: 0, menus: Vec::new(), ..c }, None, None, &skin::Skin::now());
        assert!(desk.iter().any(|s| s.0 == Part::Go) && desk.iter().all(|s| s.0 != Part::Window));
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
    }
}
