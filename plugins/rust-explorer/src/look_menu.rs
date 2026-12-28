//! rust-explorer: "Appearance" in the View menu: the window's look (macOS, Deepin, GNOME, Windows), its buttons and how solid it is.
use super::*;
use windows_sys::Win32::Graphics::Gdi::{RDW_ALLCHILDREN, RDW_INVALIDATE, RedrawWindow};
use winrust_common::{explorer_look::{self as looks, BUTTONS, LOOKS, OPACITIES}, style};

/// Menu ids: the looks, the opacities, then the window's buttons.
pub(super) const FIRST: usize = 930; // after `start_dir`'s
const SOLID: usize = FIRST + LOOKS.len();
const CAPS: usize = SOLID + OPACITIES.len();
pub(super) const LAST: usize = CAPS + BUTTONS.len() - 1;

pub(super) unsafe fn append(m: HMENU) {
    unsafe {
        let sub = CreatePopupMenu();
        for (i, l) in LOOKS.into_iter().enumerate() { menu::item(sub, FIRST + i, "", l.title(), looks::look() == l); }
        menu::submenu(m, "\u{E771}", t!("Внешний вид", "Appearance", ar: "المظهر", ja: "外観", pt: "Aparência", zh: "外观", es: "Apariencia", de: "Darstellung", fr: "Apparence", tr: "Görünüm", tw: "外觀", ko: "모양", uk: "Вигляд", pl: "Wygląd"), sub);
        let sub = CreatePopupMenu();
        for (i, b) in BUTTONS.into_iter().enumerate() { menu::item(sub, CAPS + i, "", b.title(), looks::buttons() == b); }
        menu::submenu(m, "\u{E737}", t!("Кнопки окна", "Window buttons", ar: "أزرار النافذة", ja: "ウィンドウのボタン", pt: "Botões da janela", zh: "窗口按钮", es: "Botones de la ventana", de: "Fensterschaltflächen", fr: "Boutons de la fenêtre", tr: "Pencere düğmeleri", tw: "視窗按鈕", ko: "창 단추", uk: "Кнопки вікна", pl: "Przyciski okna"), sub);
        let sub = CreatePopupMenu();
        for (i, p) in OPACITIES.into_iter().enumerate() { menu::item(sub, SOLID + i, "", &format!("{p} %"), looks::opacity() == p); }
        menu::submenu(m, "\u{E793}", t!("Непрозрачность окна", "Window opacity", ar: "عتامة النافذة", ja: "ウィンドウの不透明度", pt: "Opacidade da janela", zh: "窗口不透明度", es: "Opacidad de la ventana", de: "Fensterdeckkraft", fr: "Opacité de la fenêtre", tr: "Pencere opaklığı", tw: "視窗不透明度", ko: "창 불투명도", uk: "Непрозорість вікна", pl: "Krycie okna"), sub);
    }
}

/// Saves the choice of menu id `id`; every window takes it on the broadcast.
pub(super) fn pick(h: HWND, id: usize) {
    let done = match id {
        CAPS.. => BUTTONS.get(id - CAPS).map(|&b| looks::set_buttons(b)),
        SOLID.. => OPACITIES.get(id - SOLID).map(|&p| looks::set_opacity(p)),
        _ => LOOKS.get(id - FIRST).map(|&l| looks::set_look(l)),
    };
    match done {
        Some(Ok(())) => style::broadcast(),
        Some(Err(e)) => warn(h, &e.to_string()),
        None => {}
    }
}

/// Window `h` takes the saved look: the places first, they decide what is painted where.
pub(super) unsafe fn apply(h: HWND) {
    ui::skin::load();
    unsafe {
        ui::skin::see_through(h);
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(h, &mut cr);
        ui::layout_children(cr.right, cr.bottom);
        RedrawWindow(h, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ids_stay_clear_of_the_other_menus() { const { assert!(FIRST > start_dir::LAST && LAST < 1000) } }
}
