//! What the looks of the window (macOS, Deepin, GNOME, Windows) differ in: colours, corners and places. The three new ones
//! share one build: the left pane runs the whole height of the window and the top strip begins at its right edge.
use super::*;
use std::sync::atomic::AtomicU8;
use winrust_common::{explorer_look::{self, Buttons, Look}, style::on_accent};

static LOOK: AtomicU8 = AtomicU8::new(Look::Windows as u8);
static BUTTONS: AtomicU8 = AtomicU8::new(Buttons::Look as u8);
thread_local! {
    static LEFT: Cell<i32> = const { Cell::new(0) }; // px the full-height pane takes from the top strip
    #[cfg(test)]
    pub(crate) static TRY: Cell<Look> = const { Cell::new(Look::Windows) };
    #[cfg(test)]
    pub(crate) static TRY_BUTTONS: Cell<Buttons> = const { Cell::new(Buttons::Look) };
}

pub(crate) fn load() {
    LOOK.store(explorer_look::look() as u8, Relaxed);
    BUTTONS.store(explorer_look::buttons() as u8, Relaxed);
}

#[cfg(test)]
pub(crate) fn look() -> Look { TRY.get() }
#[cfg(not(test))]
pub(crate) fn look() -> Look {
    match LOOK.load(Relaxed) { 1 => Look::Mac, 2 => Look::Deepin, 3 => Look::Gnome, _ => Look::Windows }
}

#[cfg(test)]
fn own_buttons() -> Buttons { TRY_BUTTONS.get() }
#[cfg(not(test))]
fn own_buttons() -> Buttons {
    match BUTTONS.load(Relaxed) { 1 => Buttons::Mac, 2 => Buttons::Windows, _ => Buttons::Look }
}

/// How the window's buttons are drawn: the three macOS lights at the left, plates of their own (Deepin, GNOME) or Windows'.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Caps { Lights, Plates, Flat }

pub(crate) fn caps() -> Caps {
    match (own_buttons(), look()) {
        (Buttons::Mac, _) | (Buttons::Look, Look::Mac) => Caps::Lights,
        (Buttons::Windows, _) | (Buttons::Look, Look::Windows) => Caps::Flat,
        _ => Caps::Plates,
    }
}

/// One of the looks with the full-height pane.
pub(crate) fn tall() -> bool { look() != Look::Windows }
pub(crate) fn mac() -> bool { look() == Look::Mac }

/// Where the left pane begins (px): below the window's buttons or the program's name.
pub(crate) fn pane_top(chrome: i32) -> i32 { if tall() { sc(48) } else { chrome } }

/// How far from the left the top strip begins (px).
pub(crate) fn left() -> i32 { LEFT.get() }
/// The pane is `nw` wide now; true when that moves the top strip.
pub(crate) fn set_pane(nw: i32) -> bool { let to = if tall() { nw } else { 0 }; LEFT.replace(to) != to }

/// The ground of the top strip, the column headings and the status line.
pub(crate) fn ground() -> u32 { if tall() { listbg() } else { pal().bg } }
/// The ground of the left pane.
pub(crate) fn pane() -> u32 {
    if !tall() { return pal().bg; }
    if winrust_common::style::style().light() && !own_bg() { mix(listbg(), pal().text, 0.055) } else { mix(listbg(), pal().text, 0.075) }
}

/// Buttons that belong together stand on one plate of this colour.
pub(crate) fn plate() -> Option<u32> { matches!(look(), Look::Mac | Look::Deepin).then(|| mix(ground(), pal().text, 0.06)) }

/// The width of the round corners, as `fill` takes it (px).
pub(crate) fn button_corner() -> i32 { sc(match look() { Look::Mac => 36, Look::Gnome | Look::Deepin => 16, Look::Windows => 8 }) }
pub(crate) fn row_corner() -> i32 { sc(match look() { Look::Mac => 14, Look::Deepin => 16, Look::Gnome => 18, Look::Windows => 10 }) }
pub(crate) fn tab_corner() -> i32 { sc(match look() { Look::Mac => 28, Look::Windows => 8, _ => 16 }) }
/// The address box.
pub(crate) fn box_corner() -> i32 { sc(match look() { Look::Deepin => 16, Look::Gnome => 18, Look::Mac => 36, Look::Windows => 18 }) }

/// The width of a button of the top strip and the gap after it (px): on a plate they stand side by side.
pub(crate) fn button() -> (i32, i32) { if tall() { (sc(34), 0) } else { (sc(36), sc(4)) } }

/// Free room at both sides of the left pane, where it is a card of its own (px).
pub(crate) fn pane_inset() -> i32 { if mac() { sc(8) } else { 0 } }

/// The pane's card, in the coordinates of a window whose top is `y` px below the frame's; None: the pane is the whole window.
pub(crate) fn pane_card(nw: i32, y: i32, h: i32) -> Option<RECT> { mac().then(|| rc(sc(8), sc(8) - y, nw - sc(2), h - sc(8))) }

/// Draws the left pane's ground on `r`.
pub(crate) unsafe fn paint_pane(dc: HDC, r: RECT, card: Option<RECT>) {
    unsafe {
        let Some(c) = card else { return fill_rect_solid(dc, &r, pane()) };
        fill_rect_solid(dc, &r, ground());
        fill(dc, c, mix(pane(), pal().text, 0.09), sc(26));
        fill(dc, rc(c.left + 1, c.top + 1, c.right - 1, c.bottom - 1), pane(), sc(26) - 2);
    }
}

/// A picked row: its ground, and the colour of its text and glyphs when they change. `lit` is how far it has eased in.
pub(crate) fn picked(focus: bool) -> (u32, Option<u32>) {
    match look() {
        Look::Mac | Look::Deepin if focus => (pal().accent, Some(on_accent())),
        Look::Gnome if focus => (mix(listbg(), pal().accent, 0.32), None),
        _ => (mix(listbg(), pal().text, 0.12), None),
    }
}

/// The row of the open folder in the left pane, as `picked`.
pub(crate) fn here() -> (u32, Option<u32>) {
    match look() {
        Look::Deepin => (pal().accent, Some(on_accent())),
        Look::Windows => (pal().active, None),
        _ => (mix(pane(), pal().text, 0.12), None),
    }
}

/// The colour of a place's glyph in the left pane; Deepin gives each kind its own.
pub(crate) fn glyph_ink(glyph: &str) -> u32 {
    let own = |r, g, b| mix(winrust_common::style::rgb(r, g, b), pal().text, 0.1);
    match look() {
        Look::Mac => pal().accent,
        Look::Deepin => match glyph {
            "\u{E80F}" => own(48, 140, 250),
            "\u{E823}" => own(155, 110, 245),
            "\u{E74D}" => own(120, 135, 155),
            "\u{E7F4}" | "\u{EDA2}" => own(70, 175, 150),
            "\u{E968}" | "\u{E8CE}" | "\u{E756}" => own(235, 125, 60),
            _ => own(240, 170, 40),
        },
        Look::Gnome => mix(pal().dim, pal().text, 0.7),
        Look::Windows => pal().dim,
    }
}

/// The plates behind the groups of the top strip.
pub(crate) unsafe fn paint_plates(dc: HDC, l: &Layout) {
    let Some(c) = plate() else { return };
    for g in groups(l) { unsafe { fill(dc, g, c, button_corner()) }; }
}

/// Buttons side by side as one rectangle each: where to go, New, what to do with the files, how to show them.
pub(crate) fn groups(l: &Layout) -> Vec<RECT> {
    let shown = |r: &&RECT| r.right > r.left;
    let join = |v: Vec<&RECT>| -> Option<RECT> {
        let v: Vec<&RECT> = v.into_iter().filter(shown).collect();
        Some(rc(v.first()?.left, v.first()?.top, v.last()?.right, v.first()?.bottom))
    };
    [vec![&l.back, &l.fwd, &l.up, &l.reload], vec![&l.new], l.cmds.iter().collect(), vec![&l.search, &l.view, &l.side, &l.more]].into_iter().filter_map(join).collect()
}

/// The program's name over the left pane, where the window's buttons do not stand there.
pub(crate) unsafe fn paint_name(dc: HDC) {
    if !tall() || caps() == Caps::Lights || left() == 0 { return; }
    unsafe {
        let of = SelectObject(dc, kept_font(16, 400, winrust_common::style::icon_face()) as HFONT);
        text(dc, "\u{E8B7}", rc(sc(18), sc(6), sc(42), sc(44)), pal().accent, DT_CENTER);
        SelectObject(dc, kept_font(14, 600, ui_face()) as HFONT);
        text(dc, t!("Файлы", "Files", ar: "الملفات", ja: "ファイル", pt: "Arquivos", zh: "文件", es: "Archivos", de: "Dateien", fr: "Fichiers", tr: "Dosyalar", tw: "檔案", ko: "파일", uk: "Файли", pl: "Pliki"),
            rc(sc(48), sc(6), left() - sc(8), sc(44)), pal().text, DT_LEFT);
        SelectObject(dc, of);
    }
}

/// How solid window `h` is, as the user set it.
pub(crate) unsafe fn see_through(h: HWND) {
    let percent = explorer_look::opacity();
    unsafe {
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if percent >= 100 {
            if ex & WS_EX_LAYERED != 0 {
                SetWindowLongW(h, GWL_EXSTYLE, (ex & !WS_EX_LAYERED) as i32);
                RedrawWindow(h, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
            }
            return;
        }
        if ex & WS_EX_LAYERED == 0 { SetWindowLongW(h, GWL_EXSTYLE, (ex | WS_EX_LAYERED) as i32); }
        SetLayeredWindowAttributes(h, 0, (u32::from(percent) * 255 / 100) as u8, LWA_ALPHA);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_begins_at_the_pane_and_nothing_leaves_the_window() {
        ST.with_borrow_mut(|st| st.dir = PathBuf::from(r"C:\Users"));
        for dpi in [96, 144, 192] {
            set_dpi(dpi);
            for look in [Look::Mac, Look::Deepin, Look::Gnome] {
                TRY.set(look);
                for (cw, nw) in [(1200, 230), (1600, 260), (800, 200), (700, 0)] {
                    let (cw, nw) = (sc(cw), sc(nw));
                    set_pane(nw);
                    let l = layout(cw, 3);
                    let all = [&l.back, &l.fwd, &l.up, &l.reload, &l.new, &l.search, &l.view, &l.side, &l.more, &l.pill, &l.plus];
                    for r in all.into_iter().chain(&l.cmds).chain(&l.tabs).filter(|r| r.right > r.left) {
                        assert!(r.left >= nw && r.right <= cw, "{look:?} {dpi} {cw}: {}..{}", r.left, r.right);
                    }
                    assert!(l.pill.right - l.pill.left >= sc(120));
                    assert!(l.pill.bottom <= chrome_height(cw));
                    let g = groups(&l);
                    assert!(g.windows(2).all(|p| p[0].right <= p[1].left), "the plates do not touch");
                }
            }
        }
        TRY.set(Look::Windows);
        set_pane(0);
        set_dpi(96);
    }

    #[test]
    fn the_buttons_follow_the_look_until_they_are_chosen() {
        let all = |b| { TRY_BUTTONS.set(b); explorer_look::LOOKS.map(|l| { TRY.set(l); caps() }) }; // macOS, Deepin, GNOME, Windows
        assert_eq!(all(Buttons::Look), [Caps::Lights, Caps::Plates, Caps::Plates, Caps::Flat]);
        assert_eq!(all(Buttons::Mac), [Caps::Lights; 4]);
        assert_eq!(all(Buttons::Windows), [Caps::Flat; 4]);
        TRY.set(Look::Windows);
        TRY_BUTTONS.set(Buttons::Look);
    }

    #[test]
    fn the_usual_look_leaves_everything_where_it_was() {
        assert!(!set_pane(240));
        assert_eq!((left(), pane_top(88), pane_inset()), (0, 88, 0));
        assert!(pane_card(240, 0, 500).is_none() && plate().is_none());
        assert_eq!((ground(), pane()), (pal().bg, pal().bg));
    }
}
