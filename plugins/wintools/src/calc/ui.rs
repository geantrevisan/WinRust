use super::{faces, eval::{categories, clean, convert, calc}, history, keys::press, num::{Num, RADIANS, show}};
use crate::{gui::*, theme::{self, Frame}};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::t;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode {
    Standard,
    Scientific,
    Programmer,
    Converter,
}

pub(super) const BASE: [&str; 24] = ["(", ")", "%", "C", "sqrt", "^", "⌫", "/", "7", "8", "9", "*", "4", "5", "6", "-", "1", "2", "3", "+", "±", "0", ".", "="];
pub(super) const SCI: [&str; 12] = ["sin", "cos", "tan", "asin", "acos", "atan", "ln", "log", "exp", "π", "e", "!"];
pub(super) const PROG: [&str; 12] = ["A", "B", "C ", "D", "E", "F", "and", "or", "xor", "~", "<<", ">>"];
pub(super) const MEMORY: [&str; 4] = ["MC", "MR", "M+", "M−"];
// control ids
pub(super) const FIELD: usize = 1;
pub(super) const HISTORY: usize = 2;
pub(super) const BASES: usize = 3;
pub(super) const CAT: usize = 4;
pub(super) const FROM: usize = 5;
pub(super) const TO: usize = 6;
pub(super) const RESULT: usize = 7;
pub(super) const KEY0: usize = 100; // BASE, then MEMORY
pub(super) const EXTRA0: usize = 200; // SCI or PROG
pub(super) const ANGLE: usize = 220; // DEG or RAD, under SCI

const SIZES: [i32; 4] = [28, 22, 17, 13]; // points of the display's digits

thread_local! {
    pub(super) static MODE: Cell<Mode> = const { Cell::new(Mode::Standard) };
    pub(super) static STORED: Cell<Num> = Cell::default();
    static FONTS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) }; // of the display, one per size
    static KEYS: isize = font(theme::ui_face(), 12) as isize; // of the buttons
    static RESULT_SHOWN: RefCell<Option<String>> = const { RefCell::new(None) }; // what "=" left in the field, until it changes
    pub(super) static MAIN_H: Cell<isize> = const { Cell::new(0) };
    pub(super) static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; // results, as the history list shows them
}

/// The look of the button for `key`.
fn dress(button: HWND, key: &str) {
    if faces::kind(key) != KIND_FLAT {
        send(button, WM_SETFONT, KEYS.with(|&f| f) as usize, 1);
    }
    set_kind(button, faces::kind(key));
    set_face(button, faces::face(key));
}

pub(super) fn item(id: usize) -> HWND {
    unsafe { GetDlgItem(MAIN_H.get() as HWND, id as i32) }
}

pub(super) fn put(s: &str) {
    let f = item(FIELD);
    set_text(f, s);
    let n = s.encode_utf16().count();
    send(f, EM_SETSEL, n, n as isize);
}

/// Keeps `v` in the memory; MC and MR are grey while there is nothing in it.
pub(super) fn store(v: Num) {
    STORED.set(v);
    for i in 0..2 {
        unsafe { EnableWindow(item(KEY0 + BASE.len() + i), (v.v != 0.0) as i32) };
    }
}

pub(super) fn equals(h: HWND) {
    let s = closed(text(item(FIELD)));
    if s.is_empty() {
        return;
    }
    match calc(&s) {
        Some(v) => {
            let r = v.show();
            if r != s {
                history::add(&format!("{s} = {r}"), &r);
            }
            put(&r);
            RESULT_SHOWN.set(Some(r));
        }
        None => info(h, t!("Не получается посчитать", "Cannot calculate that", ar: "تعذّر حساب ذلك", ja: "計算できません", pt: "Não é possível calcular isso", zh: "无法计算", cs: "Nelze vypočítat", ko: "계산할 수 없습니다", tw: "無法計算此算式", uk: "Не вдається обчислити", es: "No se puede calcular eso", fr: "Calcul impossible", de: "Das lässt sich nicht berechnen", tr: "Bu hesaplanamıyor", pl: "Nie można tego obliczyć")),
    }
}

/// `s` with the brackets that were left open closed, as the history shows it.
pub(super) fn closed(s: String) -> String {
    let open = s.matches('(').count().saturating_sub(s.matches(')').count());
    s + &")".repeat(open)
}

pub(super) fn show_converted(category: usize, v: Option<Num>, from: usize, to: usize) -> String {
    v.map(|v| convert(category, v.v, from, to)).filter(|r| r.is_finite()).map_or(String::new(), show)
}

/// The digits of the display `id`, as large as its text allows.
fn resize_digits(id: usize) {
    let h = item(id);
    let wide = FONTS.with_borrow_mut(|f| {
        if f.is_empty() {
            f.extend(SIZES.map(|pt| font(theme::ui_face(), pt) as isize));
        }
        f.clone()
    });
    let size = unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, wide[0] as HGDIOBJ);
        let (mut size, s) = (SIZE { cx: 0, cy: 0 }, w(&text(h)));
        GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32 - 1, &mut size);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        faces::display_size(size.cx, client(h).0 - px(8), &SIZES)
    };
    let font = wide[SIZES.iter().position(|&s| s == size).unwrap_or(0)];
    if send(h, WM_GETFONT, 0, 0) != font {
        send(h, WM_SETFONT, font as usize, 1);
        // the text stands in the middle of its box: measure the box again
        unsafe { SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED) };
    }
}

pub(super) fn update() {
    let v = calc(&text(item(FIELD)));
    resize_digits(FIELD);
    if MODE.get() == Mode::Programmer {
        set_text(item(BASES), &v.map_or(String::new(), Num::bases));
    }
    if MODE.get() == Mode::Converter {
        let sel = |id| send(item(id), CB_GETCURSEL, 0, 0).max(0) as usize;
        set_text(item(RESULT), &show_converted(sel(CAT), v, sel(FROM), sel(TO)));
        resize_digits(RESULT);
    }
}

pub(super) fn fill_units() {
    let c = send(item(CAT), CB_GETCURSEL, 0, 0).max(0) as usize;
    for (id, first) in [(FROM, 0), (TO, 1)] {
        send(item(id), CB_RESETCONTENT, 0, 0);
        for (name, _) in categories()[c].1 {
            send(item(id), CB_ADDSTRING, 0, w(name).as_ptr() as isize);
        }
        send(item(id), CB_SETCURSEL, first, 0);
    }
}

pub(super) fn set_mode(h: HWND, mode: Mode) {
    let left = text(item(FIELD));
    if clean(&left, mode) != left {
        // the other modes have no hex digits: 0xff would turn into 0 at the next key, and 2e+1 of the scientific mode into 20
        put(&calc(&left).map_or(String::new(), Num::show));
    }
    MODE.set(mode);
    let visible = |id: usize, on: bool| unsafe { ShowWindow(item(id), if on { SW_SHOW } else { SW_HIDE }) };
    let keys = mode != Mode::Converter;
    for i in 0..BASE.len() + MEMORY.len() {
        visible(KEY0 + i, keys);
    }
    let labels: &[&str] = if mode == Mode::Programmer { &PROG } else { &SCI };
    for (i, label) in labels.iter().enumerate() {
        set_text(item(EXTRA0 + i), label.trim());
        set_face(item(EXTRA0 + i), faces::face(label));
        visible(EXTRA0 + i, mode == Mode::Scientific || mode == Mode::Programmer);
    }
    visible(ANGLE, mode == Mode::Scientific);
    visible(HISTORY, keys);
    visible(BASES, mode == Mode::Programmer);
    for id in [CAT, FROM, TO, RESULT] {
        visible(id, !keys);
    }
    let (width, height) = match mode {
        Mode::Standard => (580, 540),
        Mode::Scientific => (800, 540),
        Mode::Programmer => (800, 650),
        Mode::Converter => (460, 320),
    };
    unsafe {
        SetWindowPos(h, std::ptr::null_mut(), 0, 0, px(width), px(height), SWP_NOMOVE | SWP_NOZORDER);
        send(h, WM_SIZE, 0, 0);
        InvalidateRect(h, std::ptr::null(), 1);
    }
    update();
}

pub(super) fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let (edge, gap) = (px(12), px(4));
    let mode = MODE.get();
    let wide = cx - 2 * edge;
    place(item(FIELD), edge, px(4), wide, px(60));
    let mut top = px(72);
    if mode == Mode::Converter {
        let half = (wide - px(8)) / 2;
        place(item(CAT), edge, top, wide, px(300));
        place(item(FROM), edge, top + px(40), half, px(300));
        place(item(TO), edge + half + px(8), top + px(40), half, px(300));
        place(item(RESULT), edge, top + px(84), wide, px(60));
        resize_digits(FIELD);
        resize_digits(RESULT);
        return;
    }
    if mode == Mode::Programmer {
        place(item(BASES), edge, top, wide, px(92));
        top += px(100);
    }
    let history = px(190);
    let columns = if mode == Mode::Standard { 4 } else { 7 };
    let area = wide - history - px(12) + gap; // each key brings its gap
    let (kw, kh) = (area / columns, (cy - top - edge + gap) / 7);
    for i in 0..4 {
        place(item(KEY0 + BASE.len() + i as usize), edge + i * (area / 4), top, area / 4 - gap, kh - gap);
    }
    let left = if columns == 4 { 0 } else { 3 };
    for i in 0..24 {
        place(item(KEY0 + i as usize), edge + (left + i % 4) * kw, top + (i / 4 + 1) * kh, kw - gap, kh - gap);
    }
    for i in 0..12 {
        place(item(EXTRA0 + i as usize), edge + (i % 3) * kw, top + (i / 3 + 1) * kh, kw - gap, kh - gap);
    }
    place(item(ANGLE), edge, top + 5 * kh, 3 * kw - gap, kh - gap);
    place(item(HISTORY), cx - edge - history, top, history, cy - top - edge);
    resize_digits(FIELD);
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            MAIN_H.set(h as isize);
            let e = ctl(h, "EDIT", "", WS_TABSTOP | (ES_RIGHT | ES_AUTOHSCROLL) as u32, 0, FIELD);
            theme::frame(e, Frame::Bare);
            let list = ctl(h, "LISTBOX", "", WS_TABSTOP | WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32 | WS_HSCROLL, 0, HISTORY);
            theme::frame(list, Frame::Rows);
            theme::hint(list, t!("Здесь появятся результаты", "Results will appear here", ar: "ستظهر النتائج هنا", ja: "結果はここに表示されます", pt: "Os resultados aparecem aqui", zh: "结果将显示在这里", tw: "結果會顯示在這裡", ko: "결과가 여기에 표시됩니다", uk: "Тут з'являться результати", es: "Los resultados aparecerán aquí", fr: "Les résultats s'afficheront ici", de: "Ergebnisse erscheinen hier", tr: "Sonuçlar burada görünür", pl: "Wyniki pojawią się tutaj", cs: "Zde se objeví výsledky"));
            let b = ctl(h, "EDIT", "", (ES_MULTILINE | ES_READONLY) as u32, 0, BASES);
            theme::frame(b, Frame::Text);
            send(b, WM_SETFONT, font("Consolas", 11) as usize, 1);
            for (i, k) in BASE.iter().chain(&MEMORY).enumerate() {
                let b = ctl(h, "BUTTON", k, WS_TABSTOP, 0, KEY0 + i);
                dress(b, k);
            }
            store(Num::default());
            for i in 0..12 { dress(ctl(h, "BUTTON", "", WS_TABSTOP, 0, EXTRA0 + i), "sin"); }
            set_kind(ctl(h, "BUTTON", "DEG", WS_TABSTOP, 0, ANGLE), KIND_KEY);
            let cat = combo(h, CAT);
            for (name, _) in categories() {
                send(cat, CB_ADDSTRING, 0, w(name).as_ptr() as isize);
            }
            send(cat, CB_SETCURSEL, 0, 0);
            for id in [FROM, TO] {
                combo(h, id);
            }
            let r = ctl(h, "EDIT", "", (ES_RIGHT | ES_READONLY) as u32, 0, RESULT);
            theme::frame(r, Frame::Bare);
            fill_units();
            menu(h, &[(t!("Режим", "Mode", ja: "モード", pt: "Modo", zh: "模式", cs: "Režim", ko: "모드", tw: "模式", uk: "Режим", ar: "الوضع", es: "Modo", fr: "Mode", de: "Modus", tr: "Mod", pl: "Tryb"), &[(10, t!("Обычный\tCtrl+1", "Standard\tCtrl+1", ja: "標準\tCtrl+1", pt: "Padrão\tCtrl+1", zh: "标准\tCtrl+1", cs: "Standardní\tCtrl+1", ko: "표준\tCtrl+1", tw: "標準\tCtrl+1", uk: "Звичайний\tCtrl+1", ar: "القياسي\tCtrl+1", es: "Estándar\tCtrl+1", fr: "Standard\tCtrl+1", de: "Standard\tStrg+1", tr: "Standart\tCtrl+1", pl: "Standardowy\tCtrl+1")), (11, t!("Инженерный\tCtrl+2", "Scientific\tCtrl+2", ja: "関数電卓\tCtrl+2", pt: "Científica\tCtrl+2", zh: "科学\tCtrl+2", cs: "Vědecká\tCtrl+2", ko: "공학용\tCtrl+2", tw: "工程\tCtrl+2", uk: "Інженерний\tCtrl+2", ar: "العلمي\tCtrl+2", es: "Científica\tCtrl+2", fr: "Scientifique\tCtrl+2", de: "Wissenschaftlich\tStrg+2", tr: "Bilimsel\tCtrl+2", pl: "Naukowy\tCtrl+2")), (12, t!("Программист\tCtrl+3", "Programmer\tCtrl+3", ja: "プログラマー\tCtrl+3", pt: "Programador\tCtrl+3", zh: "程序员\tCtrl+3", cs: "Programátorská\tCtrl+3", ko: "프로그래머\tCtrl+3", tw: "程式設計師\tCtrl+3", uk: "Програміст\tCtrl+3", ar: "المبرمج\tCtrl+3", es: "Programador\tCtrl+3", fr: "Programmeur\tCtrl+3", de: "Programmierer\tStrg+3", tr: "Programcı\tCtrl+3", pl: "Programisty\tCtrl+3")), (13, t!("Конвертер\tCtrl+4", "Converter\tCtrl+4", ja: "単位変換\tCtrl+4", pt: "Conversor\tCtrl+4", zh: "单位换算\tCtrl+4", cs: "Převodník\tCtrl+4", ko: "변환기\tCtrl+4", tw: "單位轉換器\tCtrl+4", uk: "Конвертер\tCtrl+4", ar: "المحوّل\tCtrl+4", es: "Conversor\tCtrl+4", fr: "Convertisseur\tCtrl+4", de: "Umrechner\tStrg+4", tr: "Dönüştürücü\tCtrl+4", pl: "Konwerter\tCtrl+4"))]),
                (t!("Журнал", "History", ja: "履歴", pt: "Histórico", zh: "历史记录", tw: "歷程記錄", ko: "기록", uk: "Журнал", cs: "Historie", es: "Historial", fr: "Historique", de: "Verlauf", tr: "Geçmiş", pl: "Historia"), &[
                    (history::COPY, t!("Копировать результат", "Copy result", ja: "結果をコピー", pt: "Copiar resultado", zh: "复制结果", tw: "複製結果", ko: "결과 복사", uk: "Копіювати результат", cs: "Kopírovat výsledek", es: "Copiar resultado", fr: "Copier le résultat", de: "Ergebnis kopieren", tr: "Sonucu kopyala", pl: "Kopiuj wynik")),
                    (history::CLEAR, t!("Очистить журнал", "Clear history", ja: "履歴を消去", pt: "Limpar histórico", zh: "清除历史记录", tw: "清除歷程記錄", ko: "기록 지우기", uk: "Очистити журнал", cs: "Vymazat historii", es: "Borrar historial", fr: "Effacer l’historique", de: "Verlauf löschen", tr: "Geçmişi temizle", pl: "Wyczyść historię"))])]);
        }
        WM_SIZE => layout(h),
        WM_SETFOCUS => unsafe { SetFocus(item(FIELD)); },
        WM_CONTEXTMENU if wp as HWND == item(HISTORY) => history::menu(h, lp),
        WM_COMMAND => {
            let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
            match id {
                FIELD if code == EN_CHANGE => {
                    // typed or pasted letters vanish, the caret stays where it was
                    let s = text(item(FIELD));
                    if let Some(new) = RESULT_SHOWN.take().and_then(|r| super::after_result(&r, &s)) {
                        put(&new);
                        return 0;
                    }
                    let good = clean(&s, MODE.get());
                    if good != s {
                        let mut end = 0u32;
                        send(item(FIELD), EM_GETSEL, 0, &mut end as *mut u32 as isize);
                        let at = (end as usize).saturating_sub(s.encode_utf16().count().saturating_sub(good.encode_utf16().count()));
                        set_text(item(FIELD), &good);
                        send(item(FIELD), EM_SETSEL, at, at as isize);
                    }
                    update();
                }
                CAT if code == CBN_SELCHANGE => {
                    fill_units();
                    update();
                }
                FROM | TO if code == CBN_SELCHANGE => update(),
                HISTORY if code == LBN_DBLCLK => history::take(),
                8 if unsafe { GetFocus() } == item(HISTORY) => history::take(),
                8 => equals(h),
                9 => put(""),
                10 => set_mode(h, Mode::Standard),
                11 => set_mode(h, Mode::Scientific),
                12 => set_mode(h, Mode::Programmer),
                13 => set_mode(h, Mode::Converter),
                history::COPY => {
                    if let Some(r) = history::chosen() {
                        copy_text(h, &r);
                    }
                }
                history::CLEAR => history::clear(),
                ANGLE if code == BN_CLICKED => {
                    RADIANS.set(!RADIANS.get());
                    set_text(item(ANGLE), if RADIANS.get() { "RAD" } else { "DEG" });
                    unsafe { SetFocus(item(FIELD)) };
                }
                i if i >= KEY0 && code == BN_CLICKED => {
                    let key = if i >= EXTRA0 {
                        if MODE.get() == Mode::Programmer { PROG[i - EXTRA0] } else { SCI[i - EXTRA0] }
                    } else {
                        BASE.iter().chain(&MEMORY).nth(i - KEY0).copied().unwrap_or("")
                    };
                    press(h, key);
                    unsafe { SetFocus(item(FIELD)) };
                }
                _ => {}
            }
        }
        WM_DESTROY => {
            super::last::keep(MODE.get());
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

