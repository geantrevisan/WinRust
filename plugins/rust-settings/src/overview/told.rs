//! The overview for a screen reader: every part says what its card shows (see reader.rs).

use super::*;
use std::sync::Arc;
use winrust_common::a11y::{Item, Role, State as St};

pub(crate) fn told(a: &App, cw: i32, scroll: i32, first: i32) -> Vec<Item> {
    parts(cw, a.dpi, scroll).into_iter().enumerate().map(|(i, (part, r))| {
        let of = |role, name: &str| Item::new(first + i as i32, role, name, r);
        let (snap, d) = (SNAP.with_borrow(Arc::clone), DISP.with_borrow(state::Disp::clone));
        let title = |page: usize| a.pages.get(page).map_or("", |p| p.title.as_str());
        let row = |page: usize, want: fn(&Op) -> bool| a.pages.get(page).and_then(|p| p.rows.iter().find(|r| {
            let mut r = *r;
            while let Row::Hint(inner, _) = r { r = inner }
            matches!(r, Row::Cycle(_, _, op) if want(op))
        })).and_then(find::label).unwrap_or_default().to_string();
        let level = |it: Item, v: Option<f32>| if let Some(v) = v { it.state(St::Level(v as f64)) } else { it };
        match part {
            Part::Device => of(Role::Button, &snap.pc.0).value(snap.pc.1.as_str()),
            Part::Title(page) => of(Role::Button, title(page)),
            Part::Bright => level(of(Role::Slider, brightness_text()), bright::level()),
            Part::Vol => level(of(Role::Slider, title(1)), snap.volume),
            Part::Scale => of(Role::Choice, &row(0, |o| matches!(o, Op::Scale))).value(d.scale.as_str()),
            Part::Out => of(Role::Choice, &row(1, |o| matches!(o, Op::OutDev))).value(snap.out.as_str()),
            Part::Hz(k) => {
                let hz = d.segs.get(k).and_then(|&s| d.rates.get(s)).copied().unwrap_or(0);
                of(Role::Tab, &format!("{hz} Hz")).state(St::Selected(d.cur.is_some_and(|c| c.hz == hz)))
            }
            Part::Night => of(Role::Switch, &row(0, |o| matches!(o, Op::Night))).state(St::On(d.night)),
            Part::Res => of(Role::Choice, &row(0, |o| matches!(o, Op::Res))).value(d.cur.map_or(String::new(), |c| format!("{} × {}", c.w, c.h))),
            Part::Disk => match snap.disk.filter(|d| d.2 > 0) {
                Some((letter, free, total)) => of(Role::Button, &paint::disk_text(letter, free, total)),
                None => of(Role::Button, title(2)),
            },
            Part::Power => of(Role::Button, &snap.power),
            Part::Net => match &snap.net {
                Some(n) => of(Role::Button, if n.wifi { "Wi-Fi" } else { "Ethernet" }).value(n.name.as_str()),
                None => of(Role::Button, title(NET_PAGE)),
            },
            Part::Bt => of(Role::Button, "Bluetooth").value(bt::state().bt.map_or(String::new(), security::on_label)),
            Part::Update => of(Role::Button, title(WU_PAGE)).value(wu_status(&wu::state())),
            Part::Check => of(Role::Button, t!("Проверить", "Check now", pt: "Verificar agora", zh: "立即检查", es: "Comprobar", tw: "立即檢查")),
            Part::DismissNew => of(Role::Button, whats_new::dismiss_label()),
            Part::NewItem(k) => of(Role::Button, whats_new::active_entry(k).map_or("", |e| whats_new::entry_title(e.target))).value(whats_new::new_chip_label()),
            Part::Tile(k) => {
                let page = TILES[k];
                let risk = page == SECURITY_PAGE && snap.secure == Some(false);
                let it = of(Role::Button, title(page));
                if risk { it.value(t!("Требует внимания", "Needs attention", pt: "Precisa de atenção", zh: "需要注意", es: "Requiere atención", tw: "需要注意")) } else { it }
            }
        }
    }).collect()
}
