//! What the bar's thread pays for its icons and its regular work, over the windows and pins of this PC. Reads only: no
//! window is moved and no bar is made. `cargo test -p topbar --release ui_costs -- --ignored --nocapture`

use super::*;
use std::time::Instant;

fn time(name: &str, times: usize, mut f: impl FnMut()) {
    let mut each: Vec<f64> = (0..times).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f64() * 1000.0 }).collect();
    let first = each[0];
    each.sort_by(f64::total_cmp);
    let (mid, top) = (each[times / 2], each[times - 1]);
    if top >= 0.05 { eprintln!("{name:<34} first {first:8.2} ms   middle {mid:7.3}   worst {top:8.2}"); }
}

unsafe fn prepare() -> Vec<PathBuf> {
    let _ = winrust_common::dpi::per_monitor_aware_v2();
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let (mut tok, mut inp): (usize, GdiplusStartupInput) = (0, zeroed());
    inp.GdiplusVersion = 1;
    GdiplusStartup(&mut tok, &inp, null_mut());
    barmon::apply();
    SCALE.set(main_bar_scale());
    SCALE_BITS.store(SCALE.get().to_bits(), Relaxed);
    let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "lnk")).collect()
}

/// What the bar waits for before it shows: pins and buttons, then the rest of the icons without it.
unsafe fn first_buttons(name: &str, links: &[PathBuf]) {
    let from = Instant::now();
    PINS.with_borrow_mut(|p| p.drain(..).for_each(|p| { DestroyIcon(p.icon); }));
    PINS.set(load_pin_files(links.to_vec(), None, true));
    refresh_buttons();
    let shown = from.elapsed();
    let mut busy = std::time::Duration::ZERO;
    while !apps::loader::idle() && from.elapsed().as_secs() < 30 {
        let t = Instant::now();
        apps::loader::arrived();
        busy = busy.max(t.elapsed());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let blank = PINS.with_borrow(|p| p.iter().filter(|p| p.icon.is_null()).count());
    eprintln!("{name:<34} buttons after {shown:.1?}, last icon after {:.1?}, longest stop {busy:.1?}, pins without an icon {blank}", from.elapsed());
}

#[test]
#[ignore = "measures this PC"]
fn start_costs() {
    unsafe {
        let links = prepare();
        let file = std::env::temp_dir().join(format!("start-costs-{}.bin", std::process::id()));
        for round in 0..2 {
            let (links, file) = (links.clone(), file.clone());
            std::thread::spawn(move || {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                SCALE.set(main_bar_scale());
                if round == 0 { first_buttons("icons on the bar's thread", &links); }
                EXE_ICONS.with_borrow_mut(|m| m.clear());
                META.with_borrow_mut(|m| m.clear());
                apps::loader::start_from(Some(file.clone()));
                first_buttons(if round == 0 { "icons from workers, first run" } else { "icons from workers, second run" }, &links);
                apps::loader::save_to(&file);
            }).join().unwrap();
        }
        let _ = std::fs::remove_file(file);
    }
}

/// How often this thread was switched away from: a wait for another process or thread is one each.
unsafe fn switches() -> u32 {
    #[link(name = "ntdll", kind = "raw-dylib")]
    unsafe extern "system" { fn NtQuerySystemInformation(class: u32, out: *mut u8, size: u32, need: *mut u32) -> i32; }
    let (pid, tid) = (std::process::id() as usize, windows_sys::Win32::System::Threading::GetCurrentThreadId() as usize);
    let mut b = vec![0u64; 1 << 20];
    if NtQuerySystemInformation(5, b.as_mut_ptr() as *mut u8, 8 << 20, null_mut()) != 0 { return 0; }
    let p = b.as_ptr() as *const u8;
    let mut at = 0usize;
    loop {
        let (next, threads) = (*(p.add(at) as *const u32) as usize, *(p.add(at + 4) as *const u32) as usize);
        if *(p.add(at + 0x50) as *const usize) == pid {
            for t in 0..threads {
                let q = p.add(at + 0x100 + t * 0x50);
                if *(q.add(0x30) as *const usize) == tid { return *(q.add(0x40) as *const u32); }
            }
        }
        if next == 0 { return 0; }
        at += next;
    }
}

/// The bar as this PC has it, painted over and over: what a frame costs, and whether it asks for another one without a change.
#[test]
#[ignore = "measures this PC"]
fn frame_costs() {
    unsafe {
        let links = prepare();
        PINS.set(load_pin_files(links, None, true));
        refresh_buttons();
        refresh_status_parts();
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, -3000, 1920, bar_h(), null_mut(), null_mut(), null_mut(), null());
        eprintln!("style {} opacity {} busy at rest:", style().name(), i18n::style::bar_opacity());
        for round in 0..3 {
            widgets::poll();
            let mut line = String::new();
            for _ in 0..24 {
                InvalidateRect(hwnd, null(), 0);
                let (s, t) = (switches(), Instant::now());
                paint::paint(hwnd);
                let took = t.elapsed().as_secs_f64() * 1000.0;
                line += &format!("{took:.1}{}/{} ", if BUSY.get() { "+" } else { "" }, switches() - s);
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
            eprintln!("round {round}: {line}");
        }
        DestroyWindow(hwnd);
    }
}

unsafe fn refresh_status_parts() { buttons::refresh_battery(false); poll_volume(); read_wifi(); }

#[test]
#[ignore = "measures this PC"]
fn ui_costs() {
    unsafe {
        prepare();
        time("refresh_buttons", 30, refresh_buttons);
        let wins: Vec<HWND> = BTNS.with_borrow(|b| b.iter().flat_map(|b| b.wins.clone()).collect());
        time("refresh_buttons, all metas old", 10, || { META.with_borrow_mut(|m| m.clear()); refresh_buttons(); });
        time("view_sig", 50, || { view_sig(); });
        time("find_other", 50, || { find_other("Shell_TrayWnd"); });
        time("poll_volume", 20, || poll_volume());
        time("read_wifi", 20, read_wifi);
        time("refresh_discord", 20, || refresh_discord());
        time("pins rescan", 20, pins::rescan_if_changed);
        time("work_area_drifted", 20, || { work_area_drifted(); });
        time("widgets::poll", 20, || { widgets::poll(); });
        time("shortcuts::reload", 20, i18n::shortcuts::reload);
        time("quiet", 20, || { quiet::tick(); quiet::reload(); });
        time("fullscreen_now", 50, || { fullscreen_now(null_mut()); });
        time("front_covers", 50, || { front_covers(null_mut(), [0, 0, 100, 40]); });
        time("fullscreen_monitors", 50, || { fullscreen::fullscreen_monitors(null_mut()); });
        time("work areas drifted, other screens", 20, || { second::drifted(None); });
        time("ours_to_hide", 50, || { ours_to_hide(); });
        time("monitors", 50, || { second::others(); });
        time("devbat list", 50, || { devbat::list(); });
        time("clock_texts", 50, || { clock_texts(); });
        time("prune_eject_icons", 5, buttons::prune_eject_icons);
        time("brightness_fast", 5, || { fly::brightness_fast(); });
        time("style reads", 50, || { style(); i18n::style::glass_cfg(); i18n::style::atmos::changed(); i18n::style::custom_colors(); i18n::style::autohide_mode(); });
        time("native toast windows", 20, || native_toast::look_costs());
        time("battery", 20, || buttons::refresh_battery(false));
        time("battery with overlay", 20, || buttons::refresh_battery(true));
        time("notif::poll", 5, || notif::poll(false));
        time("toast host", 5, || { detect_native_toast_host(); });
        time("menus of the front app", 20, || { menubar::front_costs(); });
        time("app_name", 20, || { wins.first().map(|&w| mac::real_name(&exe_of(w), w, "")); });
    }
}
