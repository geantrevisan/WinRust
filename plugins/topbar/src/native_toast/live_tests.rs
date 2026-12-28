//! Against a real banner: post a notification titled "Teste do WinRust" with a reply field (placeholder "Responder"), two
//! buttons and a picture, then `cargo test -p topbar --bin topbar -- --ignored a_real_banner --nocapture`. The part that
//! writes takes the keyboard for a moment, so it runs only when nobody used the computer for a while.

use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const TITLE: &str = "Teste do WinRust";

fn wait<T>(ms: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let from = std::time::Instant::now();
    while from.elapsed().as_millis() < ms as u128 {
        if let Some(v) = f() { return Some(v); }
        thread::sleep(std::time::Duration::from_millis(30));
    }
    None
}

unsafe fn idle() -> u32 {
    let mut l = LASTINPUTINFO { cbSize: 8, dwTime: 0 };
    GetLastInputInfo(&mut l);
    windows_sys::Win32::System::SystemInformation::GetTickCount().wrapping_sub(l.dwTime)
}

unsafe fn type_in(text: &str) {
    for c in text.encode_utf16() {
        for up in [0, KEYEVENTF_KEYUP] {
            let ki = KEYBDINPUT { wVk: 0, wScan: c, dwFlags: KEYEVENTF_UNICODE | up, time: 0, dwExtraInfo: 0 };
            SendInput(1, &INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }, size_of::<INPUT>() as i32);
        }
    }
}

#[test]
#[ignore = "needs a notification on the screen"]
fn a_real_banner_is_read_written_in_and_answered() {
    unsafe {
        let _com = crate::notif_activate::com_guard(windows::Win32::System::Com::COINIT_MULTITHREADED);
        let a = read::automation().unwrap();
        let up = || banners().into_iter().filter(|&w| is_up(w)).find_map(|w| Some((w, read::toasts(&a, w).ok()?.into_iter().find(|t| t.texts().0 == TITLE)?)));
        let (w, toast) = wait(20_000, up).expect("no banner");
        let from = now_ms();
        let note = toast.texts();
        let picture = picture::of(w, &toast);
        println!("picture {:?} px after {} ms", picture.as_ref().map(|p| p.0.0), now_ms() - from);
        assert!(picture.is_some());
        let read::Look::Cards(seen) = read::look(w, std::slice::from_ref(&note)) else { panic!("not for a card") };
        add(&seen, std::slice::from_ref(&note), false);
        let ask = of(&note.0, &note.1).0.unwrap();
        println!("{ask:?}");
        assert_eq!((ask.hint.as_deref(), ask.send.as_str(), ask.buttons.len()), (Some("Responder"), "Enviar", 1));
        if idle() < 15_000 {
            println!("somebody is at the computer ({} ms): writing is left out", idle());
            act(ask.id, Act::Press(0));
            assert!(wait(3000, || changes().into_iter().find(|c| c.2 == Change::Done)).is_some());
            assert!(wait(3000, || lock(&LIVE).is_empty().then_some(())).is_some());
            return;
        }
        let before = GetForegroundWindow();
        act(ask.id, Act::Write);
        let state = |ok: &dyn Fn(&Ask) -> bool| wait(3000, || lock(&LIVE).first().map(|l| l.ask.clone()).filter(|a| ok(a)));
        assert!(state(&|a| a.typing).is_some(), "the field took no focus");
        assert!(is_banner(GetForegroundWindow()));
        type_in("Olá, tudo bem");
        println!("{:?}", state(&|a| a.text == "Olá, tudo bem").expect("the text did not arrive"));
        thread::sleep(std::time::Duration::from_secs(2));
        println!("still up while writing: {}", !lock(&LIVE).is_empty());
        act(ask.id, Act::Send);
        assert!(wait(3000, || changes().into_iter().find(|c| c.2 == Change::Done)).is_some());
        let class = |w: HWND| { let mut c = [0u16; 64]; let n = GetClassNameW(w, c.as_mut_ptr(), 64).max(0) as usize; format!("{w:?} {}", String::from_utf16_lossy(&c[..n])) };
        println!("before {}, now {}", class(before), class(GetForegroundWindow()));
        hand_back();
        for _ in 0..6 { println!("after {}", class(GetForegroundWindow())); thread::sleep(std::time::Duration::from_millis(100)); }
        println!("back in front: {}", wait(1500, || (GetForegroundWindow() == before).then_some(())).is_some());
    }
}
