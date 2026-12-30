use super::*;

unsafe fn picture_icon(c: u8) -> HICON {
    Picture { side: 8, px: vec![[c, 0, 0, 255]; 64] }.icon()
}

unsafe fn done(key: &str, icon: HICON) -> Done {
    Done { generation: GENERATION.get(), slot: 0, key: key.into(), icon: icon as isize, picture: Picture::of(icon) }
}

unsafe fn destroy(old: Vec<HICON>) -> usize {
    old.into_iter().filter(|ic| !ic.is_null()).map(|ic| DestroyIcon(ic)).filter(|&ok| ok != 0).count()
}

#[test]
fn a_failed_icon_is_asked_for_a_few_times_and_a_loaded_one_once() {
    assert_eq!(next(None), Some(Ask::Waiting(0)));
    assert_eq!(next(Some(Ask::Waiting(1))), None, "one request at a time");
    assert_eq!(next(Some(Ask::Here)), None);
    let (mut now, mut asked) = (None, 0);
    while let Some(n) = next(now) {
        now = Some(answered(Some(n), false));
        asked += 1;
    }
    assert_eq!(asked, MAX_TRIES);
    assert_eq!(answered(Some(Ask::Waiting(2)), true), Ask::Here);
}

#[test]
fn the_same_picture_changes_nothing_and_a_new_one_takes_its_place() {
    unsafe {
        let key = r"c:\app.exe";
        let mut old = Vec::new();
        assert!(take(done(key, picture_icon(1)), &mut old), "the first one");
        let shown = EXE_ICONS.with_borrow(|m| m[key]);
        assert!(!take(done(key, picture_icon(1)), &mut old), "loaded again: nothing to repaint");
        assert_eq!(EXE_ICONS.with_borrow(|m| m[key]), shown);
        assert!(take(done(key, picture_icon(2)), &mut old));
        assert_ne!(EXE_ICONS.with_borrow(|m| m[key]), shown);
        assert!(!take(done(key, null_mut()), &mut old), "a failure keeps what is shown");
        assert!(!EXE_ICONS.with_borrow(|m| m[key]).is_null());
        let late = Done { generation: 77, ..done(key, picture_icon(3)) };
        assert!(!take(late, &mut old), "asked for before the size changed");
        assert_eq!(destroy(old), 3, "each icon that is not shown is given back once");
        assert!(take(done("aumid:none", null_mut()), &mut Vec::new()), "no such app: the next guess is due");
        assert_eq!(EXE_ICONS.with_borrow(|m| m["aumid:none"]), null_mut());
    }
}

#[test]
fn a_pin_gets_its_icon_and_keeps_it_when_the_shell_has_none() {
    unsafe {
        let pin = |name: &str| Pin { lnk: wide(name), target: r"c:\a.exe".into(), args: String::new(), aumid: String::new(), icon: null_mut(), file_manager: false };
        PINS.set(vec![pin("a.lnk"), pin("b.lnk"), pin("a.lnk")]);
        let icon = |i: usize| PINS.with_borrow(|p| p[i].icon);
        let key = pin_name(&wide("a.lnk"), r"c:\a.exe");
        let mut old = Vec::new();
        assert!(take(done(&key, picture_icon(1)), &mut old));
        assert!(!icon(0).is_null() && icon(1).is_null() && !icon(2).is_null());
        assert_ne!(icon(0), icon(2), "each pin owns its icon");
        assert!(!take(done(&key, null_mut()), &mut old));
        assert!(!icon(0).is_null());
        assert!(!take(done(&key, picture_icon(1)), &mut old));
        assert_eq!(destroy(old), 1);
        assert_eq!(destroy(PINS.take().into_iter().map(|p| p.icon).collect()), 2);
    }
}

#[test]
fn a_worker_loads_at_the_size_of_the_bar_that_asked() {
    unsafe {
        SCALE.set(1.75);
        let px = icon_px();
        assert!(shared::spawn(work));
        LIVE.set(true);
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(icon("size", move || { tx.send((icon_px(), std::thread::current().id())).unwrap(); null_mut() }).is_none(), "not here yet");
        let (got, thread) = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
        assert_eq!(got, px);
        assert_ne!(thread, std::thread::current().id());
    }
}
