//! rust-settings: the Default apps page. Windows lets only the user change a default, so this page reads the current
//! handlers (UserChoiceLatest/UserChoice for each extension, and the Image File Execution Options redirects of wintools)
//! and opens Windows Settings on the app's own page, where one click makes it the default.

use super::*;
use winrust_common::assoc::{PV_APP, PV_EXTS, PV_PROG, WT_REPLACES, WT_TYPES};

/// True when `rel` is a file under Program Files, where the installer puts our tools.
fn installed(rel: &str) -> bool {
    std::path::PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into())).join(rel).is_file()
}

/// The ProgId the user picked for a type: UserChoiceLatest\ProgId on Windows 11 24H2+, else UserChoiceLatest or UserChoice.
fn choice(ext: &str) -> Option<String> {
    let base = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}");
    sys::string(HKEY_CURRENT_USER, &format!(r"{base}\UserChoiceLatest\ProgId"), "ProgId")
        .or_else(|| sys::string(HKEY_CURRENT_USER, &format!(r"{base}\UserChoiceLatest"), "ProgId"))
        .or_else(|| sys::string(HKEY_CURRENT_USER, &format!(r"{base}\UserChoice"), "ProgId"))
}

/// Resolves the effective executable path Windows uses for `.ext` via `AssocQueryStringW(ASSOCSTR_EXECUTABLE)`.
fn resolved_exe(ext: &str) -> Option<String> {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    type AssocQueryStringWFn = unsafe extern "system" fn(u32, i32, *const u16, *const u16, *mut u16, *mut u32) -> i32;
    const ASSOCF_NONE: u32 = 0;
    const ASSOCSTR_EXECUTABLE: i32 = 2;
    static QUERY: OnceLock<Option<AssocQueryStringWFn>> = OnceLock::new();
    let query = (*QUERY.get_or_init(|| {
        let dll = wide("shlwapi.dll");
        unsafe {
            let h = LoadLibraryExW(dll.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if h.is_null() {
                return None;
            }
            GetProcAddress(h, c"AssocQueryStringW".as_ptr().cast()).map(|p| std::mem::transmute::<_, AssocQueryStringWFn>(p))
        }
    }))?;
    let dot_ext = wide(&format!(".{ext}"));
    unsafe {
        let mut len = 0u32;
        let hr = query(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, dot_ext.as_ptr(), null(), null_mut(), &mut len);
        if (hr != 0 && hr != 1) || len == 0 || len > 4096 {
            return None;
        }
        let mut buf = vec![0u16; len as usize];
        if query(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, dot_ext.as_ptr(), null(), buf.as_mut_ptr(), &mut len) != 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..end]);
        (!s.is_empty()).then_some(s)
    }
}

/// The Debugger value of a program redirected through Image File Execution Options.
fn debugger(exe: &str) -> Option<String> {
    sys::string(HKEY_LOCAL_MACHINE, &format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\{exe}"), "Debugger")
}

/// The user's handler for `ext` is our ProgID, `Applications\<exe>`, or resolves to `<exe>`.
fn is_ours_resolved(prog: &str, exe_name: &str, choice: Option<&str>, resolved: Option<&str>) -> bool {
    if let Some(p) = choice {
        if p.eq_ignore_ascii_case(prog) || p.eq_ignore_ascii_case(&format!(r"Applications\{exe_name}")) {
            return true;
        }
    }
    resolved.is_some_and(|path| {
        let trimmed = path.trim().trim_matches('"');
        std::path::Path::new(trimmed).file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(exe_name))
    })
}

/// The Debugger sends `exe` to wintools.
fn redirected(dbg: Option<&str>) -> bool {
    dbg.is_some_and(|d| d.to_ascii_lowercase().contains("wintools.exe"))
}

fn not_installed() -> String {
    t!("Не установлено", "Not installed", ar: "غير مثبت", ja: "未インストール", pt: "Não instalado", zh: "未安装", es: "No instalado", de: "Nicht installiert", fr: "Non installé", tr: "Yüklenmedi", tw: "尚未安裝", ko: "설치되지 않음", uk: "Не встановлено", pl: "Nie zainstalowano").into()
}

fn default_text() -> String {
    t!("По умолчанию", "Default", ar: "افتراضي", ja: "既定", pt: "Padrão", zh: "默认", es: "Predeterminada", de: "Standard", fr: "Par défaut", tr: "Varsayılan", tw: "預設", ko: "기본값", uk: "За замовчуванням", pl: "Domyślne").into()
}

fn other_app() -> String {
    t!("Другая программа", "Other app", ar: "تطبيق آخر", ja: "別のアプリ", pt: "Outro aplicativo", zh: "其他应用", es: "Otra aplicación", de: "Andere App", fr: "Autre application", tr: "Başka uygulama", tw: "其他應用程式", ko: "다른 앱", uk: "Інша програма", pl: "Inna aplikacja").into()
}

/// "Default", "Default for 4 of 6", "Other app" or "Not installed".
fn status_text(installed: bool, ours: usize, total: usize) -> String {
    if !installed {
        not_installed()
    } else if ours == total {
        default_text()
    } else if ours == 0 {
        other_app()
    } else {
        tf!("По умолчанию: {} из {}", "Default for {} of {}", ar: "افتراضي لـ{} من {}", ja: "既定: {} / {}", pt: "Padrão para {} de {}", zh: "已默认 {} / {} 项", es: "Predeterminada para {} de {}", de: "Standard für {} von {}", fr: "Par défaut pour {} sur {}", tr: "{} / {} için varsayılan", tw: "預設：{} / {} 項", ko: "{} / {}개 기본값", uk: "За замовчуванням: {} із {}", pl: "Domyślna dla {} z {}", ours, total)
    }
}

/// The display name of a handler; its registered name stays the same in every language.
fn app_label(app: &str) -> String {
    match app {
        "WinRust Notepad" => t!("Блокнот WinRust", "WinRust Notepad", ar: "مفكرة WinRust", ja: "WinRust メモ帳", pt: "WinRust Bloco de Notas", zh: "WinRust 记事本", es: "WinRust Bloc de notas", de: "WinRust Editor", fr: "WinRust Bloc-notes", tr: "WinRust Not Defteri", tw: "WinRust 記事本", ko: "WinRust 메모장", uk: "Блокнот WinRust", pl: "Notatnik WinRust").into(),
        "WinRust Player" => t!("Плеер WinRust", "WinRust Player", ar: "مشغّل WinRust", ja: "WinRust プレーヤー", pt: "WinRust Reprodutor de Mídia", zh: "WinRust 媒体播放器", es: "WinRust Reproductor multimedia", de: "WinRust Medienwiedergabe", fr: "WinRust Lecteur multimédia", tr: "WinRust Medya Oynatıcı", tw: "WinRust 媒體播放器", ko: "WinRust 미디어 플레이어", uk: "Плеєр WinRust", pl: "Odtwarzacz WinRust").into(),
        "WinRust Photo Viewer" => t!("Просмотр фотографий WinRust", "WinRust Photo Viewer", ar: "عارض صور WinRust", ja: "WinRust フォト ビューアー", pt: "WinRust Visualizador de Fotos", zh: "WinRust 照片查看器", es: "WinRust Visor de fotos", de: "WinRust Fotoanzeige", fr: "WinRust Visionneuse de photos", tr: "WinRust Fotoğraf Görüntüleyici", tw: "WinRust 相片檢視器", ko: "WinRust 사진 뷰어", uk: "Перегляд фотографій WinRust", pl: "Przeglądarka zdjęć WinRust").into(),
        other => other.to_string(),
    }
}

/// Opens Windows Settings on the app's Default apps page. Direct: common::settings::open swaps rust-explorer's desktop
/// for Explorer, and security::open_uri only lets Defender links through.
/// What to do in the Windows page the row opens: there the app goes by the name of its file.
fn how_to(app: &str) -> String {
    let exe = if app == PV_APP { "photoview.exe" } else { "wintools.exe" };
    tf!("Откроются параметры Windows: выберите там {}", "Opens Windows Settings: choose {} there", pt: "Abre as Configurações do Windows: escolha {} na lista", zh: "将打开 Windows 设置：请在其中选择 {}", es: "Abre la Configuración de Windows: elige {} en la lista", de: "Öffnet die Windows-Einstellungen: dort {} auswählen", fr: "Ouvre les Paramètres Windows : choisissez-y {}", tw: "將開啟 Windows 設定：請在其中選擇 {}", exe)
}

/// The Windows program our tool stands in for, by the name people know it by.
fn windows_label(exe: &str) -> String {
    match exe {
        "notepad.exe" => t!("Блокнот Windows", "Windows Notepad", pt: "Bloco de Notas do Windows", zh: "Windows 记事本", es: "Bloc de notas de Windows", tw: "Windows 記事本"),
        "calc.exe" => t!("Калькулятор Windows", "Windows Calculator", pt: "Calculadora do Windows", zh: "Windows 计算器", es: "Calculadora de Windows", tw: "Windows 小算盤"),
        "regedit.exe" => t!("Редактор реестра Windows", "Windows Registry Editor", pt: "Editor do Registro do Windows", zh: "Windows 注册表编辑器", es: "Editor del Registro de Windows", tw: "Windows 登錄編輯程式"),
        "mmc.exe" => t!("Консоли управления (события, устройства, диски)", "Management consoles (events, devices, disks)", pt: "Eventos, dispositivos e discos", zh: "管理控制台（事件、设备、磁盘）", es: "Consolas de Windows (eventos, dispositivos, discos)", tw: "管理主控台（事件、裝置、磁碟）"),
        "wmplayer.exe" => "Windows Media Player",
        other => other,
    }
    .into()
}

pub(super) unsafe fn open(hwnd: HWND, app: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let (op, uri) = (wide("open"), wide(&winrust_common::settings::default_apps_uri(app)));
    unsafe { ShellExecuteW(hwnd, op.as_ptr(), uri.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

/// Every handler goes to the group it needs: needing setup first, then not installed, then already done.
pub(super) fn rows() -> Vec<Row> {
    let wt = installed(r"wintools\wintools.exe"); // WinRust Notepad, WinRust Player and the redirects
    let pv = installed(r"photoview\photoview.exe");
    let (mut todo, mut missing, mut good): (Vec<Row>, Vec<Row>, Vec<Row>) = (vec![], vec![], vec![]);
    let item = |label: String, status: String, app: Option<&'static str>, done: bool| match app {
        Some(a) => hinted(Row::Item(label, status, Cmd::DefaultApps(a.to_string(), done)), &how_to(a)),
        None => Row::State(label, status, if done { Tone::Good } else { Tone::Todo }),
    };
    let mut add = |label: String, status: String, is_installed: bool, done: bool, app: Option<&'static str>| {
        if !is_installed {
            missing.push(Row::State(label, status, Tone::Off));
        } else if done {
            good.push(item(label, status, app, true));
        } else {
            todo.push(item(label, status, app, false));
        }
    };
    let handlers = WT_TYPES.iter().map(|&(prog, app, _, _, exts)| (prog, app, "wintools.exe", wt, exts)).chain([(PV_PROG, PV_APP, "photoview.exe", pv, &PV_EXTS[..])]);
    for (prog, app, exe_name, is_installed, exts) in handlers {
        let ours = exts.iter().filter(|e| is_ours_resolved(prog, exe_name, choice(e).as_deref(), resolved_exe(e).as_deref())).count();
        add(app_label(app), status_text(is_installed, ours, exts.len()), is_installed, ours == exts.len(), Some(app));
    }
    for exe in WT_REPLACES {
        let done = redirected(debugger(exe).as_deref());
        let status = if !wt { not_installed() } else if done { default_text() } else { other_app() };
        add(windows_label(exe), status, wt, done, None);
    }
    let mut rows = vec![];
    if !todo.is_empty() {
        rows.push(Row::Header(tf!("Требуется настроить: {}", "Needs setup: {}", ar: "يحتاج إلى إعداد: {}", ja: "要設定: {}", pt: "Precisa de configuração: {}", zh: "需要设置：{}", es: "Falta configurar: {}", de: "Einrichtung nötig: {}", fr: "À configurer\u{00a0}: {}", tr: "Ayarlanması gereken: {}", tw: "需要設定：{}", ko: "설정 필요: {}", uk: "Потрібно налаштувати: {}", pl: "Do skonfigurowania: {}", todo.len())));
        rows.extend(todo);
    }
    if !missing.is_empty() {
        rows.push(Row::Header(tf!("Не установлено: {}", "Not installed: {}", ar: "غير مثبت: {}", ja: "未インストール: {}", pt: "Não instalados: {}", zh: "未安装：{}", es: "No instalados: {}", de: "Nicht installiert: {}", fr: "Non installés\u{00a0}: {}", tr: "Yüklenmeyenler: {}", tw: "尚未安裝：{}", ko: "설치되지 않음: {}", uk: "Не встановлено: {}", pl: "Nie zainstalowano: {}", missing.len())));
        rows.extend(missing);
    }
    if !good.is_empty() {
        rows.push(Row::Header(tf!("Уже настроено: {}", "Set up: {}", ar: "الإعداد: {}", ja: "設定済み: {}", pt: "Configurados: {}", zh: "已设置：{}", es: "Configurados: {}", de: "Eingerichtet: {}", fr: "Configurés\u{00a0}: {}", tr: "Ayarlanmış: {}", tw: "已設定：{}", ko: "설정됨: {}", uk: "Уже налаштовано: {}", pl: "Skonfigurowano: {}", good.len())));
        rows.extend(good);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_matches_our_progid_applications_or_resolved_exe() {
        assert!(is_ours_resolved("WinRustText", "wintools.exe", Some("WinRustText"), None));
        assert!(is_ours_resolved("WinRustText", "wintools.exe", Some("winrusttext"), None));
        assert!(is_ours_resolved("WinRustPhoto", "photoview.exe", Some(r"Applications\photoview.exe"), None));
        assert!(is_ours_resolved("WinRustPhoto", "photoview.exe", Some("AppXOther"), Some(r"C:\Program Files\photoview\photoview.exe")));
        assert!(!is_ours_resolved("WinRustText", "wintools.exe", Some("AppX4ztfk9wxr86nxmzzq47px0nh0e58b8fw"), Some(r"C:\Windows\System32\notepad.exe")));
        assert!(!is_ours_resolved("WinRustText", "wintools.exe", None, None));
    }

    #[test]
    fn debugger_counts_as_wintools_only_when_it_names_our_exe() {
        assert!(redirected(Some("\"C:\\Program Files\\wintools\\wintools.exe\"")));
        assert!(redirected(Some("\"C:\\Program Files\\wintools\\WINTOOLS.EXE\"")));
        assert!(!redirected(Some("\"C:\\Program Files\\other\\other.exe\"")));
        assert!(!redirected(None));
    }

    #[test]
    fn no_program_is_shown_by_its_file_name() {
        for exe in WT_REPLACES { assert!(!windows_label(exe).contains(".exe"), "{exe}"); }
        assert!(how_to(PV_APP).contains("photoview.exe") && how_to("WinRust Notepad").contains("wintools.exe"));
    }

    #[test]
    fn status_names_whether_our_app_is_the_default() {
        let partial = status_text(true, 4, 6);
        assert!(partial.contains('4') && partial.contains('6'));
        assert_eq!(status_text(true, 6, 6), default_text());
        assert_eq!(status_text(true, 0, 6), other_app());
        assert_eq!(status_text(false, 6, 6), not_installed()); // a missing tool is never "Default"
        assert_ne!(partial, default_text());
    }
}
