#![allow(unsafe_op_in_unsafe_fn)]

use super::*;

/// The account `name` as a disc `d` px across at (x, y): its picture, or the first letter of the name on the accent.
pub(in crate::fly::draw) unsafe fn draw_account(dc: HDC, x: i32, y: i32, d: i32, font: HFONT, name: &str) {
    if crate::mac::draw_avatar(dc, x as f32, y as f32, d as f32) {
        return;
    }
    crate::mac::fill_round(dc, x as f32, y as f32, d as f32, d as f32, d as f32 / 2.0, mix(pal().bg, pal().accent, 0.3), 1.0);
    let of = SelectObject(dc, font);
    text(dc, &initial(name), RECT { left: x, top: y, right: x + d, bottom: y + d }, pal().text, DT_CENTER);
    SelectObject(dc, of);
}

pub(super) unsafe fn draw_start_footer(dc: HDC, w: i32, h: i32, [f_glyph, f_small, f_txt, f_semi]: [HFONT; 4], over: Option<Act>) {
    let classic = crate::start_classic();
    let n = power_order().len() as i32 + store_foot() as i32;
    if !classic { fill(dc, r(0, h - 64, w, h - 63), mix(pal().bg, pal().text, 0.1), 0); }
    for (rc, a) in foot_rects(w, h) {
        glow(dc, rc.top * 4096 + rc.left + 1_000_000, over == Some(a), rc, pal().bg, pal().hover, sc(8));
        if a == Act::Store {
            SelectObject(dc, f_glyph);
            text(dc, "\u{E719}", rc, pal().accent, DT_CENTER);
        }
    }
    for (rc, a) in power_rects(w, h) {
        let key = rc.top * 4096 + rc.left + 1_000_000;
        match a {
            Act::Power(p) => {
                glow(dc, key, over == Some(a), rc, pal().bg, pal().hover, sc(8));
                SelectObject(dc, f_glyph);
                text(dc, power_face(p).0, rc, icon_ink(), DT_CENTER);
            }
            // the question after a power button: the red button does it (red even at rest), the other leaves it
            Act::PowerGo(p) => {
                let rest = mix(pal().bg, BAD, 0.45);
                fill(dc, rc, rest, sc(8));
                glow(dc, key, over == Some(a), rc, rest, BAD, sc(8));
                SelectObject(dc, f_small);
                text(dc, crate::power_verb(p), rc, pal().text, DT_CENTER);
            }
            Act::PowerNo => {
                let rest = mix(pal().bg, pal().hover, 0.6);
                fill(dc, rc, rest, sc(8));
                glow(dc, key, over == Some(a), rc, rest, pal().hover, sc(8));
                SelectObject(dc, f_small);
                text(dc, crate::power_cancel(), rc, pal().text, DT_CENTER);
            }
            _ => {}
        }
    }
    SelectObject(dc, f_small);
    let note = NOTE.with_borrow(|n| n.clone());
    let hint = power_hint(over, CONFIRM.get(), &note, || if classic { std::env::var("USERNAME").unwrap_or_default() } else { String::new() });
    // a hint (what a button does, a question, a note) takes the place of the account while there is one
    let named = hint.is_empty() && !classic;
    let hint = if named { crate::mac::user_name() } else { hint };
    let (room, ink) = if asks_power() { (274, pal().text) } else { (16 + 44 * n + 8, if named { pal().text } else { pal().dim }) }; // what the buttons take
    if named { draw_account(dc, sc(20), sc(h - 32) - sc(16), sc(32), f_semi, &hint); }
    SelectObject(dc, if named { f_txt } else { f_small });
    let mut label = r(if named { 62 } else { 24 }, h - 52, w - room, h - 12);
    if !asks_power() && i18n::style::atmos::current().is_some() && i18n::style::atmos::config().scenery {
        // The illustration uses only spare room in the footer. A long user
        // name, power hint or translated message has priority over the art.
        let mut size: SIZE = zeroed();
        let name = wide(&hint);
        let x = label.right - sc(90);
        if GetTextExtentPoint32W(dc, name.as_ptr(), name.len() as i32 - 1, &mut size) != 0
            && label.left + size.cx + sc(18) <= x {
            i18n::style::atmos::scene(dc, x, sc(h - 49), sc(90), sc(33));
            label.right = x - sc(8);
        }
    }
    text(dc, &hint, label, ink, DT_LEFT);
}

fn power_hint(over: Option<Act>, confirm: i32, note: &str, user: impl FnOnce() -> String) -> String {
    match over {
        Some(Act::Power(p)) => return power_face(p).1.to_string(),
        Some(Act::Store) if confirm < 0 && store_foot() => return store_name().to_string(),
        _ => {}
    }
    match confirm {
        p @ 0..=6 => crate::power_question(p as u8).to_string(),
        _ if !note.is_empty() => note.to_string(),
        _ => user(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_power_hint_labels_all_buttons_including_switch_user() {
        let labels: Vec<String> = (0..=6u8).map(|p| power_hint(Some(Act::Power(p)), -1, "", || panic!("user lookup"))).collect();
        for (i, a) in labels.iter().enumerate() {
            assert_eq!(a, power_face(i as u8).1);
            assert!(labels.iter().skip(i + 1).all(|b| a != b), "duplicate hover hint: {labels:?}");
        }
        for p in 0..=6i32 {
            assert_eq!(power_hint(None, p, "note", || panic!("user lookup")), crate::power_question(p as u8));
        }
        assert_eq!(power_hint(None, -1, "note", || panic!("user lookup")), "note");
        assert_eq!(power_hint(None, -1, "", || "u".into()), "u");
    }
}
