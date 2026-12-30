//! topbar: an optional menu bar along the top of the main bar's monitor, like the one on a Mac (`topbar-menu-bar.txt`,
//! off by default): the system menu, the app in front with its menus, and at the right the status and the clock.
//! It stands still while the bar itself is at the top, and goes away under a fullscreen app.

use super::*;

mod appmenus;
mod draw;
pub(crate) mod menus;
mod meter_menu;
mod meters;
mod model;
mod skin;
#[cfg(test)]
mod tests;
mod told;
mod wnd;
use meters::Meter;
pub(crate) use model::Part;
use model::label;

const CLASS: &str = "WinRustMenuBar";
const HEIGHT: i32 = 28; // until `Opt::MenuBarSize` says another one
const ORDER_FILE: &str = "topbar-menu-bar-order.txt"; // one name of `model::RIGHT` per line

/// What the bar shows; the same content is not painted twice.
#[derive(Clone, Default, PartialEq)]
struct Content {
    app: isize,
    name: String,
    menus: Vec<appmenus::Title>,
    status: Vec<(Part, String)>, // a symbol, a reading, or the clock's text
    trails: Vec<(Meter, Vec<u8>)>, // the small graphs
}

#[derive(Default)]
struct State {
    hwnd: isize,
    content: Content,
    spans: Vec<(Part, (i32, i32))>, // where each part was painted, client px
    hot: Option<Part>,
    open: Option<Part>, // whose menu this bar opened last
    press: Option<wnd::Press>,
    order: Option<Vec<usize>>, // of `model::RIGHT`; None: not read yet
}

thread_local! {
    static ST: RefCell<State> = RefCell::new(State::default());
}

/// Switched on, and with a place to stand: not with the bar at the same edge.
fn active() -> bool {
    opt(Opt::MenuBar) != 0 && !at_top()
}

pub(crate) fn height() -> i32 {
    if active() { sc(match opt(Opt::MenuBarSize) as i32 { h @ 20..=48 => h, _ => HEIGHT }) } else { 0 }
}

/// Whether the right end shows `part`.
fn on(part: Part) -> bool {
    let icons = opt(Opt::NoMenuBarStatus) == 0;
    match part {
        Part::Meter(m) => opt(meters::switch(m)) != 0,
        Part::Network => icons && opt(Opt::NoMenuBarNet) == 0,
        Part::Sound => icons && opt(Opt::NoMenuBarSound) == 0,
        Part::Battery => icons && opt(Opt::NoMenuBarBattery) == 0 && BAT.get().0 >= 0,
        Part::Search => icons && opt(Opt::NoMenuBarSearch) == 0,
        Part::Clock => opt(Opt::NoMenuBarClock) == 0,
        _ => true,
    }
}

/// The main bar leaves `part` out: the menu bar shows it, and the user wants to see each thing once (`Opt::MenuBarOnce`).
/// The bars of other monitors have no menu bar over them and keep theirs.
pub(crate) fn instead(part: Part) -> bool {
    opt(Opt::MenuBarOnce) != 0 && active() && on(part) && !second::elsewhere()
}

/// The same for a line of the bar's own pills ("CPU 9%").
pub(crate) fn shows_reading(line: &str) -> bool {
    [("CPU ", Meter::Cpu), ("RAM ", Meter::Memory), ("GPU ", Meter::Gpu), ("↓", Meter::Traffic)]
        .iter().any(|(start, m)| line.starts_with(start) && instead(Part::Meter(*m)))
}

/// On screen now: there is a strip for a panel to hang from.
fn up() -> bool {
    let h = hwnd();
    !h.is_null() && unsafe { IsWindowVisible(h) } != 0
}

fn order() -> Vec<usize> {
    ST.with_borrow_mut(|s| s.order.get_or_insert_with(|| {
        let names = model::RIGHT.map(|r| r.1);
        i18n::corner::parse(&std::fs::read_to_string(options::appdata_file(ORDER_FILE)).unwrap_or_default(), &names)
    }).clone())
}

fn save_order(order: &[usize]) {
    let text: String = order.iter().filter_map(|&i| model::RIGHT.get(i)).map(|r| format!("{}\n", r.1)).collect();
    let _ = std::fs::write(options::appdata_file(ORDER_FILE), text);
}

/// The order and the looks of the meters are what their files say again: Settings changed them, or everything goes back to the start.
pub(crate) fn reload_order() {
    ST.with_borrow_mut(|s| s.order = None);
    meters::strip::reload();
}

pub(crate) fn reset_order() {
    let _ = std::fs::remove_file(options::appdata_file(ORDER_FILE));
    let _ = std::fs::remove_file(options::appdata_file(winrust_common::meter_look::FILE));
    reload_order();
}

/// The work area `work` of the monitor `mon` without the menu bar's strip.
pub(crate) fn below(mon: [i32; 4], work: [i32; 4]) -> [i32; 4] {
    if active() && mon == barmon::rect() { model::below(mon, work, height()) } else { work }
}

fn hwnd() -> HWND {
    ST.with_borrow(|s| s.hwnd as HWND)
}

/// Makes, places or removes the window: called whenever the bar itself is placed.
pub(crate) unsafe fn sync() {
    let mut h = hwnd();
    if !active() {
        if !h.is_null() {
            meters::panel::close();
            explorer_appbar::remove(h);
            DestroyWindow(h);
            ST.set(State::default());
        }
        return;
    }
    if h.is_null() {
        h = wnd::create();
        if h.is_null() { return; }
        ST.with_borrow_mut(|s| s.hwnd = h as isize);
    }
    let mon = barmon::rect();
    if explorer_appbar::enabled() {
        explorer_appbar::sync_bar(h, 0, mon, workarea::Edge::Top, height());
    } else {
        explorer_appbar::remove(h);
    }
    // a side bar reaches up to the corner of the screen: this one begins beside it
    let side = if vert() && !i18n::style::autohide() { bar_h() } else { 0 };
    let left = mon[0] + if i18n::style::side() == i18n::style::Side::Left { side } else { 0 };
    SetWindowPos(h, HWND_TOPMOST, left, mon[1], mon[2] - mon[0] - side, height(), SWP_NOACTIVATE);
    InvalidateRect(h, null(), 0);
    wake();
}

/// The app in front, a fullscreen app or the second changed: shows what is new, and only then paints.
pub(crate) unsafe fn wake() {
    let h = hwnd();
    if h.is_null() { return; }
    let hide = FULLSCREEN.load(Relaxed);
    if hide == (IsWindowVisible(h) != 0) {
        ShowWindow(h, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
    }
    if hide { return; }
    meters::tick();
    if !fly::is_open(fly::Kind::Menu) && ST.with_borrow_mut(|s| s.open.take()).is_some() { InvalidateRect(h, null(), 0); }
    let content = read();
    let recolored = skin::look(h);
    if recolored || ST.with_borrow(|s| s.content != content) {
        ST.with_borrow_mut(|s| s.content = content);
        InvalidateRect(h, null(), 0);
    }
}

/// `--preview menubar <window>`: the strip with the menus of that window; what WinRust's own menus offer is shown, not done.
pub(crate) unsafe fn preview(app: Option<String>) {
    opt_vals()[Opt::MenuBar as usize].store(1, Relaxed);
    APP_FG.set(app.and_then(|a| a.parse::<isize>().ok()).unwrap_or_default() as HWND);
    if let Ok(more) = std::env::var("WINRUST_MENU_BAR") { // "cpu,traffic,once": what else to show
        let wants = |s: &str| more.split([',', ';']).any(|m| m == s) as u32;
        for (part, name) in model::RIGHT { if let Part::Meter(m) = part { opt_vals()[meters::switch(m) as usize].store(wants(name), Relaxed); } }
        opt_vals()[Opt::MenuBarLook as usize].store(wants("mac"), Relaxed);
        if let Some(text) = more.split_once(';').map(|m| m.1) { // "cpu;all show=2|cpu graph=3"
            meters::strip::pretend(winrust_common::meter_look::Looks::parse(&text.replace('|', "\n")));
        }
    }
    refresh_status();
    sync();
    SetTimer(null_mut(), 0, 1000, Some(preview_tick));
}

unsafe extern "system" fn preview_tick(_: HWND, _: u32, _: usize, _: u32) {
    wake();
}

/// The app the menus belong to: the last window in front that is not ours. None on the desktop.
unsafe fn front() -> Option<HWND> {
    let w = APP_FG.get();
    if w.is_null() || IsWindow(w) == 0 || IsWindowVisible(w) == 0 || IsIconic(w) != 0 || native_toast::is_banner(w) { return None; }
    let mut cls = [0u16; 64];
    let n = GetClassNameW(w, cls.as_mut_ptr(), 64).max(0) as usize;
    (!matches!(String::from_utf16_lossy(&cls[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")).then_some(w)
}

unsafe fn read() -> Content {
    let app = front();
    let known = ST.with_borrow(|s| (s.content.app == app.map_or(0, |w| w as isize) && !s.content.name.is_empty()).then(|| s.content.name.clone()));
    let name = known.unwrap_or_else(|| match app {
        Some(w) => name_of(w),
        None => t!("Рабочий стол", "Desktop", pt: "Área de trabalho", es: "Escritorio", zh: "桌面", tw: "桌面").to_string(),
    });
    let menus = if opt(Opt::NoMenuBarMenus) == 0 { app.map(|w| appmenus::titles(w)).unwrap_or_default() } else { Vec::new() };
    let trails = Meter::ALL.into_iter().filter(|&m| on(Part::Meter(m))).map(|m| (m, meters::strip::readings(m)))
        .filter(|&(_, n)| n > 0).map(|(m, n)| (m, meters::trail(m, n))).collect();
    Content { app: app.map_or(0, |w| w as isize), name, menus, status: status(), trails }
}

unsafe fn name_of(w: HWND) -> String {
    let exe = exe_of(w);
    let name = mac::real_name(&exe, w, "");
    if !name.is_empty() { return name; }
    let title = win_title(w);
    if is_app_frame(&exe) || exe.is_empty() { title } else { mac::app_name(&exe) }
}

/// The right end, in the user's order: the meters, network, sound, battery, search and the clock.
unsafe fn status() -> Vec<(Part, String)> {
    order().into_iter().filter_map(|i| model::RIGHT.get(i)).map(|r| r.0).filter(|&p| on(p)).map(|p| (p, match p {
        Part::Meter(m) => meters::reading(m),
        Part::Network => tray_grid::net_glyph(net()).0.to_string(),
        Part::Sound => { let (vol, muted) = VOL.get(); tray_grid::vol_glyph(vol, muted).to_string() }
        Part::Battery => { let (pct, ac) = BAT.get(); tray_grid::bat_glyph(pct, ac).to_string() }
        Part::Search => SEARCH_GLYPH.to_string(),
        _ if skin::mac_like() => skin::clock(),
        _ => { let (time, date) = clock_texts(); format!("{date}   {time}").replace('\n', " ") }
    })).collect()
}

#[cfg(test)]
pub(crate) unsafe fn front_costs() { APP_FG.set(GetForegroundWindow()); read(); }
