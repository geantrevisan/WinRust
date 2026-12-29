//! Where the open panel hangs, so that a panel or menu it leads to opens at the same place: the main bar, another monitor's
//! bar, or the menu bar at the top of the screen.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Host {
    #[default]
    Main,
    Bar(HWND),
    /// Under the menu bar: `x` of its left edge (`right`: of its right edge) and its top, screen px.
    Strip { x: i32, top: i32, right: bool },
}

thread_local! { static HUNG: Cell<(HWND, Host)> = const { Cell::new((null_mut(), Host::Main)) }; } // the panel under the menu bar

/// The host of the open panel.
pub(super) unsafe fn host() -> Host {
    let hw = FH.get();
    if hw.is_null() { return Host::Main; }
    let (hung, place) = HUNG.get();
    if hung == hw { return place; }
    let monitor = |w| MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
    let here = monitor(hw);
    crate::second::bars().into_iter().map(|(bar, _)| bar).find(|&bar| monitor(bar) == here).map_or(Host::Main, Host::Bar)
}

/// Moves the panel just opened so that it hangs from `top` (screen px) with its left edge at `x`, or its right edge there:
/// what the menu bar at the top of the screen opens.
pub(crate) fn drop_from(x: i32, top: i32, right: bool) {
    if FLY.get().is_none() { return; }
    HUNG.set((FH.get(), Host::Strip { x, top, right }));
    pos::hang(x, top, right);
}

/// `toggle` for a panel that another one leads to: it opens where that one was.
pub(super) unsafe fn toggle_on(k: Kind, host: Host) {
    toggle(k);
    match host {
        Host::Main => {}
        Host::Bar(bar) => move_to_bar(k, bar, crate::at_top()),
        Host::Strip { x, top, right } => if is_open(k) { drop_from(x, top, right) },
    }
}

/// The menu of something in the open panel, at the pointer, on the monitor of that panel.
pub(super) unsafe fn tile_menu(head: Option<(HICON, &'static str, String, String)>, items: Vec<MItem>, pick: impl FnOnce(usize) + 'static) {
    let host = host();
    let mut pt: POINT = zeroed();
    match host {
        Host::Bar(bar) => _ = crate::second::at_monitor(bar, || GetCursorPos(&mut pt)),
        _ => _ = GetCursorPos(&mut pt),
    }
    let anchor = if vert() { pt.y } else { pt.x };
    menu(anchor, head, items, pick);
    match host {
        Host::Main => {}
        Host::Bar(bar) => move_menu(anchor, bar, crate::at_top()),
        Host::Strip { top, .. } => if is_open(Kind::Menu) {
            HUNG.set((FH.get(), host)); // what the menu leads back to hangs where the panel did
            pos::hang(pt.x - sc(size(Kind::Menu).0) / 2, top, false);
        },
    }
}

/// For how long "Do not disturb" is on.
pub(super) unsafe fn quiet_menu() {
    tile_menu(None, crate::quiet::choices(), |i| unsafe { crate::quiet::choose(i) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_reached_from_one_under_the_menu_bar_hangs_there_too() {
        let _guard = crate::fly::tests::fly_tests::START_PANEL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            init(GetModuleHandleW(null()));
            close_now();
            toggle(Kind::Wifi);
            assert_eq!(host(), Host::Main);
            let below = FIN.get().1;
            close_now();
            toggle(Kind::Quick);
            drop_from(600, 40, true);
            let up = FIN.get();
            assert_eq!(host(), Host::Strip { x: 600, top: 40, right: true });
            toggle_on(Kind::Wifi, host());
            assert!(is_open(Kind::Wifi));
            assert!(FIN.get().1 == up.1 && FIN.get().1 != below, "{:?} {up:?} {below}", FIN.get());
            tile_menu(None, vec![MItem::new("One")], |_| {});
            assert_eq!((FIN.get().1, FIN_TOP.get()), (up.1, true));
            toggle_on(Kind::Quick, host());
            assert_eq!(FIN.get(), up, "back to where it all began");
            close_now();
            assert_eq!(host(), Host::Main);
        }
    }
}
