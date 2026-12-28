//! The whole bar painted without a bar: a hidden window, made-up buttons and Windows' own programs for their icons. With
//! WINRUST_BAR_VIEW set to a folder the pictures are kept there as .bmp files:
//! `$env:WINRUST_BAR_VIEW='C:\out'; cargo test -p topbar bar_view`

use super::*;

const CHILD: &str = "WINRUST_BAR_VIEW_CHILD";
const W: i32 = 1200;

/// The bar's pixels (0x00RRGGBB) after a full paint, kept as `name`.
unsafe fn shot(hwnd: HWND, name: &str) -> Vec<u32> {
    let mut r: RECT = zeroed();
    GetClientRect(hwnd, &mut r);
    InvalidateRect(hwnd, null(), 0);
    paint(hwnd);
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: r.right, biHeight: -r.bottom, biPlanes: 1, biBitCount: 32, biCompression: 0, ..zeroed() };
    let mut px = vec![0u32; (r.right * r.bottom) as usize];
    let dc = GetDC(null_mut());
    GdiFlush();
    GetDIBits(dc, FRAME.get().bmp, 0, r.bottom as u32, px.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
    ReleaseDC(null_mut(), dc);
    px.iter_mut().for_each(|p| *p &= 0xFF_FFFF);
    keep(&px, r.right, name);
    px
}

/// Keeps a picture `w` px wide in the folder of WINRUST_BAR_VIEW, when it is set.
pub(crate) fn keep(px: &[u32], w: i32, name: &str) {
    let Some(dir) = std::env::var_os("WINRUST_BAR_VIEW") else { return };
    let size = (px.len() * 4) as u32;
    let mut f = b"BM".to_vec();
    for v in [54 + size, 0, 54, 40, w as u32, (-(px.len() as i32 / w)) as u32, 1 | 32 << 16, 0, size, 0, 0, 0, 0] { f.extend(v.to_le_bytes()); }
    px.iter().for_each(|p| f.extend(p.to_le_bytes()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(PathBuf::from(dir).join(format!("{name}.bmp")), f).unwrap();
}

/// The size of what is drawn in the slot at `x`, `w` px wide, over the running app's mark.
fn ink(px: &[u32], x: i32, w: i32) -> (i32, i32) {
    let rows = px.len() as i32 / W;
    let bg = px[(rows / 2 * W + x + 1) as usize];
    let (mut l, mut t, mut r, mut b) = (W, rows, 0, 0);
    for y in 6..rows - 10 {
        for x in x + 1..x + w - 1 {
            let p = px[(y * W + x) as usize];
            let far = |s: u32| ((p >> s & 255) as i32 - (bg >> s & 255) as i32).abs() > 24;
            if far(0) || far(8) || far(16) { (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)); }
        }
    }
    (r - l, b - t)
}

unsafe fn view() {
    SCALE.set(1.0);
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
    let set = |k: Opt, v| opt_vals()[k as usize].store(v, Relaxed);
    set(Opt::RecycleBin, 1);
    let dir = std::env::var("windir").unwrap().to_lowercase();
    let apps = ["explorer.exe", r"system32\notepad.exe", r"system32\mstsc.exe", r"system32\cmd.exe", "regedit.exe", r"system32\taskmgr.exe"].map(|f| format!(r"{dir}\{f}"));
    PINS.set(apps[..4].iter().map(|exe| Pin { lnk: wide(exe), target: exe.clone(), args: String::new(), aumid: String::new(), icon: lnk_icon(&wide(exe), exe), file_manager: false }).collect());
    let button = |pin, w: usize, icon| Btn { pin, wins: if w == 0 { vec![] } else { vec![w as HWND] }, icon, mon: 0, title: String::new() };
    let icon = |exe: &String| lnk_icon(&wide(exe), exe);
    BTNS.set(vec![button(None, 0, null_mut()), button(Some(0), 0, null_mut()), button(Some(1), 0, null_mut()), button(Some(2), 0, null_mut()), button(Some(3), 0, null_mut()), button(None, 3, icon(&apps[4])), button(None, 5, icon(&apps[5]))]);
    PRIMARY_N.set(7);
    let hwnd = CreateWindowExW(0, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, W, BAR_H, null_mut(), null_mut(), null_mut(), null());
    assert!(!hwnd.is_null());

    let rest = shot(hwnd, "rest");
    let l = layout(W);
    // 18 px, and the soft edge a scaled drawing may have on either side
    let marks = [GEAR, SEARCH, TASKVIEW, TRASH].map(|k| ink(&rest, l.lead_pos(k).unwrap(), l.bw));
    let start = ink(&rest, l.start_x, l.bw);
    eprintln!("system symbols {marks:?}, Start {start:?}, tray {}", crate::tray::tray_px());
    for (w, h) in marks { assert!((17..=20).contains(&w.max(h)), "every symbol fills the same box: {marks:?}"); }
    assert_eq!(start.0, 21);
    let icons: Vec<_> = (1..7).map(|i| ink(&rest, l.btn_pos(i), l.bw)).collect();
    eprintln!("app icons {icons:?}");
    for (w, h) in icons { assert!((20..=24).contains(&w.max(h)), "app icons look equally large"); }

    // a running app held over the third pin's place: its old slot is free, it follows the pointer
    let key = key_for_button(&BTNS.with_borrow(|b| b[5].clone())).unwrap();
    let held = |button, x: i32| BUTTON_DRAG.set(Some(ButtonDrag { button, new_instance: false, start_x: x, start_y: 0, moved: true, grab: 20, cur_x: x }));
    held(key, l.btn_pos(4) + 10);
    let drag = shot(hwnd, "drag-app");
    assert_ne!(drag, rest);
    held(DragButton::System(TASKVIEW), l.lead_pos(TASKVIEW).unwrap() - 6);
    shot(hwnd, "drag-taskview");
    held(DragButton::System(START), l.start_x + 6);
    shot(hwnd, "drag-start");

    // dragged to the front, Task View leaves the rest in order and the row as wide as it was
    BUTTON_DRAG.take();
    assert!(crate::buttons::carry_system(TASKVIEW, -5, l.bw + l.gap));
    let m = layout(W);
    assert_eq!([TASKVIEW, GEAR, SEARCH, TRASH].map(|k| m.lead_pos(k).unwrap()), [0, 1, 2, 3].map(|i| l.x0 + i * (l.bw + l.gap)));
    assert_eq!((m.start_x, m.btn_pos(1)), (l.start_x, l.btn_pos(1)));
    assert!(crate::buttons::carry_system(START, 0, l.bw + l.gap));
    let m = layout(W);
    assert_eq!((m.start_x, m.lead_pos(TASKVIEW).unwrap()), (l.x0, l.x0 + l.bw + l.gap));
    assert_eq!(opt(Opt::StartFirst), 1);
    for (h, at) in [(START, m.start_x), (TASKVIEW, m.lead_pos(TASKVIEW).unwrap()), (GEAR, m.lead_pos(GEAR).unwrap()), (3, m.btn_pos(3))] {
        assert_eq!(hit(hwnd, at + m.bw / 2, 20), h, "a click finds the button where it stands");
    }
    for _ in 0..40 { shot(hwnd, "reordered"); std::thread::sleep(std::time::Duration::from_millis(8)); }
    BAT.set((64, false));
    corner(hwnd);
    DestroyWindow(hwnd);
}

/// The items beside the clock change places, and a click finds each where it stands.
unsafe fn corner(hwnd: HWND) {
    let find = |l: &Layout| {
        for (key, at, w) in system_symbols() { assert_eq!(hit(hwnd, l.sys.0 + at + w / 2, 20), key); }
        assert_eq!(hit(hwnd, (l.clock.0 + l.clock.1) / 2, 20), CLOCK);
        for (i, k) in power_keys().into_iter().enumerate() { assert_eq!(hit(hwnd, l.power.0 + sc(32) * i as i32 + 5, 20), k); }
        assert_eq!(l.corner_end - l.corner, layout(W).corner_end - layout(W).corner);
    };
    shot(hwnd, "corner-rest");
    let l = layout(W);
    find(&l);
    let width = l.corner_end - l.corner;
    let carry = |h, x: i32| crate::buttons::carry_corner(&layout(W), h, x);
    assert!(carry(CLOCK, l.corner - 50), "the clock goes to the front");
    let m = layout(W);
    assert_eq!(m.clock.0, m.corner);
    assert!((m.corner_end - m.corner - width).abs() <= sc(8), "the corner is as long as it was");
    find(&m);
    assert!(carry(VOL_I, m.sys.0), "the sound goes before the network");
    assert_eq!(system_symbols()[0].0, VOL_I);
    find(&layout(W));
    let keys = power_keys();
    if keys.len() > 1 {
        assert!(carry(keys[0], layout(W).power.1 - 5));
        assert_eq!(power_keys().last(), Some(&keys[0]));
        find(&layout(W));
    }
    let l = layout(W);
    BUTTON_DRAG.set(Some(ButtonDrag { button: DragButton::Corner(CLOCK), new_instance: false, start_x: l.clock.0, start_y: 0, moved: true, grab: 0, cur_x: l.clock.0 + 60 }));
    shot(hwnd, "corner-drag");
    BUTTON_DRAG.take();
    for _ in 0..60 { shot(hwnd, "corner-moved"); std::thread::sleep(std::time::Duration::from_millis(8)); }
    reset_corner();
}

#[test]
fn the_bar_in_one_picture() {
    // settings are read once per process: a child with an empty profile, so no user's bar is looked at or changed
    if std::env::var_os(CHILD).is_some() { return unsafe { view() }; }
    let profile = std::env::temp_dir().join(format!("winrust-bar-view-{}", std::process::id()));
    std::fs::create_dir_all(&profile).unwrap();
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "paint::bar_view::the_bar_in_one_picture", "--nocapture"])
        .env(CHILD, "1").env("APPDATA", &profile).env("LOCALAPPDATA", &profile).env("ProgramData", &profile)
        .env("WINRUST_STYLE", std::env::var("WINRUST_STYLE").unwrap_or("win11-dark".into())).output().unwrap();
    let _ = std::fs::remove_dir_all(&profile);
    let (o, e) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    eprintln!("{e}");
    assert!(out.status.success() && o.contains("1 passed"), "{o}\n{e}");
}
