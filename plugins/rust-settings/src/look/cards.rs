//! The cards of the Personalization page: what stands on them and which rows each opens. The grid itself, its hit testing and
//! which card is open are shared with the Taskbar page (topbar_opts/cards.rs).

use super::*;
use topbar_opts::cards::TopbarView as V;
use rows::{hinted, toggle_row};

pub(crate) const VIEWS: [V; 6] = [V::Look, V::Desk, V::Start, V::WinTheme, V::Words, V::Backup];

pub(crate) fn subtitle() -> &'static str {
    t!("Цвета, стиль, рабочий стол, «Пуск», тема Windows, шрифт и язык.", "Colors, style, desktop, Start, the Windows theme, font and language.", pt: "Cores, estilo, área de trabalho, Iniciar, tema do Windows, fonte e idioma.", zh: "颜色、样式、桌面、开始菜单、Windows 主题、字体和语言。", es: "Colores, estilo, escritorio, Inicio, tema de Windows, fuente e idioma.", tw: "色彩、樣式、桌面、開始功能表、Windows 佈景主題、字型和語言。")
}

/// Glyph, colour, title and the line under it.
pub(crate) fn meta(v: V) -> (&'static str, u32, String, String) {
    let (glyph, colour, title, sub) = match v {
        V::Desk => ("\u{E8FC}", rgb(10, 132, 255),
            t!("Панель и рабочий стол", "Bar and desktop", pt: "Barra e área de trabalho", zh: "任务栏与桌面", es: "Barra y escritorio", tw: "工作列與桌面"),
            t!("Значки, фон «Аврора», терминал и что лежит на рабочем столе.", "Icons, the Aurora background, Terminal and what is on the desktop.", pt: "Ícones, fundo Aurora, Terminal e o que aparece na área de trabalho.", zh: "图标、极光背景、终端以及桌面上的内容。", es: "Iconos, fondo Aurora, Terminal y lo que hay en el escritorio.", tw: "圖示、極光背景、終端機以及桌面上的內容。")),
        V::Start => ("\u{E8FD}", rgb(48, 209, 88),
            t!("Меню «Пуск»", "Start menu", ja: "スタート メニュー", pt: "Menu Iniciar", zh: "开始菜单", es: "Menú Inicio", tw: "開始功能表"),
            t!("Список или сетка приложений, группы по буквам.", "Apps as a list or a grid, grouped by letter.", pt: "Aplicativos em lista ou grade, agrupados por letra.", zh: "以列表或网格显示应用，按字母分组。", es: "Aplicaciones en lista o cuadrícula, agrupadas por letra.", tw: "以清單或方格顯示應用程式，依字母分組。")),
        V::WinTheme => ("\u{E793}", rgb(88, 86, 214),
            t!("Тема Windows", "Windows theme", pt: "Tema do Windows", zh: "Windows 主题", es: "Tema de Windows", tw: "Windows 佈景主題"),
            t!("Светлая или тёмная, прозрачность и цвет заголовков.", "Light or dark, transparency and title bar color.", pt: "Claro ou escuro, transparência e cor dos títulos.", zh: "浅色或深色、透明效果和标题栏颜色。", es: "Claro u oscuro, transparencia y color de los títulos.", tw: "淺色或深色、透明效果與標題列色彩。")),
        V::Words => ("\u{E8D2}", rgb(255, 159, 10),
            t!("Шрифт и язык", "Font and language", pt: "Fonte e idioma", zh: "字体与语言", es: "Fuente e idioma", tw: "字型與語言"),
            t!("Для окон WinRust; Windows не меняется.", "For the windows of WinRust; Windows itself stays as it is.", pt: "Só nas janelas do WinRust; o Windows não muda.", zh: "仅用于 WinRust 窗口，不会更改 Windows。", es: "Solo en las ventanas de WinRust; Windows no cambia.", tw: "僅用於 WinRust 視窗，不會變更 Windows。")),
        V::Backup => ("\u{E74E}", rgb(255, 69, 58), backup::title(),
            t!("Все настройки WinRust в одном файле.", "All WinRust settings in one file.", pt: "Tudo o que você ajustou no WinRust em um só arquivo.", zh: "WinRust 的所有设置都在一个文件里。", es: "Todos los ajustes de WinRust en un solo archivo.", tw: "WinRust 的所有設定都在一個檔案裡。")),
        _ => ("\u{E790}", rgb(191, 90, 242),
            t!("Стиль и цвета", "Style and colors", pt: "Estilo e cores", zh: "样式与颜色", es: "Estilo y colores", tw: "樣式與色彩"),
            t!("Тема и стиль WinRust, прозрачность, свои цвета.", "The WinRust theme and style, transparency, your own colors.", pt: "Tema e estilo do WinRust, transparência e suas cores.", zh: "WinRust 主题与样式、透明度和自定义颜色。", es: "Tema y estilo de WinRust, transparencia y tus colores.", tw: "WinRust 佈景主題與樣式、透明度與自訂色彩。")),
    };
    (glyph, colour, title.into(), sub.into())
}

pub(crate) fn rows_for(v: V) -> Vec<Row> {
    match v {
        V::Look => appearance_rows().into_iter().chain(colors::rows()).collect(),
        V::Desk => desk_rows(),
        V::Start => startmenu_rows::rows(),
        V::WinTheme => windows_rows(),
        V::Words => word_rows(),
        V::Backup => backup::rows(),
        _ => vec![],
    }
}

fn head(s: &str) -> Row { Row::Header(s.into()) }

fn desk_rows() -> Vec<Row> {
    let mut rows = vec![head(t!("Панель и рабочий стол WinRust", "WinRust bar & desktop", ar: "شريط وسطح مكتب WinRust", ja: "WinRust バーとデスクトップ", pt: "Barra e área de trabalho do WinRust", zh: "WinRust 任务栏与桌面", cs: "Lišta a plocha WinRust", es: "Barra y escritorio de WinRust", de: "WinRust-Leiste & Desktop", fr: "Barre et bureau WinRust", tr: "WinRust çubuğu ve masaüstü", tw: "WinRust 工作列與桌面", ko: "WinRust 표시줄 및 바탕 화면", uk: "Панель і робочий стіл WinRust", pl: "Pasek i pulpit WinRust"))];
    rows.extend(personal_rows());
    rows.push(topbar_opts::tiler::row());
    rows.push(hinted(Row::Switch(t!("Кнопка «Мини» (Ctrl+M)", "Show Mini button (Ctrl+M)", ar: "إظهار زر العرض المصغّر (Ctrl+M)", ja: "ミニボタンを表示 (Ctrl+M)", pt: "Mostrar botão Mini (Ctrl+M)", zh: "显示迷你按钮 (Ctrl+M)", cs: "Zobrazit tlačítko Mini (Ctrl+M)", es: "Mostrar botón Mini (Ctrl+M)", de: "Mini-Schaltfläche anzeigen (Strg+M)", fr: "Afficher le bouton Mini (Ctrl+M)", tr: "Mini düğmesini göster (Ctrl+M)", tw: "顯示迷你按鈕 (Ctrl+M)", ko: "미니 버튼 표시 (Ctrl+M)", uk: "Кнопка «Міні» (Ctrl+M)", pl: "Pokazuj przycisk Mini (Ctrl+M)").into(), || Some(crate::mini::button_visible()), Op::MiniButton),
                    t!("Показывает кнопку компактного окна настроек в заголовке", "Shows the compact Mini window toggle in the title bar", ar: "يعرض زر التبديل إلى النافذة المصغرة في شريط العنوان", ja: "タイトルバーにコンパクトなミニウィンドウ切替ボタンを表示します", pt: "Mostra o botão da janela compacta Mini na barra de título", zh: "在标题栏显示紧凑迷你窗口切换按钮", es: "Muestra el botón de la ventana compacta Mini en la barra de título", de: "Zeigt die Schaltfläche für das kompakte Mini-Fenster in der Titelleiste", fr: "Affiche le bouton de fenêtre compacte Mini dans la barre de titre", tr: "Başlık çubuğunda kompakt Mini pencere düğmesini gösterir", tw: "在標題列顯示精簡迷你視窗切換按鈕", ko: "제목 표시줄에 컴팩트 미니 창 전환 버튼을 표시합니다", uk: "Показує кнопку компактного вікна налаштувань у заголовку", pl: "Pokazuje przycisk kompaktowego okna Mini na pasku tytułu")));
    crate::deskicon_rows::append(&mut rows); // desktop icons controlled by Windows' desktop icon settings
    rows
}

fn windows_rows() -> Vec<Row> {
    vec![
        head(t!("Тема Windows", "Windows theme", ar: "سمة Windows", ja: "Windows テーマ", pt: "Tema do Windows", zh: "Windows 主题", cs: "Motiv Windows", es: "Tema de Windows", de: "Windows-Design", fr: "Thème Windows", tr: "Windows teması", tw: "Windows 佈景主題", ko: "Windows 테마", uk: "Тема Windows", pl: "Motyw Windows")),
        hinted(toggle_row(t!("Тёмная тема для приложений", "Dark theme for apps", ar: "السمة الداكنة للتطبيقات", ja: "アプリのダーク テーマ", pt: "Tema escuro para apps", zh: "应用深色主题", es: "Tema oscuro para las aplicaciones", de: "Dunkles Design für Apps", fr: "Thème sombre pour les applications", tr: "Uygulamalar için koyu tema", tw: "應用程式深色主題", ko: "앱에 어두운 테마 사용", uk: "Темна тема для програм", pl: "Ciemny motyw aplikacji"), PERSONALIZE, "AppsUseLightTheme", 0, 1),
                    t!("Меняет светлую и тёмную тему в окнах приложений и Проводнике", "Switches light or dark mode inside app windows and File Explorer", ar: "يبدّل بين الوضع الفاتح والداكن داخل نوافذ التطبيقات ومستكشف الملفات", ja: "アプリウィンドウとエクスプローラーのライト・ダーク表示を切り替えます", pt: "Alterna o modo claro ou escuro nas janelas de apps e no Explorador", zh: "切换应用窗口和文件资源管理器的浅色或深色模式", es: "Cambia entre modo claro y oscuro en ventanas de apps y el Explorador", de: "Wechselt hellen oder dunklen Modus in App-Fenstern und im Explorer", fr: "Bascule entre mode clair et sombre dans les fenêtres d’apps et l’Explorateur", tr: "Uygulama pencerelerinde ve Dosya Gezgini'nde açık veya koyu modu değiştirir", tw: "切換應用程式視窗與檔案總管的淺色或深色模式", ko: "앱 창과 파일 탐색기의 밝은 모드 또는 어두운 모드를 전환합니다", uk: "Перемикає світлу або темну тему у вікнах програм і Провіднику", pl: "Przełącza jasny lub ciemny motyw w oknach aplikacji i Eksploratorze")),
        hinted(toggle_row(t!("Тёмная тема для системы", "Dark theme for the system", ar: "السمة الداكنة للنظام", ja: "システムのダーク テーマ", pt: "Tema escuro para o sistema", zh: "系统深色主题", es: "Tema oscuro para el sistema", de: "Dunkles Design für das System", fr: "Thème sombre pour le système", tr: "Sistem için koyu tema", tw: "系統深色主題", ko: "시스템에 어두운 테마 사용", uk: "Темна тема для системи", pl: "Ciemny motyw systemu"), PERSONALIZE, "SystemUsesLightTheme", 0, 1),
                    t!("Меняет тему панели задач, меню «Пуск» и системных панелей Windows", "Switches light or dark mode for the taskbar, Start menu, and Windows shell", ar: "يبدّل الوضع الفاتح أو الداكن لشريط المهام وقائمة ابدأ وواجهة Windows", ja: "タスクバー、スタートメニュー、Windows シェルの表示を切り替えます", pt: "Alterna o modo claro ou escuro na barra de tarefas, menu Iniciar e shell", zh: "切换任务栏、开始菜单和 Windows 外壳的浅色或深色模式", es: "Cambia el modo claro u oscuro en la barra de tareas, Inicio y shell de Windows", de: "Wechselt hellen oder dunklen Modus für Taskleiste, Startmenü und Shell", fr: "Bascule le mode clair ou sombre pour la barre des tâches, Démarrer et le shell", tr: "Görev çubuğu, Başlat menüsü ve Windows kabuğu için açık veya koyu modu değiştirir", tw: "切換工作列、開始功能表與 Windows 介面外殼的淺色或深色模式", ko: "작업 표시줄, 시작 메뉴 및 Windows 셸의 밝은/어두운 모드를 전환합니다", uk: "Перемикає тему панелі завдань, меню «Пуск» та оболонки Windows", pl: "Przełącza motyw paska zadań, menu Start i powłoki Windows")),
        hinted(toggle_row(t!("Эффекты прозрачности", "Transparency effects", ar: "تأثيرات الشفافية", ja: "透明効果", pt: "Efeitos de transparência", zh: "透明效果", es: "Efectos de transparencia", de: "Transparenzeffekte", fr: "Effets de transparence", tr: "Saydamlık efektleri", tw: "透明效果", ko: "투명 효과", uk: "Ефекти прозорості", pl: "Efekty przezroczystości"), PERSONALIZE, "EnableTransparency", 1, 1),
                    t!("Полупрозрачный размытый фон (Mica и Acrylic) для окон и панелей", "Translucent blur (Mica and Acrylic) behind windows, menus, and panels", ar: "تمويه شبه شفاف (Mica وAcrylic) خلف النوافذ والقوائم واللوحات", ja: "ウィンドウやメニュー、パネルの背後に半透明のぼかし効果 (Mica/Acrylic) を適用します", pt: "Desfoque translúcido (Mica e Acrylic) atrás de janelas, menus e painéis", zh: "在窗口、菜单和面板后启用半透明模糊效果（Mica 和 Acrylic）", es: "Desenfoque translúcido (Mica y Acrylic) detrás de ventanas, menús y paneles", de: "Durchscheinende Unschärfe (Mica und Acrylic) hinter Fenstern, Menüs und Leisten", fr: "Flou translucide (Mica et Acrylic) derrière les fenêtres, menus et panneaux", tr: "Pencereler, menüler ve paneller arkasında yarı saydam bulanıklık (Mica ve Acrylic)", tw: "在視窗、功能表與面板後方啟用半透明模糊效果（Mica 與 Acrylic）", ko: "창, 메뉴, 패널 뒤에 반투명 흐림 효과(Mica 및 Acrylic)를 적용합니다", uk: "Напівпрозоре розмиття (Mica та Acrylic) для вікон, меню та панелей", pl: "Półprzezroczyste rozmycie (Mica i Acrylic) za oknami, menu i panelami")),
        hinted(toggle_row(t!("Акцентный цвет на заголовках окон", "Accent color on title bars", ar: "لون التمييز على أشرطة العناوين", ja: "タイトル バーにアクセント カラーを表示", pt: "Cor de destaque nas barras de título", zh: "标题栏上的强调色", es: "Color de énfasis en las barras de título", de: "Akzentfarbe auf Titelleisten", fr: "Couleur d’accentuation des barres de titre", tr: "Başlık çubuklarında vurgu rengi", tw: "標題列上的輔色", uk: "Колір акценту на заголовках вікон", pl: "Kolor akcentu na paskach tytułu"), r"Software\Microsoft\Windows\DWM", "ColorPrevalence", 1, 0),
                    t!("Окрашивает заголовки активных окон и рамки в акцентный цвет Windows", "Tints active window title bars and borders with your Windows accent color", ar: "يلوّن أشرطة عناوين النوافذ النشطة وحدودها بلون تمييز Windows", ja: "アクティブなウィンドウのタイトルバーと枠にアクセントカラーを適用します", pt: "Aplica a cor de destaque do Windows nas barras de título e bordas ativas", zh: "使用 Windows 强调色为活动窗口的标题栏和边框着色", es: "Tiñe las barras de título y bordes de las ventanas activas con tu color de énfasis", de: "Färbt Titelleisten und Rahmen aktiver Fenster in deiner Windows-Akzentfarbe", fr: "Colore les barres de titre et bordures des fenêtres actives avec la couleur d’accentuation", tr: "Etkin pencere başlık çubuklarını ve kenarlıklarını Windows vurgu rengiyle boyar", tw: "使用 Windows 輔色為使用中視窗的標題列與框線著色", ko: "활성 창의 제목 표시줄과 테두리에 Windows 강조 색을 적용합니다", uk: "Забарвлює заголовки активних вікон і рамки в акцентний колір Windows", pl: "Barwi paski tytułu i obramowania aktywnych okien kolorem akcentu Windows")),
    ]
}

fn word_rows() -> Vec<Row> {
    vec![
        head(t!("Шрифт интерфейса", "Interface font", ar: "خط الواجهة", ja: "インターフェース フォント", pt: "Fonte da interface", zh: "界面字体", cs: "Písmo rozhraní", es: "Fuente de la interfaz", de: "Schriftart der Oberfläche", fr: "Police de l’interface", tr: "Arayüz yazı tipi", tw: "介面字型", ko: "인터페이스 글꼴", uk: "Шрифт інтерфейсу", pl: "Czcionka interfejsu")),
        Row::Item(t!("Шрифт интерфейса…", "UI font…", ar: "خط واجهة المستخدم…", ja: "UI フォント…", pt: "Fonte da interface…", zh: "界面字体…", es: "Fuente de la interfaz…", de: "UI-Schriftart …", fr: "Police de l’interface…", tr: "Arayüz yazı tipi…", tw: "介面字型…", ko: "UI 글꼴…", uk: "Шрифт інтерфейсу…", pl: "Czcionka interfejsu…").into(), winrust_common::style::ui_face().to_string(), Cmd::UiFont),
        Row::Item(t!("Сбросить шрифт интерфейса", "Reset UI font", ar: "إعادة تعيين خط واجهة المستخدم", ja: "UI フォントをリセット", pt: "Redefinir fonte da interface", zh: "重置界面字体", es: "Restablecer fuente de la interfaz", de: "UI-Schriftart zurücksetzen", fr: "Réinitialiser la police de l’interface", tr: "Arayüz yazı tipini sıfırla", tw: "重設介面字型", ko: "UI 글꼴 재설정", uk: "Скинути шрифт інтерфейсу", pl: "Przywróć czcionkę interfejsu").into(), t!("По умолчанию", "Default", ar: "افتراضي", ja: "既定", pt: "Padrão", zh: "默认", cs: "Výchozí", es: "Predeterminado", de: "Standard", fr: "Par défaut", tr: "Varsayılan", tw: "預設", ko: "기본값", uk: "За замовчуванням", pl: "Domyślne").into(), Cmd::ResetUiFont),
        head(t!("Язык", "Language", ar: "اللغة", ja: "言語", pt: "Idioma", zh: "语言", es: "Idioma", de: "Sprache", fr: "Langue", tr: "Dil", tw: "語言", ko: "언어", uk: "Мова", pl: "Język")),
        Row::Cycle(t!("Язык интерфейса", "Interface language", ar: "لغة الواجهة", ja: "表示言語", pt: "Idioma da interface", zh: "界面语言", es: "Idioma de la interfaz", de: "Sprache der Oberfläche", fr: "Langue de l’interface", tr: "Arayüz dili", tw: "介面語言", ko: "인터페이스 언어", uk: "Мова інтерфейсу", pl: "Język interfejsu").into(), lang_text, Op::UiLang),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personalization_sections_have_headers_in_order_and_keep_every_row() {
        let rows: Vec<Row> = [V::Look, V::Desk, V::Start, V::WinTheme, V::Words].into_iter().flat_map(rows_for).collect();
        assert!(matches!(rows.first(), Some(Row::Header(_))));
        let headers: Vec<usize> = rows.iter().enumerate().filter_map(|(i, r)| matches!(r, Row::Header(_)).then_some(i)).collect();
        assert_eq!(headers.len(), 8);
        assert!(headers.windows(2).all(|w| w[1] > w[0] + 1), "every section must have at least one row");
        let pos = |pred: fn(&Row) -> bool| rows.iter().position(pred).expect("missing expected row");
        let order = [
            pos(|r| matches!(r, Row::Cycle(_, _, Op::Gallery))),
            pos(|r| matches!(r, Row::Swatches(0) | Row::Info(..))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Switch(_, _, Op::Aurora)))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Switch(_, _, Op::Terminal)))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Cycle(_, _, Op::Look(7))))),
            pos(|r| matches!(r, Row::Cycle(_, _, Op::Look(10)))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Cycle(_, _, Op::Look(8))))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Cycle(_, _, Op::Look(9))))),
            pos(|r| matches!(r, Row::Switch(_, _, Op::BarFlag(_)))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Switch(_, _, Op::MiniButton)))),
            pos(|r| matches!(r, Row::Item(_, _, Cmd::ThemesPage))),
            pos(|r| matches!(r, Row::Switch(_, _, Op::StartList))),
            pos(|r| matches!(r, Row::Switch(_, _, Op::StartGroups))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Toggle { name: "AppsUseLightTheme", .. }))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Toggle { name: "SystemUsesLightTheme", .. }))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Toggle { name: "EnableTransparency", .. }))),
            pos(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Toggle { name: "ColorPrevalence", .. }))),
            pos(|r| matches!(r, Row::Item(_, _, Cmd::UiFont))),
            pos(|r| matches!(r, Row::Item(_, _, Cmd::ResetUiFont))),
            pos(|r| matches!(r, Row::Cycle(_, _, Op::UiLang))),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "rows out of expected order: {order:?}");
    }

    #[test]
    fn every_card_says_what_it_is_and_opens_its_own_rows() {
        for v in VIEWS {
            let (glyph, _, title, sub) = meta(v);
            assert!(!glyph.is_empty() && !title.is_empty() && !sub.is_empty());
            assert!(matches!(rows_for(v).first(), Some(Row::Header(_))), "{title}");
        }
        assert!(rows_for(V::Home).is_empty());
    }
}
