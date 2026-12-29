//! The "Bar at the top" page: the menu bar along the top of the screen, what stands on it, and each meter's look.

use super::sections::{ch, ch_h, sw, sw_h};
use super::{appdata_dir, flag_state, read_opt, reload_topbar, write_opt};
use crate::*;
use std::cell::Cell;
use winrust_common::meter_look::{self as ml, Field, Looks};

const HEIGHTS: [u32; 11] = [20, 22, 24, 26, 28, 30, 32, 36, 40, 44, 48];
const TEXTS: [u32; 9] = [70, 80, 90, 100, 110, 120, 130, 145, 160];
const WIDTHS: [u32; 12] = [12, 16, 20, 24, 28, 34, 40, 50, 60, 80, 100, 120];
const TALLS: [u32; 7] = [30, 40, 50, 60, 70, 80, 90];
const GAPS: [u32; 9] = [2, 4, 6, 8, 10, 12, 16, 20, 24];
/// COLORREFs a graph or a number can take; any other is picked in Windows' dialog.
const INKS: [u32; 9] = [0xFFFFFF, 0x000000, 0xFF840A, 0x58D130, 0x0A9FFF, 0x3A45FF, 0xDE52BF, 0xC7B030, 0x0AD6FF];
const HEIGHT_FILE: &str = "topbar-menu-bar-size.txt";

thread_local! { static WHICH: Cell<usize> = const { Cell::new(0) }; } // the meter being set: 0 all, then METERS

fn which() -> Option<usize> { WHICH.get().checked_sub(1) }

fn looks() -> Looks {
    appdata_dir().and_then(|d| std::fs::read_to_string(d.join(ml::FILE)).ok()).map_or_else(Looks::default, |t| Looks::parse(&t))
}

fn save(l: &Looks) {
    if let Some(f) = appdata_dir().map(|d| d.join(ml::FILE)) {
        let _ = if l.is_default() { std::fs::remove_file(f) } else { std::fs::write(f, l.text()) };
    }
    reload_topbar(0);
}

fn set(f: Field, v: u32) {
    let mut l = looks();
    l.set(which(), f, Some(v));
    save(&l);
}

fn now(f: Field) -> u32 { looks().get(which(), f) }

/// The switches of a meter, by number: its name, bold digits, the warning colours.
fn switch(id: u8) -> Option<Field> {
    match id { 130 => Some(Field::Tag), 131 => Some(Field::Bold), 132 => Some(Field::Alarm), _ => None }
}
pub(super) fn flag(id: u8) -> Option<bool> { switch(id).map(|f| now(f) != 0) }
pub(super) fn toggle(id: u8) { if let Some(f) = switch(id) { set(f, (now(f) == 0) as u32); } }

fn meter_names() -> [&'static str; 5] {
    [t!("Процессор", "Processor", pt: "Processador", es: "Procesador", zh: "处理器", tw: "處理器"),
        t!("Память", "Memory", pt: "Memória", es: "Memoria", zh: "内存", tw: "記憶體"),
        t!("Видеокарта", "Graphics card", pt: "Placa de vídeo", es: "Tarjeta gráfica", zh: "显卡", tw: "顯示卡"),
        t!("Диск", "Disk", pt: "Disco", es: "Disco", zh: "磁盘", tw: "磁碟"),
        t!("Скорость сети", "Network speed", pt: "Velocidade da rede", es: "Velocidad de red", zh: "网络速度", tw: "網路速度")]
}

pub(super) fn rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    let hinted = |r: Row, h: &str| Row::Hint(Box::new(r), h.into());
    let mut v = vec![
        head(t!("Строка меню вверху экрана", "Menu bar at the top of the screen", pt: "Barra de menus no topo da tela", es: "Barra de menús en la parte superior", zh: "屏幕顶部菜单栏", tw: "螢幕頂端選單列")),
        sw_h::<112>(t!("Показывать строку меню", "Show the menu bar", pt: "Mostrar a barra de menus", es: "Mostrar la barra de menús", zh: "显示菜单栏", tw: "顯示選單列"),
            t!("Как на Mac: программа впереди, её меню, состояние и часы. Нужна панель не сверху", "Like on a Mac: the app in front, its menus, the status and the clock. The taskbar must not be at the top", pt: "Como no Mac: o app em uso, seus menus, o estado e o relógio. A barra de tarefas não pode estar no topo", es: "Como en Mac: la app activa, sus menús, el estado y el reloj. La barra de tareas no puede estar arriba", zh: "类似 Mac：当前应用、其菜单、状态和时钟。任务栏不能位于顶部", tw: "類似 Mac：目前的應用程式、其選單、狀態和時鐘。工作列不能位於頂端")),
    ];
    if flag_state(112) != Some(true) { return v; }
    v.extend([
        sw_h::<117>(t!("Вид как на Mac", "Look like a Mac", pt: "Visual igual ao do macOS", es: "Aspecto como en Mac", zh: "Mac 外观", tw: "Mac 外觀"),
            t!("Без фона: только тексты, белые или чёрные по обоям, и часы с датой", "No background: only texts, white or black by the wallpaper, and the clock with the date", pt: "Sem fundo: só os textos, brancos ou pretos conforme o papel de parede, e o relógio com a data", es: "Sin fondo: solo textos, blancos o negros según el fondo, y el reloj con la fecha", zh: "无背景：仅文字，随壁纸显示黑色或白色，时钟带日期", tw: "無背景：僅文字，隨桌布顯示黑色或白色，時鐘附日期")),
        ch::<120>(t!("Высота", "Height", pt: "Altura", es: "Altura", zh: "高度", tw: "高度")),
        sw_h::<118>(t!("Не повторять на нижней панели", "Do not repeat on the taskbar", pt: "Não repetir na barra de baixo", es: "No repetir en la barra de abajo", zh: "不在任务栏上重复", tw: "不在工作列上重複"),
            t!("Что видно вверху, внизу не показывается", "What stands on top is left out at the bottom", pt: "O que aparece em cima some da barra de baixo", es: "Lo que está arriba se quita de abajo", zh: "顶部已显示的内容不在底部显示", tw: "頂端已顯示的內容不在底部顯示")),
        head(t!("Что показывать", "What to show", pt: "O que mostrar", es: "Qué mostrar", zh: "显示内容", tw: "顯示內容")),
        sw::<129>(t!("Меню программы", "The app's menus", pt: "Menus do aplicativo", es: "Menús de la app", zh: "应用菜单", tw: "應用程式選單")),
        sw::<113>(t!("Сеть, звук, батарея и поиск справа", "Network, sound, battery and search at the right", pt: "Rede, som, bateria e pesquisa à direita", es: "Red, sonido, batería y búsqueda a la derecha", zh: "右侧显示网络、声音、电池和搜索", tw: "右側顯示網路、音效、電池和搜尋")),
    ]);
    if flag_state(113) == Some(true) {
        v.extend([
            sw::<124>(t!("Сеть", "Network", pt: "Rede", es: "Red", zh: "网络", tw: "網路")),
            sw::<125>(t!("Звук", "Sound", pt: "Som", es: "Sonido", zh: "声音", tw: "音效")),
            sw::<126>(t!("Батарея", "Battery", pt: "Bateria", es: "Batería", zh: "电池", tw: "電池")),
            sw::<127>(t!("Поиск", "Search", pt: "Pesquisa", es: "Búsqueda", zh: "搜索", tw: "搜尋")),
        ]);
    }
    v.push(sw::<128>(t!("Часы", "Clock", pt: "Relógio", es: "Reloj", zh: "时钟", tw: "時鐘")));
    v.push(sw::<53>(t!("Секунды на часах", "Seconds on the clock", pt: "Segundos no relógio", es: "Segundos en el reloj", zh: "时钟显示秒数", tw: "時鐘顯示秒數")));
    let [cpu, memory, gpu, disk, traffic] = meter_names();
    v.extend([
        head(t!("Показатели", "Meters", pt: "Medidores", es: "Medidores", zh: "监测", tw: "監測")),
        sw_h::<119>(cpu, t!("Наведите или щёлкните на строке: видно, какие программы нагружают", "Point at it or click it on the bar to see which apps use it", pt: "Passe o mouse ou clique nele na barra para ver o que está usando", es: "Pasa el ratón o haz clic en la barra para ver qué lo usa", zh: "在栏上悬停或点击，可查看哪些程序在使用", tw: "在列上停留或點擊，可查看哪些程式在使用")),
        sw::<120>(memory), sw::<121>(gpu), sw::<122>(disk), sw::<123>(traffic),
    ]);
    if (119..=123).any(|id| flag_state(id) == Some(true)) { v.extend(meter_rows()); }
    v.push(hinted(Row::Item(t!("Обычный вид показателей", "Usual look of the meters", pt: "Voltar os medidores ao padrão", es: "Aspecto habitual de los medidores", zh: "恢复监测项默认外观", tw: "恢復監測項預設外觀").into(), String::new(), Cmd::BarAction(58)),
        t!("На самой строке: правая кнопка по показателю, а порядок меняется перетаскиванием", "On the bar itself: right-click a meter, or drag to change the order", pt: "Na própria barra: botão direito em um medidor, e arraste para mudar a ordem", es: "En la propia barra: clic derecho en un medidor, y arrastra para cambiar el orden", zh: "也可在栏上右键点击监测项，拖动可更改顺序", tw: "也可在列上以右鍵點擊監測項，拖曳可變更順序")));
    v
}

fn meter_rows() -> Vec<Row> {
    let (text, graph) = (now(Field::Show) != 1, now(Field::Show) != 0);
    let more = |label: &str, id| Row::Item(label.into(), t!("Выбрать…", "Choose…", pt: "Escolher…", es: "Elegir…", zh: "选择…", tw: "選擇…").into(), Cmd::BarAction(id));
    let mut v = vec![
        Row::Header(t!("Вид показателей", "Look of the meters", pt: "Visual dos medidores", es: "Aspecto de los medidores", zh: "监测项外观", tw: "監測項外觀").into()),
        ch_h::<122>(t!("Настроить", "Set up", pt: "Ajustar", es: "Ajustar", zh: "设置对象", tw: "設定對象"),
            t!("Все сразу или каждый отдельно", "All at once or each on its own", pt: "Todos juntos ou cada um separado", es: "Todos a la vez o cada uno por separado", zh: "全部一起或单独设置", tw: "全部一起或個別設定")),
        ch::<123>(t!("Показывать", "Show", pt: "Mostrar", es: "Mostrar", zh: "显示", tw: "顯示")),
        sw::<130>(t!("Название (CPU, RAM…)", "Name (CPU, RAM…)", pt: "Nome (CPU, RAM…)", es: "Nombre (CPU, RAM…)", zh: "名称（CPU、RAM…）", tw: "名稱（CPU、RAM…）")),
        ch::<124>(t!("Размер текста", "Text size", pt: "Tamanho do texto", es: "Tamaño del texto", zh: "文字大小", tw: "文字大小")),
        sw::<131>(t!("Жирный текст", "Bold text", pt: "Texto em negrito", es: "Texto en negrita", zh: "粗体", tw: "粗體")),
    ];
    if text {
        v.push(ch::<130>(t!("Цвет числа", "Number color", pt: "Cor do número", es: "Color del número", zh: "数字颜色", tw: "數字色彩")));
        v.push(more(t!("Другой цвет числа", "Another number color", pt: "Outra cor para o número", es: "Otro color del número", zh: "其他数字颜色", tw: "其他數字色彩"), 57));
    }
    if graph {
        v.extend([
            ch::<125>(t!("Вид графика", "Kind of graph", pt: "Tipo de gráfico", es: "Tipo de gráfico", zh: "图表类型", tw: "圖表類型")),
            ch::<126>(t!("Ширина графика", "Graph width", pt: "Largura do gráfico", es: "Ancho del gráfico", zh: "图表宽度", tw: "圖表寬度")),
            ch::<127>(t!("Высота графика", "Graph height", pt: "Altura do gráfico", es: "Altura del gráfico", zh: "图表高度", tw: "圖表高度")),
            ch::<129>(t!("Цвет графика", "Graph color", pt: "Cor do gráfico", es: "Color del gráfico", zh: "图表颜色", tw: "圖表色彩")),
            more(t!("Другой цвет графика", "Another graph color", pt: "Outra cor para o gráfico", es: "Otro color del gráfico", zh: "其他图表颜色", tw: "其他圖表色彩"), 56),
            sw::<132>(t!("Жёлтый и красный при высокой нагрузке", "Amber and red under high load", pt: "Amarelo e vermelho com uso alto", es: "Ámbar y rojo con carga alta", zh: "高负载时显示黄色和红色", tw: "高負載時顯示黃色和紅色")),
        ]);
    }
    v.push(ch::<128>(t!("Отступ между показателями", "Room between meters", pt: "Espaço entre os medidores", es: "Espacio entre medidores", zh: "监测项间距", tw: "監測項間距")));
    v
}

/// `vals` with their unit; one the list does not have (the bar's own menu goes in steps) stands at its end.
fn numbers(vals: &[u32], cur: u32, unit: &str) -> (Vec<String>, Option<usize>) {
    let mut v: Vec<String> = vals.iter().map(|n| format!("{n} {unit}")).collect();
    let at = vals.iter().position(|n| *n == cur).unwrap_or_else(|| { v.push(format!("{cur} {unit}")); v.len() - 1 });
    (v, Some(at))
}

fn inks(cur: u32) -> (Vec<String>, Option<usize>) {
    let mut v: Vec<String> = [t!("Как в теме", "As in the theme", pt: "Como no tema", es: "Como en el tema", zh: "跟随主题", tw: "跟隨佈景主題"),
        t!("Белый", "White", pt: "Branco", es: "Blanco", zh: "白色", tw: "白色"), t!("Чёрный", "Black", pt: "Preto", es: "Negro", zh: "黑色", tw: "黑色"),
        t!("Синий", "Blue", pt: "Azul", es: "Azul", zh: "蓝色", tw: "藍色"), t!("Зелёный", "Green", pt: "Verde", es: "Verde", zh: "绿色", tw: "綠色"),
        t!("Оранжевый", "Orange", pt: "Laranja", es: "Naranja", zh: "橙色", tw: "橙色"), t!("Красный", "Red", pt: "Vermelho", es: "Rojo", zh: "红色", tw: "紅色"),
        t!("Фиолетовый", "Purple", pt: "Roxo", es: "Morado", zh: "紫色", tw: "紫色"), t!("Бирюзовый", "Teal", pt: "Turquesa", es: "Turquesa", zh: "青色", tw: "青色"),
        t!("Жёлтый", "Yellow", pt: "Amarelo", es: "Amarillo", zh: "黄色", tw: "黃色")].map(String::from).to_vec();
    if cur == ml::AUTO { return (v, Some(0)); }
    let at = INKS.iter().position(|c| *c == cur).map(|i| i + 1).unwrap_or_else(|| {
        v.push(format!("#{:02X}{:02X}{:02X}", cur & 255, cur >> 8 & 255, cur >> 16 & 255));
        v.len() - 1
    });
    (v, Some(at))
}

/// The number list a choice works on.
fn scale(id: u8) -> Option<(Field, &'static [u32], &'static str)> {
    Some(match id {
        124 => (Field::Text, &TEXTS, "%"),
        126 => (Field::Width, &WIDTHS, "px"),
        127 => (Field::Height, &TALLS, "%"),
        128 => (Field::Gap, &GAPS, "px"),
        _ => return None,
    })
}

pub(super) fn choices(id: u8) -> Option<(Vec<String>, Option<usize>)> {
    if let Some((f, vals, unit)) = scale(id) { return Some(numbers(vals, now(f), unit)); }
    let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    Some(match id {
        120 => numbers(&HEIGHTS, match read_opt(HEIGHT_FILE) { 0 => 28, v => v.clamp(20, 48) }, "px"),
        122 => {
            let all = t!("Все", "All", pt: "Todos", es: "Todos", zh: "全部", tw: "全部");
            (std::iter::once(all).chain(meter_names()).map(Into::into).collect(), Some(WHICH.get()))
        }
        123 => (words(&[t!("Только число", "Number only", pt: "Só o número", es: "Solo el número", zh: "仅数字", tw: "僅數字"), t!("Только график", "Graph only", pt: "Só o gráfico", es: "Solo el gráfico", zh: "仅图表", tw: "僅圖表"),
            t!("Число и график", "Number and graph", pt: "Número e gráfico", es: "Número y gráfico", zh: "数字和图表", tw: "數字和圖表")]), Some(now(Field::Show) as usize)),
        125 => (words(&[t!("Столбики", "Bars", pt: "Barras", es: "Barras", zh: "柱状", tw: "長條"), t!("Линия", "Line", pt: "Linha", es: "Línea", zh: "折线", tw: "折線"),
            t!("Линия с заливкой", "Filled line", pt: "Linha preenchida", es: "Línea rellena", zh: "面积", tw: "面積"), t!("Кольцо", "Ring", pt: "Anel", es: "Anillo", zh: "圆环", tw: "圓環"),
            t!("Один столбик", "One column", pt: "Uma coluna", es: "Una columna", zh: "单柱", tw: "單柱")]), Some(now(Field::Kind) as usize)),
        129 => inks(now(Field::Color)),
        130 => inks(now(Field::Ink)),
        134 => (words(&[t!("Карточка поиска", "Search card", pt: "Menu de pesquisa", es: "Tarjeta de búsqueda", zh: "搜索卡片", tw: "搜尋卡片"),
            t!("Поиск файлов Проводника WinRust", "Rust Explorer's file search", pt: "Pesquisa do explorador (Rust Explorer)", es: "Búsqueda del explorador (Rust Explorer)", zh: "Rust Explorer 的文件搜索", tw: "Rust Explorer 的檔案搜尋"),
            t!("Меню «Пуск»", "Start menu", pt: "Menu Iniciar", es: "Menú Inicio", zh: "开始菜单", tw: "開始功能表"), t!("Поиск Windows", "Windows' own search", pt: "Pesquisa do Windows", es: "Búsqueda de Windows", zh: "Windows 搜索", tw: "Windows 搜尋")]),
            Some(read_opt("topbar-search-with.txt").min(3) as usize)),
        _ => return None,
    })
}

pub(super) fn choose(id: u8, i: usize) -> bool {
    if let Some((f, vals, _)) = scale(id) {
        if let Some(&v) = vals.get(i) { set(f, v); }
        return true;
    }
    match id {
        120 => if let Some(&v) = HEIGHTS.get(i) { write_opt(HEIGHT_FILE, if v == 28 { 0 } else { v }, 0) },
        122 => WHICH.set(i.min(ml::METERS.len())),
        123 => set(Field::Show, i.min(2) as u32),
        125 => set(Field::Kind, i.min(4) as u32),
        129 | 130 => {
            let f = if id == 129 { Field::Color } else { Field::Ink };
            if i == 0 { set(f, ml::AUTO) } else if let Some(&c) = INKS.get(i - 1) { set(f, c) }
        }
        134 => write_opt("topbar-search-with.txt", i.min(3) as u32, 0),
        _ => return false,
    }
    true
}

/// 56, 57: any colour for the graph or the number; 58: the meters as they were at first.
pub(super) fn act(hwnd: HWND, id: u8) {
    let f = match id {
        56 => Field::Color,
        57 => Field::Ink,
        _ => return save(&Looks::default()),
    };
    let cur = now(f);
    if let Some(c) = sys::pick_color(hwnd, if cur == ml::AUTO { INKS[2] } else { cur }) { set(f, c & 0xFF_FFFF); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_off_the_list_are_still_shown() {
        assert_eq!(numbers(&GAPS, 10, "px").1, Some(4));
        let (l, at) = numbers(&WIDTHS, 32, "px");
        assert_eq!(l[at.unwrap()], "32 px");
        assert_eq!(inks(ml::AUTO).1, Some(0));
        assert_eq!(inks(INKS[8]), (inks(ml::AUTO).0, Some(9)));
        let (l, at) = inks(0x563412);
        assert_eq!(l[at.unwrap()], "#123456");
    }

    #[test]
    fn every_value_offered_is_one_the_bar_takes() {
        for id in [124, 126, 127, 128] {
            let (f, vals, _) = scale(id).unwrap();
            for &v in vals {
                let mut l = Looks::default();
                l.set(None, f, Some(v));
                assert_eq!(l.get(None, f), v, "{f:?} {v}");
            }
        }
        assert!(HEIGHTS.iter().all(|h| (20..=48).contains(h)));
        assert_eq!(meter_rows().iter().filter(|r| matches!(r, Row::Header(_))).count(), 1);
    }
}
