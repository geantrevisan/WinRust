//! The "Backup" card of Personalization: every setting of WinRust into one file, and back (`winrust_common::backup`).

use super::*;
use winrust_common::backup as bk;
use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO, MessageBoxW};

pub(crate) fn title() -> &'static str {
    t!("Резервная копия", "Backup", ar: "نسخة احتياطية", ja: "バックアップ", pt: "Backup das configurações", zh: "备份", es: "Copia de seguridad", de: "Sicherung", fr: "Sauvegarde", tr: "Yedekleme", tw: "備份", ko: "백업", uk: "Резервна копія", pl: "Kopia zapasowa")
}

fn save_word() -> &'static str {
    t!("Сохранить все настройки в файл…", "Save all settings to a file…", ar: "حفظ كل الإعدادات في ملف…", ja: "すべての設定をファイルに保存…", pt: "Salvar todas as configurações em um arquivo…", zh: "将所有设置保存到文件…", es: "Guardar todos los ajustes en un archivo…", de: "Alle Einstellungen in eine Datei speichern…", fr: "Enregistrer tous les réglages dans un fichier…", tr: "Tüm ayarları dosyaya kaydet…", tw: "將所有設定儲存到檔案…", ko: "모든 설정을 파일로 저장…", uk: "Зберегти всі налаштування у файл…", pl: "Zapisz wszystkie ustawienia do pliku…")
}

fn load_word() -> &'static str {
    t!("Восстановить из файла…", "Restore from a file…", ar: "الاستعادة من ملف…", ja: "ファイルから復元…", pt: "Restaurar de um arquivo…", zh: "从文件恢复…", es: "Restaurar desde un archivo…", de: "Aus einer Datei wiederherstellen…", fr: "Restaurer depuis un fichier…", tr: "Dosyadan geri yükle…", tw: "從檔案還原…", ko: "파일에서 복원…", uk: "Відновити з файлу…", pl: "Przywróć z pliku…")
}

pub(crate) fn rows() -> Vec<Row> {
    vec![
        Row::Header(title().into()),
        hinted(Row::Item(save_word().into(), String::new(), Cmd::Backup(true)),
            t!("Вид, панель, файлы, сочетания клавиш, метки и рабочие места. Без истории, буфера обмена и паролей", "Look, taskbar, files, shortcuts, tags and workspaces. No history, clipboard or passwords", pt: "Aparência, barra, arquivos, atalhos, etiquetas e áreas de trabalho. Sem históricos, área de transferência nem senhas", es: "Aspecto, barra, archivos, atajos, etiquetas y espacios de trabajo. Sin historiales, portapapeles ni contraseñas", zh: "外观、任务栏、文件、快捷键、标签和工作区。不含历史记录、剪贴板和密码", tw: "外觀、工作列、檔案、快速鍵、標籤和工作區。不含歷程記錄、剪貼簿和密碼")),
        hinted(Row::Item(load_word().into(), String::new(), Cmd::Backup(false)),
            t!("Сначала сохраняется копия нынешних настроек", "A copy of the settings you have now is kept first", pt: "Antes, guarda uma cópia do que você tem agora", es: "Antes se guarda una copia de los ajustes actuales", zh: "会先保留当前设置的副本", tw: "會先保留目前設定的副本")),
    ]
}

fn today() -> String {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!("WinRust {:04}-{:02}-{:02}.{}", t.wYear, t.wMonth, t.wDay, bk::EXT)
}

fn told(e: std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::InvalidData => t!("Это не копия настроек WinRust, или файл повреждён", "This is no WinRust backup, or the file is damaged", pt: "Este arquivo não é um backup do WinRust ou está danificado", es: "Este archivo no es una copia de WinRust o está dañado", zh: "这不是 WinRust 备份，或文件已损坏", tw: "這不是 WinRust 備份，或檔案已損毀").into(),
        _ => e.to_string(),
    }
}

/// The two buttons of the card. What to say after it, None when nothing was picked.
pub(crate) fn run(hwnd: HWND, save: bool) -> Option<String> {
    let kinds = format!("WinRust (*.{0})\0*.{0}", bk::EXT);
    if save {
        let file = sys::save_file(hwnd, &kinds, bk::EXT, &today())?;
        return Some(match bk::save(std::path::Path::new(&file)) {
            Ok(n) => tf!("Сохранено настроек: {}", "Settings saved: {}", pt: "Configurações salvas: {}", es: "Ajustes guardados: {}", zh: "已保存设置：{}", tw: "已儲存設定：{}", n),
            Err(e) => told(e),
        });
    }
    let file = sys::pick_file(hwnd, &kinds)?;
    let ask = t!("Заменить нынешние настройки WinRust теми, что в файле? Копия нынешних будет сохранена.", "Replace the settings WinRust has now with those in the file? A copy of the ones now is kept.", pt: "Trocar as configurações atuais do WinRust pelas do arquivo? Uma cópia das atuais fica guardada.", es: "¿Reemplazar los ajustes actuales de WinRust por los del archivo? Se guarda una copia de los actuales.", zh: "用文件中的设置替换当前的 WinRust 设置？会保留当前设置的副本。", tw: "用檔案中的設定取代目前的 WinRust 設定？會保留目前設定的副本。");
    if unsafe { MessageBoxW(hwnd, wide(ask).as_ptr(), wide(title()).as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) } != IDYES { return None; }
    let done = bk::restore(std::path::Path::new(&file));
    winrust_common::style::reload();
    winrust_common::style::broadcast();
    topbar_opts::reload_topbar(0);
    winrust_common::quiet::tell();
    Some(match done {
        Ok(before) => tf!("Восстановлено. Прежние настройки: {}", "Restored. The settings from before: {}", pt: "Restaurado. As configurações de antes: {}", es: "Restaurado. Los ajustes de antes: {}", zh: "已恢复。之前的设置：{}", tw: "已還原。先前的設定：{}", before.display()),
        Err(e) => told(e),
    })
}
