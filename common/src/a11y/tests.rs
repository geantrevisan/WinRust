use super::*;

fn at(id: i32, left: i32) -> Item { Item::new(id, Role::Button, format!("i{id}"), RECT { left, top: 0, right: left + 10, bottom: 10 }) }

#[test]
fn an_act_survives_the_message_it_travels_in() {
    for a in [Act::Press, Act::Focus, Act::Level(0.0), Act::Level(0.25), Act::Level(1.0)] {
        assert_eq!(unpack(pack(a)), Some(a));
    }
    assert_eq!(unpack(pack(Act::Level(7.0))), Some(Act::Level(1.0)));
    assert_eq!((unpack(FOCUS_MOVED), unpack(CHANGED), unpack(0)), (None, None, None));
}

#[test]
fn a_reader_walks_from_the_first_item_to_the_last_and_stops() {
    let list = [at(4, 0), at(9, 10), at(2, 20)];
    assert_eq!((beside(&list, 4, false), beside(&list, 9, false), beside(&list, 2, false)), (Some(9), Some(2), None));
    assert_eq!((beside(&list, 2, true), beside(&list, 4, true), beside(&list, 77, false)), (Some(9), None, None));
}

#[test]
fn the_item_drawn_last_is_the_one_under_the_pointer() {
    let mut list = vec![at(1, 0), at(2, 5)];
    assert_eq!((under(&list, POINT { x: 2, y: 2 }), under(&list, POINT { x: 7, y: 2 }), under(&list, POINT { x: 15, y: 2 })), (Some(1), Some(2), None));
    list[1].rect.right = 5; // empty
    assert_eq!(under(&list, POINT { x: 7, y: 2 }), Some(1));
}

#[test]
fn what_is_scrolled_away_is_off_screen() {
    let r = |top, bottom| RECT { left: 0, top, right: 10, bottom };
    assert!(off_screen(&r(-20, 0), 100, 100) && off_screen(&r(100, 120), 100, 100) && off_screen(&r(5, 5), 100, 100));
    assert!(!off_screen(&r(-5, 5), 100, 100));
}

#[test]
fn each_kind_offers_only_what_it_can_do() {
    use windows::Win32::UI::Accessibility::*;
    let r = RECT { left: 0, top: 0, right: 1, bottom: 1 };
    let offered = |i: Item| [UIA_InvokePatternId, UIA_TogglePatternId, UIA_RangeValuePatternId, UIA_ValuePatternId, UIA_SelectionItemPatternId].map(|p| provider::offers(&i, p));
    assert_eq!(offered(Item::new(1, Role::Button, "", r)), [true, false, false, false, false]);
    assert_eq!(offered(Item::new(1, Role::Switch, "", r).state(State::On(true))), [false, true, false, false, false]);
    assert_eq!(offered(Item::new(1, Role::Slider, "", r).state(State::Level(0.5))), [false, false, true, false, false]);
    assert_eq!(offered(Item::new(1, Role::Choice, "", r).value("x")), [true, false, false, true, false]);
    assert_eq!(offered(Item::new(1, Role::Line, "", r).state(State::Selected(false))), [true, false, false, false, true]);
    assert_eq!(offered(Item::new(1, Role::Text, "", r).value("x")), [false; 5]);
}
