//! Whole looks of the taskbar in one click: like macOS, Windows, Deepin or GNOME, and the user's own. A look is a text of
//! `key value` lines, so that the one before can be kept (`BEFORE`) and brought back.

use crate::style::{self as st, AutoHide, Side, Style, Theme};
use std::path::{Path, PathBuf};

/// `%APPDATA%\` files: the look before the last ready one, and the user's saved ones (`[name]`, then its lines).
pub const BEFORE: &str = "topbar-before-theme.txt";
pub const MINE: &str = "topbar-my-themes.txt";
const MOST: usize = 8;

/// The bar's options a look decides about. One that a ready look does not name goes back to its default.
const FILES: [&str; 18] = [
    "topbar-fit-content.txt", "topbar-no-search.txt", "topbar-search-pill.txt", "topbar-no-taskview.txt", "topbar-never-combine.txt",
    "topbar-app-icon-px.txt", "topbar-spacing.txt", "topbar-indicator-style.txt", "topbar-no-tray-line.txt", "topbar-notify-side.txt",
    "topbar-menu-bar.txt", "topbar-menu-bar-look.txt", "topbar-menu-bar-opacity.txt", "topbar-menu-bar-once.txt", "topbar-menu-bar-no-menus.txt",
    "topbar-panel-opacity.txt", "topbar-notice-opacity.txt", "topbar-dock-space.txt",
];

#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    theme: Theme,
    side: Side,
    size: u8,
    icons: u8,
    hide: AutoHide,
    /// Floating, apps at the left, Start at the far left.
    flags: [bool; 3],
    opts: Vec<(&'static str, u32)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ready { Mac, Win11, Win10, Deepin, Gnome, Light }
pub const READY: [Ready; 6] = [Ready::Mac, Ready::Win11, Ready::Win10, Ready::Deepin, Ready::Gnome, Ready::Light];

impl Ready {
    pub fn look(self) -> Look {
        let day = crate::reg::get_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme").unwrap_or(1) != 0;
        let eleven = if day { Style::Win11Light } else { Style::Win11Dark };
        self.look_for(eleven)
    }

    /// What it is called, and what it is like.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Ready::Mac => ("macOS", crate::t!("Док внизу, строка меню вверху, уведомления справа вверху", "Dock at the bottom, menu bar on top, notifications at the top right", pt: "Dock embaixo, barra de menus em cima, avisos no canto superior direito", es: "Dock abajo, barra de menús arriba, avisos arriba a la derecha", zh: "底部程序坞，顶部菜单栏，通知在右上角", tw: "底部 Dock，頂端選單列，通知在右上角")),
            Ready::Win11 => ("Windows 11", crate::t!("Всё по центру, лёгкая прозрачность", "Everything centered, slightly see-through", pt: "Tudo no centro, levemente transparente", es: "Todo centrado, algo transparente", zh: "全部居中，略微透明", tw: "全部置中，略微透明")),
            Ready::Win10 => ("Windows 10", crate::t!("Пуск слева, широкий поиск, тонкая полоса", "Start at the left, wide search, thin bar", pt: "Iniciar à esquerda, pesquisa larga, barra fina", es: "Inicio a la izquierda, búsqueda ancha, barra fina", zh: "开始在左侧，宽搜索框，细任务栏", tw: "開始在左側，寬搜尋框，細工作列")),
            Ready::Deepin => ("Deepin", crate::t!("Парящий док с крупными значками, всё полупрозрачное", "Floating dock with large icons, everything see-through", pt: "Dock flutuante com ícones grandes, tudo translúcido", es: "Dock flotante con iconos grandes, todo translúcido", zh: "悬浮程序坞，大图标，全部半透明", tw: "浮動 Dock，大圖示，全部半透明")),
            Ready::Gnome => ("Linux (Ubuntu)", crate::t!("Док слева, полоса с часами вверху", "Dock at the left, a strip with the clock on top", pt: "Dock à esquerda, faixa com relógio em cima", es: "Dock a la izquierda, franja con el reloj arriba", zh: "左侧程序坞，顶部时钟栏", tw: "左側 Dock，頂端時鐘列")),
            Ready::Light => (crate::t!("Минимум", "Minimal", pt: "Minimalista", es: "Minimalista", zh: "极简", tw: "極簡"), crate::t!("Только значки, без фона, поиска и лишних кнопок", "Only icons: no background, search or extra buttons", pt: "Só ícones: sem fundo, pesquisa nem botões extras", es: "Solo iconos: sin fondo, búsqueda ni botones extra", zh: "仅图标：无背景、搜索和多余按钮", tw: "僅圖示：無背景、搜尋和多餘按鈕")),
        }
    }

    fn look_for(self, eleven: Style) -> Look {
        let look = |style, side, size, icons, flags, opacity, opts: &[(&'static str, u32)]| Look {
            theme: Theme { name: "bar".into(), style, colors: [u32::MAX; 8], opacity },
            side, size, icons, hide: AutoHide::Off, flags, opts: opts.to_vec(),
        };
        // opacities of panels and cards are percent and one; notification places: 2 at the top right, 4 at the top in the middle
        match self {
            Ready::Mac => look(Style::Mac, Side::Bottom, 1, 60, [false; 3], 100, &[("topbar-menu-bar.txt", 1), ("topbar-menu-bar-look.txt", 1),
                ("topbar-menu-bar-once.txt", 1), ("topbar-no-taskview.txt", 1), ("topbar-notify-side.txt", 2)]),
            Ready::Win11 => look(eleven, Side::Bottom, 1, 60, [false; 3], 85, &[]),
            Ready::Win10 => look(Style::Normal, Side::Bottom, 0, 60, [false, true, true], 100, &[("topbar-search-pill.txt", 1), ("topbar-indicator-style.txt", 2)]),
            Ready::Deepin => look(eleven, Side::Bottom, 2, 80, [true, false, false], 55, &[("topbar-fit-content.txt", 1), ("topbar-spacing.txt", 3),
                ("topbar-indicator-style.txt", 1), ("topbar-no-tray-line.txt", 1), ("topbar-notify-side.txt", 2), ("topbar-panel-opacity.txt", 86),
                ("topbar-notice-opacity.txt", 86), ("topbar-dock-space.txt", 1)]),
            Ready::Gnome => look(Style::Normal, Side::Left, 2, 80, [false; 3], 85, &[("topbar-menu-bar.txt", 1), ("topbar-menu-bar-no-menus.txt", 1),
                ("topbar-menu-bar-once.txt", 1), ("topbar-indicator-style.txt", 1), ("topbar-no-tray-line.txt", 1), ("topbar-notify-side.txt", 4)]),
            Ready::Light => look(eleven, Side::Bottom, 3, 60, [false; 3], 0, &[("topbar-no-search.txt", 1), ("topbar-no-taskview.txt", 1),
                ("topbar-indicator-style.txt", 1), ("topbar-no-tray-line.txt", 1), ("topbar-panel-opacity.txt", 86)]),
        }
    }
}

/// The places a notification can take, in the order of the numbers `topbar-notify-side.txt` holds.
pub fn notice_places() -> [&'static str; 8] {
    [crate::t!("Справа, у панели", "Right, by the taskbar", pt: "Direita, junto da barra", es: "Derecha, junto a la barra", zh: "右侧，靠近任务栏", tw: "右側，靠近工作列"),
        crate::t!("Слева, у панели", "Left, by the taskbar", pt: "Esquerda, junto da barra", es: "Izquierda, junto a la barra", zh: "左侧，靠近任务栏", tw: "左側，靠近工作列"),
        crate::t!("Вверху справа", "Top right", pt: "Em cima, à direita", es: "Arriba a la derecha", zh: "右上角", tw: "右上角"),
        crate::t!("Вверху слева", "Top left", pt: "Em cima, à esquerda", es: "Arriba a la izquierda", zh: "左上角", tw: "左上角"),
        crate::t!("Вверху по центру", "Top center", pt: "Em cima, no centro", es: "Arriba al centro", zh: "顶部居中", tw: "頂端置中"),
        crate::t!("Внизу справа", "Bottom right", pt: "Embaixo, à direita", es: "Abajo a la derecha", zh: "右下角", tw: "右下角"),
        crate::t!("Внизу слева", "Bottom left", pt: "Embaixo, à esquerda", es: "Abajo a la izquierda", zh: "左下角", tw: "左下角"),
        crate::t!("Внизу по центру", "Bottom center", pt: "Embaixo, no centro", es: "Abajo al centro", zh: "底部居中", tw: "底部置中")]
}

fn dir() -> Option<PathBuf> { std::env::var_os("APPDATA").map(PathBuf::from) }

fn side_of(n: u32) -> Side { st::SIDES.get(n as usize).copied().unwrap_or(Side::Bottom) }

impl Look {
    /// What is on screen now.
    pub fn current() -> Look {
        let read = |f: &str| dir().and_then(|d| std::fs::read_to_string(d.join(f)).ok()).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        Look {
            theme: Theme::current("bar"), side: st::side(), size: st::bar_size(), icons: st::icon_size(), hide: st::autohide_mode(),
            flags: [st::floating(), st::align_left(), st::start_left()],
            opts: FILES.iter().map(|&f| (f, read(f))).filter(|o| o.1 != 0).collect(),
        }
    }

    pub fn text(&self) -> String {
        let side = st::SIDES.iter().position(|s| *s == self.side).unwrap_or(0);
        let hide = st::AUTOHIDES.iter().position(|h| *h == self.hide).unwrap_or(0);
        let mut s = format!("look {}\nside {side}\nsize {}\nicons {}\nhide {hide}\n", self.theme.share_code(), self.size, self.icons);
        for (name, on) in ["floating", "left", "start-left"].iter().zip(self.flags) { s += &format!("{name} {}\n", on as u8); }
        for (f, v) in &self.opts { s += &format!("{f} {v}\n"); }
        s
    }

    /// None: the text holds no look. Only the options of `FILES` are taken from it.
    pub fn parse(text: &str) -> Option<Look> {
        let mut l = Look {
            theme: Theme::from_share_code(text.lines().find_map(|l| l.trim().strip_prefix("look "))?)?,
            side: Side::Bottom, size: 1, icons: 60, hide: AutoHide::Off, flags: [false; 3], opts: Vec::new(),
        };
        for (key, v) in text.lines().filter_map(|l| l.trim().split_once(' ')).filter_map(|(k, v)| Some((k, v.trim().parse::<u32>().ok()?))) {
            match key {
                "side" => l.side = side_of(v),
                "size" => l.size = v.min(3) as u8,
                "icons" if st::ICON_SIZES.contains(&(v.min(255) as u8)) => l.icons = v as u8,
                "hide" => l.hide = st::AUTOHIDES.get(v as usize).copied().unwrap_or(AutoHide::Off),
                "floating" => l.flags[0] = v != 0,
                "left" => l.flags[1] = v != 0,
                "start-left" => l.flags[2] = v != 0,
                _ => if let Some(&f) = FILES.iter().find(|f| **f == key).filter(|_| v != 0) { l.opts.push((f, v)); },
            }
        }
        Some(l)
    }

    /// Puts it on. False: the style's files may not be written, nothing changed. The caller tells the bar to read its options.
    pub fn apply(&self) -> bool {
        let Some(d) = dir().filter(|_| st::is_writable("style.txt")) else { return false };
        self.write_opts(&d);
        st::set_side(self.side);
        st::set_bar_size(self.size);
        st::set_icon_size(self.icons);
        st::set_autohide_mode(self.hide);
        st::set_floating(self.flags[0]);
        st::set_align_left(self.flags[1]);
        st::set_start_left(self.flags[2]);
        self.theme.apply();
        true
    }

    fn write_opts(&self, d: &Path) {
        for f in FILES {
            let _ = match self.opts.iter().find(|o| o.0 == f) {
                Some((_, v)) => std::fs::write(d.join(f), v.to_string()),
                None => std::fs::remove_file(d.join(f)),
            };
        }
    }
}

/// Puts on `look` and keeps the one of now, for `undo`.
pub fn switch(look: &Look) -> bool {
    let now = Look::current();
    if !look.apply() { return false; }
    // a second ready look in a row must not lose the user's own: what is kept is the last look that is not a ready one
    if can_undo() && READY.iter().any(|r| same(&r.look(), &now)) { return true; }
    if let Some(d) = dir() { let _ = std::fs::write(d.join(BEFORE), now.text()); }
    true
}

fn same(a: &Look, b: &Look) -> bool {
    let sorted = |l: &Look| { let mut o = l.opts.clone(); o.sort(); o };
    a.theme.style == b.theme.style && (a.side, a.size, a.icons, a.flags) == (b.side, b.size, b.icons, b.flags) && sorted(a) == sorted(b)
}

pub fn is_on(r: Ready) -> bool { same(&r.look(), &Look::current()) }

pub fn can_undo() -> bool { dir().is_some_and(|d| d.join(BEFORE).is_file()) }

pub fn undo() -> bool {
    let Some(f) = dir().map(|d| d.join(BEFORE)) else { return false };
    let ok = std::fs::read_to_string(&f).ok().and_then(|t| Look::parse(&t)).is_some_and(|l| l.apply());
    if ok { let _ = std::fs::remove_file(f); }
    ok
}

fn split(text: &str) -> Vec<(String, Look)> {
    let mut parts: Vec<(String, String)> = Vec::new();
    for l in text.trim_start_matches('\u{FEFF}').lines() {
        match l.trim().strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            Some(name) => parts.push((name.into(), String::new())),
            None => if let Some(p) = parts.last_mut() { p.1 += l; p.1.push('\n'); },
        }
    }
    parts.into_iter().filter_map(|(n, t)| Some((n, Look::parse(&t)?))).take(MOST).collect()
}

/// The user's saved looks, oldest first.
pub fn mine() -> Vec<(String, Look)> {
    dir().and_then(|d| std::fs::read_to_string(d.join(MINE)).ok()).map_or_else(Vec::new, |t| split(&t))
}

fn write_mine(list: &[(String, Look)]) -> bool {
    let text: String = list.iter().map(|(n, l)| format!("[{n}]\n{}", l.text())).collect();
    dir().is_some_and(|d| std::fs::write(d.join(MINE), text).is_ok())
}

/// Saves the look of now under the first free number. None: there is no room left, or the file may not be written.
pub fn save_mine() -> Option<String> {
    let mut list = mine();
    if list.len() >= MOST { return None; }
    let name = (1..).map(|n| n.to_string()).find(|n| list.iter().all(|l| l.0 != *n))?;
    list.push((name.clone(), Look::current()));
    write_mine(&list).then_some(name)
}

pub fn drop_mine(i: usize) -> bool {
    let mut list = mine();
    if i >= list.len() { return false; }
    list.remove(i);
    write_mine(&list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ready_look_survives_its_text() {
        for r in READY {
            let l = r.look_for(Style::Win11Dark);
            assert_eq!(Look::parse(&l.text()).as_ref(), Some(&l), "{r:?}");
            assert!(l.opts.iter().all(|o| FILES.contains(&o.0) && o.1 != 0), "{r:?} names an option no look decides about");
            assert!(st::ICON_SIZES.contains(&l.icons));
            assert_eq!(READY.iter().filter(|o| same(&o.look_for(Style::Win11Dark), &l)).count(), 1);
        }
    }

    #[test]
    fn foreign_lines_are_not_taken() {
        assert_eq!(Look::parse("side 1\n"), None);
        let l = Ready::Mac.look_for(Style::Win11Dark);
        let t = l.text() + "..\\evil.txt 1\ntopbar-start-program.txt 5\nsize x\n";
        assert_eq!(Look::parse(&t), Some(l.clone()));
        let two = format!("[1]\n{}[bad]\nside 1\n[2]\n{}", l.text(), l.text());
        assert_eq!(split(&two).iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["1", "2"]);
    }

    #[test]
    fn options_a_look_leaves_out_go_back_to_the_default() {
        let d = std::env::temp_dir().join(format!("wr_bar_presets_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("topbar-search-pill.txt"), "1").unwrap();
        std::fs::write(d.join("topbar-widget-cpu.txt"), "1").unwrap();
        Ready::Mac.look_for(Style::Win11Dark).write_opts(&d);
        assert!(!d.join("topbar-search-pill.txt").exists() && d.join("topbar-widget-cpu.txt").exists());
        assert_eq!(std::fs::read_to_string(d.join("topbar-menu-bar-look.txt")).unwrap(), "1");
        let _ = std::fs::remove_dir_all(&d);
    }
}
