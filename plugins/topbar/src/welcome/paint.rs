//! The welcome window's picture: a small desktop per look, drawn from what the look sets.

use super::*;

pub(super) fn title() -> &'static str {
    t!("Добро пожаловать в WinRust", "Welcome to WinRust", ar: "مرحبًا بك في WinRust", ja: "WinRust へようこそ", pt: "Bem-vindo ao WinRust", zh: "欢迎使用 WinRust", es: "Te damos la bienvenida a WinRust", de: "Willkommen bei WinRust", fr: "Bienvenue dans WinRust", tr: "WinRust'a hoş geldiniz", tw: "歡迎使用 WinRust", ko: "WinRust에 오신 것을 환영합니다", uk: "Ласкаво просимо до WinRust", pl: "Witamy w WinRust")
}

fn question() -> &'static str {
    t!("Как должен выглядеть компьютер? Нажмите - и панель сразу изменится.", "How should your computer look? Click one and the taskbar changes at once.", ar: "كيف تريد أن يبدو حاسوبك؟ انقر على أحدها وسيتغير الشريط فورًا.", ja: "どの見た目にしますか？クリックするとタスクバーがすぐに変わります。", pt: "Com qual cara você quer o computador? Clique em uma e a barra muda na hora.", zh: "您希望电脑是什么样子？点击其中一个，任务栏会立即改变。", es: "¿Qué aspecto quieres para tu equipo? Haz clic en uno y la barra cambia al instante.", de: "Wie soll der Computer aussehen? Ein Klick, und die Leiste ändert sich sofort.", fr: "Quel aspect pour votre ordinateur ? Un clic et la barre change aussitôt.", tr: "Bilgisayarınız nasıl görünsün? Birine tıklayın, çubuk hemen değişir.", tw: "您希望電腦是什麼樣子？點一下，工作列會立即改變。", ko: "어떤 모습으로 할까요? 클릭하면 작업 표시줄이 바로 바뀝니다.", uk: "Який вигляд має мати комп'ютер? Натисніть, і панель одразу зміниться.", pl: "Jak ma wyglądać komputer? Kliknij, a pasek od razu się zmieni.")
}

fn later() -> &'static str {
    t!("Всё это можно изменить позже: Настройки › Панель задач › Темы", "All of it can be changed later: Settings › Taskbar › Themes", pt: "Dá para mudar tudo depois em Configurações › Barra de tarefas › Temas", es: "Todo se puede cambiar después: Ajustes › Barra de tareas › Temas", zh: "以后可以随时更改：设置 › 任务栏 › 主题", tw: "之後可以隨時變更：設定 › 工作列 › 佈景主題")
}

fn keep() -> &'static str {
    t!("Оставить как есть", "Keep it as it is", ar: "الإبقاء كما هو", ja: "このままにする", pt: "Deixar como está", zh: "保持原样", es: "Dejarlo como está", de: "So lassen", fr: "Laisser tel quel", tr: "Olduğu gibi kalsın", tw: "保持原樣", ko: "그대로 두기", uk: "Залишити як є", pl: "Zostaw tak, jak jest")
}

fn done() -> &'static str {
    t!("Готово", "Done", ar: "تم", ja: "完了", pt: "Pronto", zh: "完成", es: "Listo", de: "Fertig", fr: "Terminé", tr: "Bitti", tw: "完成", ko: "완료", uk: "Готово", pl: "Gotowe")
}

fn boxed(l: i32, t: i32, w: i32, h: i32) -> RECT { RECT { left: px(l), top: px(t), right: px(l + w), bottom: px(t + h) } }

fn place(i: usize) -> RECT {
    match i {
        KEEP => boxed(W - 28 - 130 - 12 - 170, H - 62, 170, 38),
        DONE => boxed(W - 28 - 130, H - 62, 130, 38),
        _ => boxed(28 + (i as i32 % 3) * 246, 112 + (i as i32 / 3) * 186, 232, 172),
    }
}

pub(super) fn hit(x: i32, y: i32) -> Option<usize> {
    (0..=DONE).find(|&i| { let r = place(i); x >= r.left && x < r.right && y >= r.top && y < r.bottom })
}

unsafe fn words(dc: HDC, s: &str, mut r: RECT, color: u32, size: i32, weight: i32, flags: u32) {
    let font = CreateFontW(-px(size), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr());
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, color);
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags | DT_NOPREFIX | DT_END_ELLIPSIS);
    SelectObject(dc, old);
    DeleteObject(font);
}

const APPS: [(u8, u8, u8); 6] = [(10, 132, 255), (48, 209, 88), (255, 159, 10), (255, 69, 58), (191, 90, 242), (100, 210, 255)];

/// A small screen in `r` with the bars of look `k`. Lengths are for a picture 216 wide and 100 high.
unsafe fn desktop(dc: HDC, r: RECT, k: Ready) {
    let at = |l: i32, t: i32, w: i32, h: i32| RECT { left: r.left + px(l), top: r.top + px(t), right: r.left + px(l + w), bottom: r.top + px(t + h) };
    let app = |i: usize| { let (a, b, c) = APPS[i % APPS.len()]; rgb(a, b, c) };
    let sky = match k { Ready::Mac => rgb(92, 84, 178), Ready::Win11 => rgb(38, 98, 190), Ready::Win10 => rgb(18, 92, 158), Ready::Deepin => rgb(28, 126, 156), Ready::Gnome => rgb(128, 52, 96), Ready::Light => rgb(70, 78, 92) };
    fill(dc, r, sky, px(10));
    let (white, dark) = (rgb(255, 255, 255), rgb(24, 26, 32));
    // a window, so that it reads as a desktop
    let (wx, wy) = if k == Ready::Gnome { (62, 24) } else { (52, 22) };
    fill(dc, at(wx, wy, 112, 48), mix(sky, white, 0.82), px(5));
    fill(dc, at(wx, wy, 112, 9), mix(sky, white, 0.62), px(5));
    if k == Ready::Mac {
        for i in 0..3 { fill(dc, at(wx + 4 + i * 6, wy + 3, 4, 4), app([3, 2, 1][i as usize]), px(4)); }
    } else {
        fill(dc, at(wx + 104, wy + 3, 4, 4), app(3), px(1));
    }
    let row = |x: i32, y: i32, size: i32, gap: i32, round: i32| for i in 0..6 { fill(dc, at(x + i * (size + gap), y, size, size), app(i as usize), px(round)); };
    match k {
        Ready::Mac => {
            fill(dc, at(0, 0, 216, 8), mix(sky, dark, 0.55), px(4));
            fill(dc, at(200, 3, 10, 2), white, 0);
            fill(dc, at(52, 80, 112, 17), mix(sky, white, 0.45), px(8));
            row(58, 83, 11, 7, 6);
        }
        Ready::Win11 => {
            fill(dc, at(0, 84, 216, 16), mix(sky, dark, 0.72), px(6));
            row(74, 88, 8, 4, 3);
            fill(dc, at(194, 90, 14, 3), white, 0);
        }
        Ready::Win10 => {
            fill(dc, at(0, 86, 216, 14), mix(sky, dark, 0.86), px(4));
            fill(dc, at(5, 90, 6, 6), white, 0);
            fill(dc, at(17, 88, 48, 10), mix(dark, white, 0.22), 0);
            row(72, 89, 8, 4, 0);
            fill(dc, at(194, 91, 14, 3), white, 0);
        }
        Ready::Deepin => {
            fill(dc, at(32, 75, 152, 21), mix(sky, white, 0.32), px(10));
            row(40, 78, 15, 7, 7);
            fill(dc, at(172, 84, 8, 3), white, 0);
        }
        Ready::Gnome => {
            fill(dc, at(0, 0, 216, 8), dark, px(4));
            fill(dc, at(100, 3, 16, 2), white, 0);
            fill(dc, at(0, 10, 18, 90), mix(sky, dark, 0.6), px(4));
            for i in 0..6 { fill(dc, at(4, 14 + i * 14, 10, 10), app(i as usize), px(4)); }
        }
        Ready::Light => row(74, 87, 8, 4, 3),
    }
}

unsafe fn draw(dc: HDC, all: RECT) {
    let p = pal();
    fill(dc, all, p.bg, 0);
    let line = DT_SINGLELINE | DT_VCENTER;
    words(dc, title(), boxed(28, 24, W - 56, 38), p.text, 26, 600, line);
    words(dc, question(), boxed(28, 64, W - 56, 26), p.dim, 14, 400, line);
    let (hover, keys, chosen) = STATE.with(|s| (s.hover.get(), s.keys.get(), s.chosen.get()));
    for (i, &k) in READY.iter().enumerate() {
        let r = place(i);
        let on = chosen == Some(i);
        let edge = if on || keys == Some(i) { p.accent } else { p.line };
        let b = if on || keys == Some(i) { px(2) } else { 1 };
        fill(dc, r, edge, px(14));
        let inner = RECT { left: r.left + b, top: r.top + b, right: r.right - b, bottom: r.bottom - b };
        fill(dc, inner, if hover == Some(i) { mix(card(), p.text, 0.06) } else { card() }, px(14) - b);
        desktop(dc, RECT { left: r.left + px(8), top: r.top + px(8), right: r.left + px(8 + 216), bottom: r.top + px(108) }, k);
        let (name, about) = k.words();
        let text = |t: i32, h: i32| RECT { left: r.left + px(12), top: r.top + px(t), right: r.right - px(12), bottom: r.top + px(t + h) };
        words(dc, name, text(114, 20), if on { p.accent } else { p.text }, 14, 600, line);
        words(dc, about, text(134, 34), p.dim, 12, 400, DT_WORDBREAK | DT_EDITCONTROL);
    }
    let foot = RECT { left: px(28), top: px(H - 51), right: place(KEEP).left - px(16), bottom: px(H - 16) };
    words(dc, later(), foot, p.dim, 12, 400, DT_WORDBREAK);
    for (i, s, base, ink) in [(KEEP, keep(), card(), p.text), (DONE, done(), p.accent, on_accent())] {
        let r = place(i);
        let b = if keys == Some(i) { px(2) } else { 1 };
        fill(dc, r, if keys == Some(i) { p.text } else if i == DONE { base } else { p.line }, px(10));
        fill(dc, RECT { left: r.left + b, top: r.top + b, right: r.right - b, bottom: r.bottom - b }, if hover == Some(i) { mix(base, ink, 0.12) } else { base }, px(10) - b);
        words(dc, s, r, ink, 14, 600, line | DT_CENTER);
    }
}

pub(super) unsafe fn window(h: HWND) {
    let mut ps = zeroed();
    let dc = BeginPaint(h, &mut ps);
    let mut r: RECT = zeroed();
    GetClientRect(h, &mut r);
    let (mem, bmp) = (CreateCompatibleDC(dc), CreateCompatibleBitmap(dc, r.right, r.bottom));
    let old = SelectObject(mem, bmp);
    draw(mem, r);
    BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
    EndPaint(h, &ps);
}
