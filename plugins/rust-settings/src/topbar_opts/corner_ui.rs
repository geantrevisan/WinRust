//! The "Corner by the clock" page: what stands there and in which order. The bar lets the user drag the same items.

use super::{appdata_dir, read_opt, reload_topbar};
use super::sections::{ch, sw, sw_h};
use crate::*;
use winrust_common::corner;

/// The order of the groups (0) or of the symbols in the system group (1).
fn orders() -> [Vec<usize>; 2] {
    let text = appdata_dir().and_then(|d| std::fs::read_to_string(d.join(corner::FILE)).ok()).unwrap_or_default();
    [corner::parse(&text, &corner::GROUPS), corner::parse(&text, &corner::SYMBOLS)]
}

pub(super) fn groups() -> Vec<usize> {
    let [groups, _] = orders();
    groups
}

/// `order` with the item in `slot` one place on, or one place back.
fn shifted(mut order: Vec<usize>, slot: usize, forward: bool) -> Vec<usize> {
    let to = if forward { slot + 1 } else { slot.wrapping_sub(1) };
    if slot < order.len() && to < order.len() { order.swap(slot, to); }
    order
}

pub(super) fn reset() {
    if let Some(d) = appdata_dir() { let _ = std::fs::remove_file(d.join(corner::FILE)); }
    super::write_opt("topbar-power-order.txt", 0, 0);
}

pub(super) fn rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    let mut v = vec![
        head(t!("Порядок групп", "Order of the groups", pt: "Ordem dos grupos", es: "Orden de los grupos", zh: "分组顺序", tw: "群組順序")),
        Row::CornerOrder(0),
        head(t!("Порядок внутри системной группы", "Order inside the system group", pt: "Ordem dentro do grupo do sistema", es: "Orden dentro del grupo del sistema", zh: "系统组内的顺序", tw: "系統群組內的順序")),
        Row::CornerOrder(1),
        head(t!("Кнопки питания", "Power buttons", pt: "Botões de energia", es: "Botones de energía", zh: "电源按钮", tw: "電源按鈕")),
        Row::PowerOrder,
    ];
    v.extend(power_rows());
    v.push(head(t!("Что показывать", "What to show", pt: "O que mostrar", es: "Qué mostrar", zh: "显示内容", tw: "顯示內容")));
    v.extend(symbol_rows());
    v.extend(widget_rows());
    v.extend([
        head(t!("По умолчанию", "Defaults", pt: "Padrões", es: "Valores predeterminados", zh: "默认设置", tw: "預設值", ar: "الافتراضيات", uk: "За замовчуванням", fr: "Valeurs par défaut", de: "Standardwerte", tr: "Varsayılanlar", pl: "Domyślne")),
        Row::Hint(Box::new(Row::Item(t!("Вернуть обычный порядок", "Back to the usual order", pt: "Voltar à ordem padrão", es: "Volver al orden habitual", zh: "恢复默认顺序", tw: "恢復預設順序").into(), String::new(), Cmd::BarAction(7))),
            t!("На самой панели: удерживайте элемент и перетащите", "On the bar itself: hold an item and drag it", pt: "Na própria barra: segure um item e arraste", es: "En la propia barra: mantén pulsado un elemento y arrástralo", zh: "也可在任务栏上按住项目并拖动", tw: "也可在工作列上按住項目並拖曳").into()),
    ]);
    v
}

fn power_rows() -> Vec<Row> {
    vec![
        sw::<67>(t!("Кнопки перезагрузки и выключения", "Show power buttons", ar: "إظهار أزرار الطاقة", ja: "再起動とシャットダウンのボタン", pt: "Mostrar botões de energia", zh: "显示重启和关机按钮", es: "Mostrar botones de energía", tw: "顯示電源按鈕", uk: "Кнопки перезавантаження та вимкнення", fr: "Afficher les boutons d’alimentation", de: "Ein/Aus-Schaltflächen anzeigen", tr: "Güç düğmelerini göster", pl: "Pokaż przyciski zasilania")),
        sw::<98>(t!("Кнопка гибернации на панели", "Hibernate button on the bar", ar: "زر الإسبات على الشريط", ja: "バーの休止状態ボタン", pt: "Botão Hibernar na barra", zh: "任务栏上的休眠按钮", cs: "Tlačítko hibernace na liště", es: "Botón Hibernar en la barra", de: "Ruhezustand-Schaltfläche in der Leiste", fr: "Bouton Veille prolongée sur la barre", tr: "Çubukta hazırda beklet düğmesi", tw: "工作列上的休眠按鈕", ko: "작업 표시줄의 최대 절전 모드 버튼", uk: "Кнопка гібернації на панелі", pl: "Przycisk hibernacji na pasku")),
        sw_h::<87>(t!("Подтверждать действия питания", "Confirm power actions", ja: "電源操作を確認する", pt: "Confirmar ações de energia", zh: "确认电源操作", cs: "Potvrzovat akce napájení", es: "Confirmar acciones de energía", de: "Energieaktionen bestätigen", fr: "Confirmer les actions d’alimentation", tr: "Güç işlemlerini onayla", tw: "確認電源操作", ko: "전원 작업 확인", uk: "Підтверджувати дії живлення", pl: "Potwierdzaj działania zasilania"),
            t!("Спрашивать перед выключением, перезагрузкой, сном и гибернацией", "Ask before shut down, restart, sleep, and hibernate", ja: "シャットダウン、再起動、スリープ、休止状態の前に確認します", pt: "Perguntar antes de desligar, reiniciar, suspender e hibernar", zh: "在关机、重启、睡眠和休眠前询问", cs: "Ptát se před vypnutím, restartem, uspáním a hibernací", es: "Preguntar antes de apagar, reiniciar, suspender e hibernar", de: "Vor Herunterfahren, Neustart, Energiesparen und Ruhezustand fragen", fr: "Demander avant d’arrêter, redémarrer, mettre en veille ou en veille prolongée", tr: "Kapatma, yeniden başlatma, uyku ve hazırda bekletme öncesinde sor", tw: "在關機、重新啟動、睡眠和休眠前詢問", ko: "종료, 다시 시작, 절전 및 최대 절전 모드 전에 확인", uk: "Запитувати перед вимкненням, перезавантаженням, сном і гібернацією", pl: "Pytaj przed zamknięciem, ponownym uruchomieniem, uśpieniem i hibernacją")),
    ]
}

fn symbol_rows() -> Vec<Row> {
    let mut v = vec![
        super::monitor_ui::icons_row(),
        sw::<59>(t!("Часы", "Clock", pt: "Relógio", es: "Reloj", zh: "时钟", tw: "時鐘")),
        sw::<21>(t!("Сенсорная клавиатура", "Touch keyboard", ar: "لوحة مفاتيح اللمس", ja: "タッチ キーボード", pt: "Teclado virtual", zh: "触摸键盘", es: "Teclado táctil", tw: "觸控式鍵盤", uk: "Сенсорна клавіатура", fr: "Clavier tactile", de: "Touchtastatur", tr: "Dokunmatik klavye", pl: "Klawiatura dotykowa")),
        sw::<22>(t!("Раскладка клавиатуры (РУС, ENG…)", "Keyboard layout label (ENG, DEU…)", ar: "تسمية تخطيط لوحة المفاتيح (ENG، DEU…)", ja: "キーボード レイアウトの表示 (ENG、DEU…)", pt: "Indicador do layout do teclado (POR, ENG…)", zh: "键盘布局标识（中、ENG…）", es: "Indicador de distribución del teclado (ESP, ENG…)", tw: "鍵盤配置標示 (中、ENG…)", uk: "Розкладка клавіатури (УКР, ENG…)", fr: "Indicateur de disposition du clavier (FRA, ENG…)", de: "Tastaturlayout-Anzeige (DEU, ENG…)", tr: "Klavye düzeni göstergesi (TUR, ENG…)", pl: "Etykieta układu klawiatury (POL, ENG…)")),
    ];
    let both_off = read_opt("topbar-no-network.txt") != 0 && read_opt("topbar-no-sound.txt") != 0;
    let qhint = if both_off {
        t!("Оба скрыты: «Быстрые параметры» в ПКМ-меню и по Win+A", "Both hidden: Quick settings stays in bar menu or Win+A", ar: "كلاهما مخفي: تبقى الإعدادات السريعة في قائمة الشريط أو عبر Win+A", zh: "两者皆隐藏：快速设置仍在右键菜单或 Win+A", tw: "兩者皆隱藏：快速設定仍在右鍵選單或 Win+A", es: "Ambos ocultos: Configuración rápida sigue en el menú o Win+A", ja: "両方非表示: クイック設定は右クリックまたは Win+A", pt: "Ambos ocultos: Configurações rápidas seguem no menu ou Win+A", uk: "Обидва приховані: «Швидкі параметри» в меню ПКМ або Win+A", fr: "Les deux masquées : les paramètres rapides restent dans le menu de la barre ou avec Win+A", de: "Beide ausgeblendet: Schnelleinstellungen bleiben im Leistenmenü oder über Win+A", tr: "İkisi de gizli: Hızlı ayarlar çubuk menüsünde veya Win+A ile kalır", pl: "Oba ukryte: Szybkie ustawienia pozostają w menu paska i pod Win+A")
    } else {
        t!("Другой значок тоже открывает «Быстрые параметры» (Win+A)", "The other icon still opens Quick settings (Win+A)", ar: "ما تزال الأيقونة الأخرى تفتح الإعدادات السريعة (Win+A)", zh: "另一个图标仍可打开快速设置 (Win+A)", tw: "另一個圖示仍可開啟快速設定 (Win+A)", es: "El otro icono sigue abriendo Configuración rápida (Win+A)", ja: "もう一方のアイコンからもクイック設定を開けます", pt: "O outro ícone ainda abre Configurações rápidas (Win+A)", uk: "Інший значок теж відкриває «Швидкі параметри» (Win+A)", fr: "L’autre icône ouvre toujours les paramètres rapides (Win+A)", de: "Das andere Symbol öffnet weiterhin die Schnelleinstellungen (Win+A)", tr: "Diğer simge Hızlı ayarları açmaya devam eder (Win+A)", pl: "Druga ikona nadal otwiera Szybkie ustawienia (Win+A)")
    };
    v.extend([
        sw_h::<23>(t!("Значок сети", "Network icon", ar: "أيقونة الشبكة", ja: "ネットワーク アイコン", pt: "Ícone de rede", zh: "网络图标", es: "Icono de red", tw: "網路圖示", uk: "Значок мережі", fr: "Icône réseau", de: "Netzwerksymbol", tr: "Ağ simgesi", pl: "Ikona sieci"), qhint),
        sw_h::<58>(t!("Значок звука", "Sound icon", ar: "أيقونة الصوت", ja: "音量アイコン", pt: "Ícone de som", zh: "声音图标", es: "Icono de sonido", tw: "音效圖示", uk: "Значок звуку", fr: "Icône du son", de: "Lautsprechersymbol", tr: "Ses simgesi", pl: "Ikona dźwięku"), qhint),
        sw::<106>(t!("Проценты заряда батареи", "Battery percentage", ar: "نسبة شحن البطارية", ja: "バッテリー残量のパーセント", pt: "Porcentagem da bateria", zh: "电池百分比", cs: "Procento baterie", es: "Porcentaje de batería", de: "Akkuladestand in Prozent", fr: "Pourcentage de batterie", tr: "Pil yüzdesi", tw: "電池百分比", ko: "배터리 잔량 백분율", uk: "Відсотки заряду батареї", pl: "Procent naładowania baterii")),
        sw_h::<79>(t!("Заряд подключённых устройств", "Connected device batteries", ar: "بطارية الأجهزة المتصلة", ja: "接続デバイスのバッテリー", pt: "Bateria de dispositivos conectados", zh: "已连接设备电量", es: "Batería de dispositivos conectados", de: "Akku verbundener Geräte", fr: "Batterie des appareils connectés", tr: "Bağlı cihaz pilleri", tw: "已連線裝置電量", ko: "연결된 장치 배터리", uk: "Заряд підключених пристроїв", pl: "Baterie podłączonych urządzeń"),
            t!("Мыши, наушники, клавиатуры, геймпады Bluetooth", "Bluetooth mice, headphones, keyboards, controllers", ar: "فأرات وسماعات ولوحات مفاتيح ووحدات تحكم Bluetooth", ja: "Bluetooth マウス、ヘッドホン、キーボード、コントローラー", pt: "Mouses, fones, teclados e controles Bluetooth", zh: "蓝牙鼠标、耳机、键盘、手柄等", es: "Ratones, auriculares, teclados y mandos Bluetooth", de: "Bluetooth-Mäuse, Kopfhörer, Tastaturen, Controller", fr: "Souris, casques, claviers et manettes Bluetooth", tr: "Bluetooth fare, kulaklık, klavye ve kumandalar", tw: "藍牙滑鼠、耳機、鍵盤、手把等", ko: "Bluetooth 마우스, 헤드폰, 키보드, 컨트롤러", uk: "Миші, навушники, клавіатури, геймпади Bluetooth", pl: "Myszy, słuchawki, klawiatury i kontrolery Bluetooth")),
        sw_h::<88>(t!("Отдельные всплывающие панели звука и сети (Windows 10)", "Separate volume & network flyouts (Windows 10)", ja: "音量とネットワークのフライアウトを分離 (Windows 10)", pt: "Painéis separados de volume e rede (Windows 10)", zh: "分离音量和网络弹出面板（Windows 10 风格）", cs: "Oddělené panely hlasitosti a sítě (Windows 10)", es: "Paneles separados de volumen y red (Windows 10)", de: "Getrennte Lautstärke- und Netzwerk-Flyouts (Windows 10)", fr: "Panneaux séparés pour le volume et le réseau (Windows 10)", tr: "Ayrı ses ve ağ açılır panelleri (Windows 10)", tw: "分離音量與網路快顯面板（Windows 10 風格）", ko: "볼륨 및 네트워크 플라이아웃 분리 (Windows 10)", uk: "Окремі спливні панелі звуку та мережі (Windows 10)", pl: "Osobne panele głośności i sieci (Windows 10)"),
            t!("Звук открывает компактный ползунок, сеть — Wi-Fi, батарея и Win+A — Быстрые параметры", "Volume opens a compact slider, network opens Wi-Fi, battery & Win+A open Quick settings", ja: "音量はコンパクトなスライダー、ネットワークは Wi-Fi、バッテリーと Win+A はクイック設定を開きます", pt: "Volume abre controle compacto, rede abre Wi-Fi, bateria e Win+A abrem Configurações rápidas", zh: "音量打开精简滑块，网络打开 Wi-Fi，电池与 Win+A 打开快速设置", cs: "Hlasitost otevře kompaktní posuvník, síť Wi-Fi, baterie a Win+A Rychlé nastavení", es: "Volumen abre un control compacto, red abre Wi-Fi, batería y Win+A abren Configuración rápida", de: "Ton öffnet kompakten Regler, Netzwerk öffnet WLAN, Akku & Win+A öffnen Schnelleinstellungen", fr: "Le son ouvre un curseur compact, le réseau ouvre le Wi-Fi, la batterie et Win+A ouvrent les Paramètres rapides", tr: "Ses kompakt kaydırıcıyı, ağ Wi-Fi'yi, pil ve Win+A Hızlı ayarları açar", tw: "音量開啟精簡滑桿，網路開啟 Wi-Fi，電池與 Win+A 開啟快速設定", ko: "볼륨은 간단한 슬라이더, 네트워크는 Wi-Fi, 배터리와 Win+A는 빠른 설정을 엽니다", uk: "Звук відкриває компактний повзунок, мережа — Wi-Fi, батарея та Win+A — Швидкі параметри", pl: "Głośność otwiera mały suwak, sieć otwiera Wi-Fi, a bateria i Win+A – Szybkie ustawienia")),
    ]);
    v.extend([
        sw::<62>(t!("Все значки трея на панели", "Every tray icon on the bar", ar: "كل أيقونات منطقة الإعلام على الشريط", ja: "すべてのトレイ アイコンを表示", pt: "Todos os ícones da bandeja na barra", zh: "在任务栏显示所有托盘图标", es: "Todos los iconos de la bandeja en la barra", tw: "在工作列顯示所有系統匣圖示", uk: "Усі значки трею на панелі", fr: "Toutes les icônes de notification sur la barre", de: "Alle Infobereichsymbole in der Leiste", tr: "Tüm sistem tepsisi simgeleri çubukta", pl: "Wszystkie ikony zasobnika na pasku")),
        Row::Hint(Box::new(Row::Item(t!("Скрытые значки трея", "Hidden tray icons", ar: "أيقونات منطقة الإعلام المخفية", ja: "非表示のトレイアイコン", pt: "Ícones ocultos da bandeja", zh: "隐藏的托盘图标", es: "Iconos ocultos de la bandeja", tw: "隱藏的通知列圖示", uk: "Приховані значки трея", fr: "Icônes de notification masquées", de: "Ausgeblendete Infobereichsymbole", tr: "Gizli sistem tepsisi simgeleri", pl: "Ukryte ikony zasobnika").into(), String::new(), Cmd::BarAction(3))),
            t!("По одному имени exe или GUID на строку (topbar-hide-tray-icons.txt)", "One exe name or GUID per line (topbar-hide-tray-icons.txt)", ar: "اسم exe واحد أو GUID في كل سطر (topbar-hide-tray-icons.txt)", zh: "每行一个 exe 名或 GUID（topbar-hide-tray-icons.txt）", tw: "每行一個 exe 名稱或 GUID（topbar-hide-tray-icons.txt）", es: "Un exe o GUID por línea (topbar-hide-tray-icons.txt)", ja: "1行ごとに exe 名または GUID", pt: "Um nome exe ou GUID por linha", uk: "По одному імені exe або GUID на рядок", fr: "Un nom d’exe ou un GUID par ligne (topbar-hide-tray-icons.txt)", de: "Ein EXE-Name oder eine GUID pro Zeile (topbar-hide-tray-icons.txt)", tr: "Her satıra bir exe adı veya GUID (topbar-hide-tray-icons.txt)", pl: "Jedna nazwa exe lub GUID w wierszu (topbar-hide-tray-icons.txt)").into()),
    ]);
    v
}

fn widget_rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    vec![
        head(t!("Показатели производительности", "Performance widgets", ar: "أدوات الأداء", zh: "性能小组件", tw: "效能小工具", es: "Widgets de rendimiento", ja: "パフォーマンス ウィジェット", pt: "Widgets de desempenho", uk: "Показники продуктивності", fr: "Widgets de performances", de: "Leistungs-Widgets", tr: "Performans öğeleri", pl: "Widżety wydajności")),
        ch::<13>(t!("Загрузка процессора", "Processor load", ar: "حِمل المعالج", ja: "CPU 使用率", pt: "Uso do processador", zh: "处理器占用", es: "Carga del procesador", tw: "處理器使用率", uk: "Завантаження процесора", fr: "Charge du processeur", de: "Prozessorauslastung", tr: "İşlemci yükü", pl: "Obciążenie procesora")),
        sw::<27>(t!("Занятая память", "Memory in use", ar: "الذاكرة قيد الاستخدام", ja: "メモリ使用率", pt: "Memória em uso", zh: "内存占用", es: "Memoria en uso", tw: "記憶體使用率", uk: "Зайнята пам'ять", fr: "Mémoire utilisée", de: "Belegter Arbeitsspeicher", tr: "Kullanılan bellek", pl: "Zajęta pamięć")),
        sw::<28>(t!("Загрузка видеокарты", "Graphics card load", ar: "حِمل بطاقة الرسومات", ja: "GPU 使用率", pt: "Uso da placa de vídeo", zh: "显卡占用", es: "Carga de la GPU", tw: "GPU 使用率", uk: "Завантаження відеокарти", fr: "Charge du GPU", de: "GPU-Auslastung", tr: "Ekran kartı yükü", pl: "Obciążenie karty graficznej")),
        sw::<107>(t!("Занятая видеопамять", "Graphics card memory", ar: "ذاكرة بطاقة الرسومات", ja: "GPU メモリ使用率", pt: "Memória da placa de vídeo", zh: "显存占用", es: "Memoria de la GPU", tw: "GPU 記憶體使用率", ko: "GPU 메모리 사용량", uk: "Зайнята відеопам'ять", fr: "Mémoire du GPU", de: "GPU-Speicher", tr: "Ekran kartı belleği", pl: "Pamięć karty graficznej")),
        ch::<28>(t!("Скорость сети", "Network speed", ar: "سرعة الشبكة", ja: "ネットワーク速度", pt: "Velocidade da rede", zh: "网速", es: "Velocidad de red", tw: "網路速度", uk: "Швидкість мережі", fr: "Débit réseau", de: "Netzwerkgeschwindigkeit", tr: "Ağ hızı", pl: "Szybkość sieci")),
        sw_h::<30>(t!("CPU и RAM в одной кнопке", "Compact CPU and RAM", ar: "CPU وRAM مضغوطان", ja: "CPU と RAM を 1 枚に", pt: "CPU e RAM compactos", zh: "CPU 与 RAM 合并", es: "CPU y RAM compactos", tw: "CPU 與 RAM 合併", uk: "CPU і RAM в одній кнопці", fr: "CPU et RAM compacts", de: "CPU und RAM kompakt", tr: "Kompakt CPU ve RAM", pl: "Kompaktowe CPU i RAM"),
            t!("Одна кнопка: процессор над памятью", "One button: CPU stacked over RAM", ar: "زر واحد: CPU فوق RAM", zh: "合并为一个按钮：CPU 在上，RAM 在下", tw: "合併為單一按鈕：CPU 在上，RAM 在下", es: "Un botón: CPU sobre RAM", ja: "1つのボタンにCPUとRAMを上下表示", pt: "Um botão: CPU acima da RAM", uk: "Одна кнопка: процесор над пам'яттю", fr: "Un seul bouton : CPU au-dessus de la RAM", de: "Eine Schaltfläche: CPU über RAM", tr: "Tek düğme: RAM'in üstünde CPU", pl: "Jeden przycisk: CPU nad RAM")),
    ]
}

fn chip_rect(i: usize, r: RECT, dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let (from, gap) = (r.left + p(18), p(8));
    let w = (r.right - p(18) - from - gap * 4) / 5;
    let left = from + i as i32 * (w + gap);
    RECT { left, top: r.top + p(8), right: left + w, bottom: r.bottom - p(8) }
}

/// A click on the left half of a chip moves it back, on the right half on.
pub(crate) fn click(kind: u8, x: i32, left: i32, right: i32, dpi: i32) {
    let r = RECT { left, top: 0, right, bottom: ROW_H * dpi / 96 };
    let Some((slot, c)) = (0..5).map(|i| (i, chip_rect(i, r, dpi))).find(|(_, c)| x >= c.left && x < c.right) else { return };
    let mut all = orders();
    let one = &mut all[kind.min(1) as usize];
    *one = shifted(std::mem::take(one), slot, x >= (c.left + c.right) / 2);
    let Some(d) = appdata_dir() else { return };
    let _ = std::fs::write(d.join(corner::FILE), corner::text(&all[0], &all[1]));
    reload_topbar(0);
}

fn faces(kind: u8) -> [(&'static str, &'static str, bool); 5] {
    let shown = |file| read_opt(file) == 0;
    if kind == 0 {
        [
            ("\u{E70E}", t!("Значки", "Icons", pt: "Ícones", es: "Iconos", zh: "图标", tw: "圖示"), true),
            ("\u{E9D9}", t!("Виджеты", "Widgets", pt: "Widgets", es: "Widgets", zh: "小组件", tw: "小工具"),
                ["topbar-widget-cpu.txt", "topbar-widget-memory.txt", "topbar-widget-gpu.txt", "topbar-widget-vram.txt", "topbar-widget-network.txt"].iter().any(|f| read_opt(f) != 0)),
            ("\u{E770}", t!("Система", "System", pt: "Sistema", es: "Sistema", zh: "系统", tw: "系統"), true),
            ("\u{E7E8}", t!("Питание", "Power", pt: "Energia", es: "Energía", zh: "电源", tw: "電源"), shown("topbar-no-power.txt")),
            ("\u{E823}", t!("Часы", "Clock", pt: "Relógio", es: "Reloj", zh: "时钟", tw: "時鐘"), shown("topbar-no-clock.txt")),
        ]
    } else {
        [
            ("\u{E774}", t!("Язык", "Language", pt: "Idioma", es: "Idioma", zh: "语言", tw: "語言"), shown("topbar-no-lang.txt")),
            ("\u{E839}", t!("Сеть", "Network", pt: "Rede", es: "Red", zh: "网络", tw: "網路"), shown("topbar-no-network.txt")),
            ("\u{E767}", t!("Звук", "Sound", pt: "Som", es: "Sonido", zh: "声音", tw: "音效"), shown("topbar-no-sound.txt")),
            ("\u{E83F}", t!("Батарея", "Battery", pt: "Bateria", es: "Batería", zh: "电池", tw: "電池"), true),
            ("\u{E702}", t!("Устройства", "Devices", pt: "Aparelhos", es: "Dispositivos", zh: "设备", tw: "裝置"), shown("topbar-no-device-battery.txt")),
        ]
    }
}

pub(crate) unsafe fn paint(dc: HDC, ink: &mut Ink, r: RECT, kind: u8, t: &Theme, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let order = std::mem::take(&mut orders()[kind.min(1) as usize]);
    let faces = faces(kind);
    let (first, second) = (chip_rect(0, r, dpi), chip_rect(1, r, dpi));
    let step = (second.left - first.left) as f32;
    let mut chips: Vec<(usize, bool, RECT)> = (0..5).map(|id| {
        let target = order.iter().position(|&x| x == id).unwrap_or(0) as f32;
        let cur = fx::FX.with_borrow_mut(|f| f.preview(14 + kind.min(1) as usize * 5 + id, target, 18.0));
        let dx = (cur * step).round() as i32;
        (id, (cur - target).abs() > 0.02, RECT { left: first.left + dx, right: first.right + dx, ..first })
    }).collect();
    chips.sort_by_key(|c| c.1); // a moving chip passes in front
    let (bg, bd) = (mix(t.card, t.fg, if t.light { 0.08 } else { 0.12 }), mix(t.fg, t.card, 0.65));
    unsafe {
        glass::with_canvas(dc, |g| for &(id, moving, c) in &chips {
            let on = faces[id].2;
            glass::fill_rounded_on(g, c, if moving { mix(bd, t.accent, 0.65) } else { bd }, if moving { 0.85 } else if on { 0.55 } else { 0.25 }, rd(14));
            glass::fill_rounded_on(g, RECT { left: c.left + 1, top: c.top + 1, right: c.right - 1, bottom: c.bottom - 1 }, bg, if on { 0.96 } else { 0.5 }, rd(12));
        });
        for (id, _, c) in chips {
            let (glyph, name, on) = faces[id];
            let at = order.iter().position(|&x| x == id).unwrap_or(0);
            let arrow = |end: bool| if end { mix(t.dim, t.card, 0.7) } else { t.dim };
            ink.icon(8.5, "\u{E76B}", RECT { right: c.left + p(20), left: c.left + p(4), ..c }, arrow(at == 0), DT_CENTER);
            ink.icon(8.5, "\u{E76C}", RECT { left: c.right - p(20), right: c.right - p(4), ..c }, arrow(at == 4), DT_CENTER);
            let room = c.right - c.left - p(40);
            let fg = if on { t.fg } else { mix(t.dim, t.card, 0.3) };
            if room < p(62) { // a narrow window: the symbol alone
                ink.icon(12.0, glyph, c, if on { t.accent } else { fg }, DT_CENTER);
                continue;
            }
            ink.icon(12.0, glyph, RECT { left: c.left + p(20), right: c.left + p(38), ..c }, if on { t.accent } else { fg }, DT_CENTER);
            ink.body(12.0, name, RECT { left: c.left + p(42), right: c.right - p(20), ..c }, fg, DT_LEFT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_moves_one_place_and_stops_at_the_ends() {
        let order = vec![0, 1, 2, 3, 4];
        assert_eq!(shifted(order.clone(), 1, true), [0, 2, 1, 3, 4]);
        assert_eq!(shifted(order.clone(), 1, false), [1, 0, 2, 3, 4]);
        assert_eq!(shifted(order.clone(), 0, false), order);
        assert_eq!(shifted(order.clone(), 4, true), order);
    }

    #[test]
    fn five_chips_fill_the_row_without_touching() {
        let r = RECT { left: 100, top: 0, right: 700, bottom: 60 };
        let all: Vec<RECT> = (0..5).map(|i| chip_rect(i, r, 96)).collect();
        assert!(all.windows(2).all(|w| w[0].right < w[1].left));
        assert!(all[0].left >= r.left && all[4].right <= r.right - 18);
    }
}
