//! Closing a card by hand: it stays closed, a slip of the hand is no miss, and (by hand: `--ignored`) the window itself.

use super::*;
use super::input::{PressTarget, match_press_release, release_target};
use super::model::{CardAction, MAX_VISIBLE, ToastCard, ToastSource};
use super::queue::NotifyQueue;
use super::wnd::{HOST, present_card, tick_and_render};
use std::time::{Duration, Instant};

fn card(n: u32) -> ToastCard {
    ToastCard::new(ToastSource::App { notif_id: n, aumid: "test.app".into() }, "Test".into(), format!("Card {n}"), "Text".into(), "10:00".into(), 6000)
}

fn queue(n: u32) -> NotifyQueue {
    let mut q = NotifyQueue::new();
    for i in 1..=n { q.push(card(i), MAX_VISIBLE); }
    q
}

#[test]
fn the_pointer_does_not_bring_back_a_card_that_was_closed() {
    let mut q = queue(1);
    let uid = q.visible[0].uid;
    assert!(q.begin_dismiss(uid));
    q.set_hover(Some(uid));
    assert!(q.visible[0].leaving && !q.visible[0].hovered);
    let mut q = queue(2);
    let uid = q.visible[0].uid;
    q.dismiss_all();
    q.set_hover(Some(uid));
    assert!(q.visible.iter().all(|c| c.leaving));
    // one whose time ran out can still be caught
    let mut q = queue(1);
    let uid = q.visible[0].uid;
    q.tick(7000.0);
    assert!(q.visible[0].leaving);
    q.set_hover(Some(uid));
    assert!(!q.visible[0].leaving);
}

#[test]
fn a_new_card_does_not_push_away_the_one_under_the_hand() {
    let mut q = queue(3);
    let oldest = q.visible.last().unwrap().uid;
    q.set_hover(Some(oldest));
    q.rebalance_visible(2);
    assert!(q.find(oldest).is_some() && q.visible.len() == 2);
    q.rebalance_visible(0);
    assert!(q.visible.is_empty());
}

#[test]
fn a_click_counts_although_the_cards_slid_under_it() {
    let (x, body) = (Some(PressTarget::CardBtn(1, CardAction::Dismiss)), Some(PressTarget::CardBody(2)));
    let click = |down, up, there| match_press_release(down, release_target(down, (100, 100), up, 6, || there));
    assert_eq!(click(x, (103, 98), body), x);
    assert_eq!(click(x, (110, 100), x), x);
    assert_eq!(click(x, (130, 100), body), None);
    assert_eq!(click(None, (100, 100), body), None);
}

/// Shows real cards for some seconds and closes them with messages of the mouse, as Windows sends them. The pointer itself
/// stays where the user has it. Run with `--ignored`.
#[test]
#[ignore]
fn the_window_closes_its_cards_every_time() {
    unsafe {
        SCALE.set(1.0);
        let pump = |ms: u64| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                let mut m: MSG = zeroed();
                while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if !(WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m.message) && m.message != 0x02A3 { DispatchMessageW(&m); } // not the user's own mouse
                }
                std::thread::sleep(Duration::from_millis(4));
            }
        };
        let send = |msg: u32, down: bool, x: i32, y: i32| {
            let hwnd = HOST.with_borrow(|h| h.hwnd);
            let mut p = POINT { x, y };
            ScreenToClient(hwnd, &mut p);
            SendMessageW(hwnd, msg, down as usize, (p.x & 0xFFFF | (p.y & 0xFFFF) << 16) as isize);
        };
        let rect = || HOST.with_borrow(|h| h.last_layout.as_ref().unwrap().cards[0].target);
        let left = || HOST.with_borrow(|h| h.queue.visible.iter().filter(|c| !c.leaving).count());
        for round in 0..6 {
            present_card(card(round));
            assert_eq!(left(), 1, "no card: notifications are off or something is full screen");
            pump(if round % 2 == 0 { 500 } else { 150 }); // also while it is still coming in
            let r = rect();
            let (cx, cy) = ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2);
            match round / 2 {
                0 => { // a flick of 70 px
                    send(WM_LBUTTONDOWN, true, cx, cy);
                    pump(20);
                    send(WM_MOUSEMOVE, true, cx + 30, cy);
                    pump(20);
                    send(WM_LBUTTONUP, false, cx + 70, cy);
                }
                1 => { // slowly, past a third
                    send(WM_LBUTTONDOWN, true, cx, cy);
                    for i in 1..=14 { pump(16); send(WM_MOUSEMOVE, true, cx - 10 * i, cy); }
                    pump(150);
                    send(WM_LBUTTONUP, false, cx - 140, cy);
                }
                _ => { // the close button with a hand that shakes, and the pointer moves on over the card
                    let (x, y) = (r[2] - 22, r[1] + 22);
                    pump(400);
                    send(WM_LBUTTONDOWN, true, x, y);
                    pump(40);
                    send(WM_LBUTTONUP, false, x + 3, y + 2);
                    for i in 0..5 { pump(16); send(WM_MOUSEMOVE, false, cx + i, cy); }
                }
            }
            assert_eq!(left(), 0, "round {round}");
            pump(900);
            assert!(HOST.with_borrow(|h| h.queue.visible.is_empty() && !h.shown), "round {round}: it is gone");
        }
        // a short slow move: it stays
        present_card(card(9));
        pump(500);
        let r = rect();
        send(WM_LBUTTONDOWN, true, r[0] + 100, r[1] + 20);
        send(WM_MOUSEMOVE, true, r[0] + 140, r[1] + 20);
        pump(300);
        send(WM_LBUTTONUP, false, r[0] + 140, r[1] + 20);
        assert_eq!(left(), 1);
        tick_and_render(HOST.with_borrow(|h| h.hwnd));
        super::api::on_destroy();
    }
}
