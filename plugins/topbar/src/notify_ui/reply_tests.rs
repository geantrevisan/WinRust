use super::*;
use super::super::measure::layout_button_rows;
use super::super::model::actions_for;

fn card(ask: Option<Ask>) -> ToastCard {
    let c = ToastCard::new(ToastSource::App { notif_id: 1, aumid: "Chrome".into() }, "Google Chrome".into(), "Ana".into(), "Tudo bem?".into(), "10:00".into(), 6000);
    ToastCard { ask, ..c }
}

fn ask(text: &str, typing: bool) -> Ask {
    Ask { id: 7, buttons: vec!["Curtir".into()], hint: Some("Responder".into()), send: "Enviar".into(), text: text.into(), typing, caret: usize::MAX }
}

#[test]
fn a_card_offers_what_the_app_offers_and_nothing_else() {
    assert_eq!(actions_for(&card(None)), [CardAction::OpenApp]);
    assert_eq!(actions_for(&card(Some(ask("", false)))), [CardAction::Write, CardAction::Send, CardAction::Press(0)]);
    let only = Ask { id: 1, buttons: vec!["Permitir".into(), "Negar".into()], ..Ask::default() };
    assert_eq!(actions_for(&card(Some(only))), [CardAction::Press(0), CardAction::Press(1)]);
}

#[test]
fn a_card_closed_before_its_buttons_came_stays_closed() {
    let (now, mut closed) = (Instant::now(), Closed::default());
    closed.add(&card(None), now);
    assert!(!closed.take("Bia", "Tudo bem?", now));
    assert!(closed.take("Ana", "Tudo bem?", now + Duration::from_secs(6)));
    assert!(!closed.take("Ana", "Tudo bem?", now + Duration::from_secs(7)), "the same words said again are new");
    closed.add(&card(None), now);
    assert!(!closed.take("Ana", "Tudo bem?", now + Duration::from_secs(31)));
}

#[test]
fn a_card_answered_does_not_come_back_under_the_pointer() {
    let mut c = card(Some(ask("", false)));
    change_card(&mut c, Change::Done);
    assert!(c.leaving && c.closed);
}

#[test]
fn the_field_and_its_button_fill_a_row_of_their_own() {
    let (rows, n) = layout_button_rows(300, &[(CardAction::Write, 60), (CardAction::Send, 40), (CardAction::Press(0), 40)], 1.0);
    assert_eq!(n, 2);
    assert_eq!((rows[0].0, rows[1].0, rows[2].0), (0, 0, 1));
    assert_eq!(rows[1].1 + rows[1].2, 300);
    assert_eq!(layout_button_rows(300, &[(CardAction::Write, 60), (CardAction::Press(0), 40)], 1.0).0[0].2, 300);
}

#[test]
fn a_card_waits_while_it_can_be_answered_and_goes_after_that() {
    let mut c = card(Some(ask("", false)));
    assert!(c.held());
    assert!(!change_card(&mut c, Change::Gone));
    assert!(!c.held() && !c.leaving && c.remaining_ms <= 1500.0 && c.feedback.is_none());
    let mut c = card(Some(ask("oi", true)));
    assert!(change_card(&mut c, Change::Gone) && c.leaving); // Enter
    let mut c = card(Some(ask("oi", false)));
    change_card(&mut c, Change::Gone);
    assert!(!c.leaving && c.feedback.is_some()); // not sent: the user is told
    let mut c = card(Some(ask("oi", true)));
    assert!(change_card(&mut c, Change::Is(ask("oi", false))) && c.held());
    let mut c = card(Some(ask("", false)));
    change_card(&mut c, Change::Done);
    assert!(c.leaving);
}

#[test]
fn a_late_question_goes_to_its_own_card_only() {
    let mut c = card(None);
    assert!(belongs(&c, "Ana", "Tudo bem?") && !belongs(&c, "Ana", "Oi") && !belongs(&c, "Bia", "Tudo bem?"));
    change_card(&mut c, Change::Late(ask("", false), "Tudo bem?".into()));
    assert!(c.held() && !belongs(&c, "Ana", "Tudo bem?")); // it has its question now
    let hidden = ToastCard { body: String::new(), ..card(None) }; // the text is switched off
    assert!(belongs(&hidden, "Ana", "Oi"));
}

#[test]
fn a_long_reply_shows_its_end_and_the_caret_splits_it() {
    assert_eq!(visible_tail("abcdef", |t| t.len() <= 3), "def");
    assert_eq!(visible_tail("abc", |t| t.len() <= 3), "abc");
    assert_eq!(visible_tail("áé", |_| false), "é");
    assert_eq!(split_at_caret(&Ask { caret: 1, ..ask("éa", true) }), ("é", "a"));
    assert_eq!(split_at_caret(&ask("éa", true)), ("éa", ""));
}

#[test]
fn a_picture_shrinks_to_the_mean_of_its_pixels() {
    assert_eq!(scaled(&[0, 0xFF_FFFF, 0xFF_FFFF, 0], 2, 1), [0x7F_7F7F]);
    assert_eq!(scaled(&[0x10_2030], 1, 2), [0x10_2030; 4]);
}

/// `WINRUST_BAR_VIEW=<folder>` keeps the picture.
#[test]
fn the_card_paints_its_field_buttons_and_picture() {
    use super::super::{draw::RenderCard, measure::measure_card};
    unsafe {
        let mut token = 0usize;
        let si = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: 0, SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
        GdiplusStartup(&mut token, &si, null_mut());
        let (scale, w) = (1.0, 360);
        let (theme, fonts) = (CardTheme::live(), CardFonts::new(scale));
        let px = (0..48 * 48).map(|i| if (i / 48 / 8 + i % 48 / 8) % 2 == 0 { 0x00_8C7A } else { 0xFF_C83D }).collect();
        let who = |ask| ToastCard { picture: Some(Picture::new(48, px)), body: "Oi! Consegue ver o relat\u{f3}rio hoje?\nchat.example".into(), ..card(ask) };
        let one = who(Some(ask("", false)));
        let two = ToastCard { body: "Vou mandar o arquivo agora".into(), ..card(Some(ask("Perfeito, obrigado", true))) };
        let screen = GetDC(null_mut());
        let mut all = Vec::new();
        for c in [&one, &two] {
            let m = measure_card(screen, &fonts, c, w, scale);
            let mut dib = Dib::new(screen, w, m.height).unwrap();
            let frame = super::super::anim::ShapeFrame { shape: super::super::anim::CardShape { x: 0.0, y: 0.0, w: w as f32, h: m.height as f32, r: 14.0 }, opacity: 1.0, content_alpha: 1.0 };
            let item = RenderCard { card: c, frame, anchor: (0.0, 0.0), target: [0, 0, w, m.height], bridge: None, cap: None, thumb: None, app_icon: None, measure: &m, hot: None, pressed: None, focused: false };
            assert!(super::super::card::draw_card_content(&mut dib, &item, &theme, &fonts, scale));
            GdiFlush();
            let drawn: Vec<u32> = dib.slice().iter().map(|&p| {
                let a = 255 - (p >> 24);
                let over = |s: u32| (p >> s & 255) + (theme_rgb(theme.bg) >> s & 255) * a / 255;
                over(16).min(255) << 16 | over(8).min(255) << 8 | over(0).min(255)
            }).collect();
            assert!(drawn.iter().filter(|&&p| p != drawn[0]).count() > 2000);
            all.extend(drawn);
            all.extend(vec![0; (w * 10) as usize]);
        }
        ReleaseDC(null_mut(), screen);
        crate::paint::bar_view::keep(&all, w, "cards");
    }
}

fn theme_rgb(c: u32) -> u32 { (c & 255) << 16 | (c & 0xFF00) | c >> 16 & 255 }
