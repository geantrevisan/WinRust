//! The "Notifications" page: who shows them, what is on a card, and for how long.

use super::sections::{ch_h, sw_h, toast_mode_index, NO_TOASTS_FILE};
use super::{preview, read_opt};
use crate::*;

/// The times Windows offers in its own settings, in seconds.
const TIMES: [u32; 6] = [5, 7, 15, 30, 60, 300];

/// How long Windows shows a notification; the bar's cards keep to it.
fn time() -> u32 {
    let mut secs = 0u32;
    let ok = unsafe { SystemParametersInfoW(0x2016 /* SPI_GETMESSAGEDURATION */, 0, &mut secs as *mut _ as *mut _, 0) } != 0;
    if ok { secs } else { TIMES[0] }
}

fn time_name(secs: u32) -> String {
    match secs {
        60.. => tf!("{} мин", "{} min", zh: "{} 分钟", tw: "{} 分鐘", secs / 60),
        _ => tf!("{} с", "{} s", zh: "{} 秒", tw: "{} 秒", secs),
    }
}

pub(super) fn times() -> (Vec<String>, Option<usize>) {
    let now = time();
    (TIMES.iter().map(|&s| time_name(s)).collect(), TIMES.iter().position(|&s| s >= now))
}

/// Windows' own setting (Accessibility, Visual effects): it takes the place of the number in a pointer.
pub(super) fn set_time(i: usize) {
    let Some(&secs) = TIMES.get(i) else { return };
    unsafe { SystemParametersInfoW(0x2017 /* SPI_SETMESSAGEDURATION */, 0, secs as usize as *mut _, 3 /* saved, and told to everyone */) };
}

pub(super) fn rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    let mut v = vec![
        head(t!("Где и когда", "Where and when", pt: "Onde e quando", es: "Dónde y cuándo", zh: "位置和时间", tw: "位置和時間")),
        ch_h::<34>(t!("Уведомления WinRust у часов", "WinRust notification banners", ar: "إشعارات WinRust", ja: "WinRust の通知バナー", pt: "Banners de notificação do WinRust", zh: "WinRust 通知横幅", cs: "Bannery oznámení WinRust", es: "Banners de notificación de WinRust", de: "WinRust-Benachrichtigungsbanner", fr: "Bannières de notification WinRust", tr: "WinRust bildirim başlıkları", tw: "WinRust 通知橫幅", ko: "WinRust 알림 배너", uk: "Сповіщення WinRust біля годинника", pl: "Banery powiadomień WinRust"),
            t!("Авто: уведомления приложений показывает панель, а при панели задач Проводника - сама Windows. Выкл.: всегда Windows", "Auto: the bar shows the apps' notifications; next to Explorer's taskbar Windows does. Off: always Windows", ar: "تلقائي: يعرض الشريط إشعارات التطبيقات، ومع شريط مهام المستكشف يعرضها Windows. إيقاف: يعرضها Windows دائمًا", ja: "自動: アプリの通知はバーが表示し、エクスプローラーのタスク バーがあるときは Windows が表示します。オフ: 常に Windows", pt: "Auto: a barra mostra; com a barra do Explorer, o Windows. Desligado: sempre o Windows", zh: "自动：由任务栏显示应用通知；使用资源管理器任务栏时由 Windows 显示。关：始终由 Windows 显示", cs: "Automaticky: oznámení aplikací ukazuje lišta, vedle hlavního panelu Průzkumníka systém Windows. Vypnuto: vždy Windows", es: "Automático: la barra muestra las notificaciones de las aplicaciones; con la barra de tareas del Explorador, Windows. Desactivado: siempre Windows", de: "Auto: Die Leiste zeigt die Benachrichtigungen der Apps, neben der Taskleiste des Explorers zeigt sie Windows. Aus: immer Windows", fr: "Auto : la barre affiche les notifications des applications ; avec la barre des tâches de l’Explorateur, c’est Windows. Désactivé : toujours Windows", tr: "Otomatik: uygulama bildirimlerini çubuk gösterir; Gezgin'in görev çubuğu varken Windows gösterir. Kapalı: her zaman Windows", tw: "自動：由工作列顯示應用程式通知；使用檔案總管工作列時由 Windows 顯示。關閉：一律由 Windows 顯示", ko: "자동: 앱 알림을 바가 표시하고, 탐색기 작업 표시줄이 있으면 Windows가 표시합니다. 끔: 항상 Windows", uk: "Авто: сповіщення програм показує панель, а поруч із панеллю завдань Провідника - Windows. Вимк.: завжди Windows", pl: "Auto: powiadomienia aplikacji pokazuje pasek, a przy pasku zadań Eksploratora system Windows. Wył.: zawsze Windows")),
    ];
    if toast_mode_index(read_opt(NO_TOASTS_FILE)) == 2 { return v; }
    v.extend([
        ch_h::<32>(t!("Сторона уведомлений", "Notification position", ar: "موضع الإشعارات", ja: "通知の位置", pt: "Posição das notificações", zh: "通知位置", es: "Posición de las notificaciones", de: "Benachrichtigungsposition", fr: "Position des notifications", tr: "Bildirim konumu", tw: "通知位置", ko: "알림 위치", uk: "Позиція сповіщень", pl: "Położenie powiadomień"),
            t!("Сторона экрана для уведомлений (для обычной панели и плавающего дока)", "Screen side notifications appear on (standard taskbars and floating docks)", ar: "جانب الشاشة الذي تظهر عليه الإشعارات (للشريط العادي والعائم)", ja: "通知が表示される画面の側（標準タスクバーとフローティングドック共通）", pt: "Lado da tela em que as notificações aparecem (barra padrão e dock flutuante)", zh: "通知出现的屏幕侧边（适用于常规任务栏和浮动停靠栏）", es: "Lado de la pantalla donde aparecen las notificaciones (barra estándar y dock flotante)", de: "Bildschirmseite für Benachrichtigungen (Standard-Taskleiste und schwebendes Dock)", fr: "Côté de l’écran où s’affichent les notifications (barre standard et dock flottant)", tr: "Bildirimlerin göründüğü ekran tarafı (standart görev çubuğu ve yüzen dock)", tw: "通知出現的螢幕側邊（適用於一般工作列與浮動停靠列）", ko: "알림이 표시되는 화면 방향 (일반 작업 표시줄 및 플로팅 독)", uk: "Бік екрана для сповіщень (для звичайної панелі й плавучого дока)", pl: "Strona ekranu, po której pojawiają się powiadomienia (zwykłe paski zadań i pływające doki)")),
        ch_h::<35>(t!("Сколько уведомление на экране", "How long a notification stays", pt: "Quanto tempo a notificação fica", es: "Cuánto tiempo permanece", zh: "通知停留时间", tw: "通知停留時間"),
            t!("Параметр Windows. Больше времени, чтобы ответить", "A Windows setting. More time to answer", pt: "É uma opção do Windows. Mais tempo para responder", es: "Es un ajuste de Windows. Más tiempo para responder", zh: "这是 Windows 设置。留出更多时间回复", tw: "這是 Windows 設定。留出更多時間回覆")),
        head(t!("На карточке", "On the card", pt: "No cartão", es: "En la tarjeta", zh: "卡片内容", tw: "卡片內容")),
        sw_h::<114>(t!("Кнопки и ответ", "Buttons and reply", pt: "Botões e resposta", es: "Botones y respuesta", zh: "按钮和回复", tw: "按鈕和回覆"),
            t!("То, что предлагает сама программа. Без этого такие уведомления показывает Windows", "What the app itself offers. When off, Windows shows such notifications", pt: "O que o próprio app oferece. Desligado, o Windows mostra essas notificações", es: "Lo que ofrece la propia app. Desactivado, Windows muestra esos avisos", zh: "应用自身提供的操作。关闭后由 Windows 显示此类通知", tw: "應用程式本身提供的操作。關閉後由 Windows 顯示此類通知")),
        sw_h::<115>(t!("Фото отправителя или значок сайта", "Sender's photo or the site's icon", pt: "Foto de quem mandou ou ícone do site", es: "Foto de quien escribe o icono del sitio", zh: "发送者照片或网站图标", tw: "傳送者相片或網站圖示"),
            t!("Значок программы остаётся в углу", "The app's icon stays small in its corner", pt: "O ícone do app fica pequeno no canto", es: "El icono de la app queda pequeño en la esquina", zh: "应用图标以小图显示在角落", tw: "應用程式圖示以小圖顯示在角落")),
        sw_h::<116>(t!("Текст сообщения", "Message text", pt: "Texto da mensagem", es: "Texto del mensaje", zh: "消息内容", tw: "訊息內容"),
            t!("Без него видно только, кто написал", "When off, only who wrote is shown", pt: "Desligado, aparece só quem mandou", es: "Desactivado, solo se ve quién escribe", zh: "关闭后仅显示发送者", tw: "關閉後僅顯示傳送者")),
    ]);
    v.extend(super::notice_apps::rows());
    if preview::has_battery() {
        v.push(sw_h::<43>(t!("Предупреждать о низком заряде батареи", "Warn when the battery is low", ar: "التحذير عند انخفاض البطارية", ja: "バッテリー残量が少ないときに警告", pt: "Avisar quando a bateria estiver fraca", zh: "电池电量不足时提醒", es: "Avisar cuando la batería esté baja", tw: "電池電量不足時提醒", uk: "Попереджати про низький заряд батареї", fr: "Avertir lorsque la batterie est faible", de: "Bei niedrigem Akkustand warnen", tr: "Pil düşükken uyar", pl: "Ostrzegaj o niskim poziomie baterii"),
            t!("При 15% и 10%, без Проводника", "At 15% and 10%, when Explorer isn't running", ar: "عند 15% و10%، عندما لا يكون Explorer قيد التشغيل", zh: "在 15% 和 10% 时提醒（无资源管理器时）", tw: "於 15% 和 10% 時提醒（無檔案總管時）", es: "Al 15% y 10%, sin el Explorador", ja: "15%と10%で通知（エクスプローラー非実行時）", pt: "Em 15% e 10%, sem o Explorer", uk: "При 15% і 10%, без Провідника", fr: "À 15 % et 10 %, quand l’Explorateur ne tourne pas", de: "Bei 15 % und 10 %, wenn der Explorer nicht läuft", tr: "%15 ve %10'da, Gezgin çalışmıyorken", pl: "Przy 15% i 10%, gdy Eksplorator nie działa")));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_times_are_named_and_the_page_has_its_options() {
        assert_eq!((time_name(5).as_str(), time_name(300).as_str()), ("5 с", "5 мин"));
        assert_eq!(times().0.len(), TIMES.len());
        let rows = rows();
        assert!(rows.iter().any(|r| matches!(r, Row::Hint(inner, _) if matches!(inner.as_ref(), Row::Cycle(_, _, Op::BarOpt(34))))));
    }
}
