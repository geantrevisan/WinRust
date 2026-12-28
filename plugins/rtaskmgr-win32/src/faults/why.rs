//! A fault in words: what happened, why, whose fault it probably is and what can be done. Only what the traces support is
//! said for sure; the rest is called likely.
use super::{Cause, Fault, Managed, What};

/// Who has to look at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blame {
    /// A mistake in the program itself.
    Code,
    /// Something that another program loaded into it.
    Addon,
    Other,
    Driver,
    Windows,
    /// Memory, disk, power.
    Computer,
    Unknown,
}

pub struct Story {
    pub what: String,
    pub why: String,
    pub blame: Blame,
    pub fix: String,
}

pub fn blame_text(b: Blame) -> &'static str {
    match b {
        Blame::Code => t!("Ошибка в коде программы", "A mistake in the program's code", pt: "Erro no código do app", es: "Error en el código de la aplicación", zh: "程序代码错误", tw: "程式碼錯誤"),
        Blame::Addon => t!("Чужой модуль внутри программы", "Another program's module inside it", pt: "Módulo de outro programa dentro do app", es: "Módulo de otro programa dentro de la aplicación", zh: "其他程序注入的模块", tw: "其他程式載入的模組"),
        Blame::Other => t!("Другая программа", "Another program", pt: "Outro programa", es: "Otro programa", zh: "其他程序", tw: "其他程式"),
        Blame::Driver => t!("Драйвер", "A driver", pt: "Driver", es: "Controlador", zh: "驱动程序", tw: "驅動程式"),
        Blame::Windows => t!("Компонент Windows", "A part of Windows", pt: "Componente do Windows", es: "Componente de Windows", zh: "Windows 组件", tw: "Windows 元件"),
        Blame::Computer => t!("Компьютер: память, диск или питание", "The computer: memory, disk or power", pt: "Computador: memória, disco ou energia", es: "Equipo: memoria, disco o energía", zh: "电脑：内存、磁盘或电源", tw: "電腦：記憶體、磁碟或電源"),
        Blame::Unknown => t!("Причина не установлена", "Cause not certain", pt: "Causa não confirmada", es: "Causa sin confirmar", zh: "原因未确定", tw: "原因未確定"),
    }
}

/// The parts of Windows in which mistakes of the programs come to light.
const MESSENGERS: [&str; 9] = ["kernelbase.dll", "kernel32.dll", "ntdll.dll", "ucrtbase.dll", "msvcrt.dll", "user32.dll", "combase.dll", "win32u.dll", "rpcrt4.dll"];
const RUNTIMES: [&str; 5] = ["coreclr.dll", "clr.dll", "mscorwks.dll", "clrjit.dll", "hostfxr.dll"];

fn is_driver(module: &str, path: &str) -> bool {
    path.contains("driverstore") || ["nvwgf", "nvoglv", "nvd3d", "nvlddm", "amdxx", "amdxc", "amdihk", "atidx", "atig", "atio", "igd", "igc", "igxe", "igvk"].iter().any(|p| module.starts_with(p))
}

/// Whose module the crash was in.
fn module_owner(app: &str, app_path: &str, module: &str, module_path: &str) -> Blame {
    let [app, app_path, module, module_path] = [app, app_path, module, module_path].map(str::to_lowercase);
    let module = module.trim_end_matches("_unloaded");
    let app = app.split(".exe").next().unwrap_or(&app).to_string() + ".exe"; // "svchost.exe_service"
    let folder = |p: &str| p.rfind('\\').map(|i| p[..=i].to_string()).unwrap_or_default();
    let own = folder(&app_path);
    let windows = |p: &str| p.contains(r":\windows\");
    if is_driver(module, &module_path) {
        Blame::Driver
    } else if windows(&app_path) {
        Blame::Windows
    } else if module.is_empty() || module == "unknown" {
        Blame::Unknown
    } else if module == app || (!own.is_empty() && module_path.starts_with(&own)) || MESSENGERS.contains(&module) || RUNTIMES.contains(&module) || module.ends_with(".ni.dll") || module.starts_with("mscor") {
        Blame::Code
    } else if windows(&module_path) {
        Blame::Unknown
    } else if module_path.contains('\\') {
        Blame::Addon
    } else {
        Blame::Unknown
    }
}

/// What the code of the exception means. None: only the number is known.
fn code_text(code: u32) -> Option<&'static str> {
    Some(match code {
        0xC000_0005 => t!("Программа обратилась к памяти, которой у неё нет: пустая или уже освобождённая ссылка. Почти всегда это ошибка программиста.", "The program touched memory it does not have: an empty reference or one already freed. Nearly always a programming mistake.", pt: "O app acessou uma memória que não é dele: uma referência vazia ou já liberada. Quase sempre é erro de programação.", es: "La aplicación accedió a memoria que no le pertenece: una referencia vacía o ya liberada. Casi siempre es un error de programación.", zh: "程序访问了不属于它的内存：空引用或已释放的引用。几乎总是编程错误。", tw: "程式存取了不屬於它的記憶體：空的或已釋放的參考。幾乎都是程式設計錯誤。"),
        0xC000_0374 => t!("Программа испортила собственную память: записала за её границы или освободила её дважды.", "The program damaged its own memory: it wrote past the end of a block or freed it twice.", pt: "O app corrompeu a própria memória: escreveu além do limite de um bloco ou o liberou duas vezes.", es: "La aplicación dañó su propia memoria: escribió fuera de un bloque o lo liberó dos veces.", zh: "程序破坏了自己的内存：写越界或重复释放。", tw: "程式破壞了自己的記憶體：寫入超出範圍或重複釋放。"),
        0xC000_0409 | 0xC000_0602 | 0x4000_0015 | 0x8000_0003 | 0xC000_0420 => t!("Программа сама обнаружила недопустимое состояние и аварийно завершилась, чтобы не испортить данные. Разработчик не предусмотрел этот случай.", "The program found itself in a state that must not happen and stopped at once to protect the data. Its developers did not handle this case.", pt: "O próprio app percebeu um estado que não podia acontecer e se encerrou para proteger os dados. Quem programou não tratou esse caso.", es: "La propia aplicación detectó un estado imposible y se cerró para proteger los datos. Sus desarrolladores no previeron este caso.", zh: "程序检测到不应出现的状态并立即终止以保护数据。开发者没有处理这种情况。", tw: "程式偵測到不應出現的狀態並立即終止以保護資料。開發者沒有處理這種情況。"),
        0xC000_00FD => t!("Переполнение стека: функция вызывала сама себя без конца.", "Stack overflow: a function kept calling itself without end.", pt: "Estouro de pilha: uma função ficou chamando a si mesma sem parar.", es: "Desbordamiento de pila: una función se llamó a sí misma sin fin.", zh: "堆栈溢出：某个函数无限地调用自身。", tw: "堆疊溢位：某個函式無限地呼叫自己。"),
        0xE043_4352 | 0xE06D_7363 | 0xC000_027B | 0xC000_041D => t!("В программе произошла ошибка, которую её код не обработал, поэтому Windows закрыла программу.", "An error happened that the program's code did not handle, so Windows closed the program.", pt: "Aconteceu um erro que o código do app não tratou, então o Windows fechou o app.", es: "Ocurrió un error que el código no controló, así que Windows cerró la aplicación.", zh: "发生了程序代码未处理的错误，因此 Windows 关闭了程序。", tw: "發生了程式碼未處理的錯誤，因此 Windows 關閉了程式。"),
        0xC000_0135 | 0xC000_0139 | 0xC000_0142 | 0xC06D_007E | 0xC06D_007F => t!("Не нашёлся или не запустился нужный программе файл DLL: установка неполная или версии не подходят друг к другу.", "A DLL the program needs is missing or did not start: an incomplete installation or versions that do not match.", pt: "Falta uma DLL de que o app precisa, ou ela não iniciou: instalação incompleta ou versões que não combinam.", es: "Falta una DLL necesaria o no se inició: instalación incompleta o versiones que no coinciden.", zh: "缺少所需的 DLL 或其无法启动：安装不完整或版本不匹配。", tw: "缺少所需的 DLL 或無法啟動：安裝不完整或版本不符。"),
        0xC000_0094 | 0xC000_0095 => t!("Программа разделила на ноль или получила слишком большое число и не проверила это.", "The program divided by zero or got too large a number and did not check for it.", pt: "O app dividiu por zero, ou obteve um número grande demais, sem verificar antes.", es: "La aplicación dividió por cero o obtuvo un número demasiado grande sin comprobarlo.", zh: "程序除以零或数值过大而没有检查。", tw: "程式除以零或數值過大而沒有檢查。"),
        0xC000_001D | 0xC000_0096 => t!("Программа выполнила команду, которой нет у этого процессора, либо её код в памяти повреждён.", "The program ran an instruction this processor does not have, or its code in memory is damaged.", pt: "O app executou uma instrução que este processador não tem, ou o código dele na memória está danificado.", es: "La aplicación ejecutó una instrucción que este procesador no tiene, o su código en memoria está dañado.", zh: "程序执行了此处理器不支持的指令，或内存中的代码已损坏。", tw: "程式執行了此處理器不支援的指令，或記憶體中的程式碼已損毀。"),
        0xC000_0006 => t!("Windows не смогла прочитать файл программы с диска или из сети.", "Windows could not read a file of the program from the disk or the network.", pt: "O Windows não conseguiu ler um arquivo do app no disco ou na rede.", es: "Windows no pudo leer un archivo de la aplicación en el disco o la red.", zh: "Windows 无法从磁盘或网络读取程序文件。", tw: "Windows 無法從磁碟或網路讀取程式檔案。"),
        0xC000_0017 | 0xE000_0008 | 0xC000_012D => t!("Программе не хватило памяти.", "The program ran out of memory.", pt: "Faltou memória para o app.", es: "La aplicación se quedó sin memoria.", zh: "程序内存不足。", tw: "程式記憶體不足。"),
        _ => return None,
    })
}

/// What the usual exceptions of .NET mean.
fn exception_text(name: &str) -> Option<&'static str> {
    let short = name.rsplit('.').next().unwrap_or(name);
    Some(match short {
        "NullReferenceException" | "ArgumentNullException" => t!("Код использовал объект, которого нет (null), не проверив его.", "The code used an object that was not there (null) without checking.", pt: "O código usou um objeto que não existia (null) sem verificar antes.", es: "El código usó un objeto que no existía (null) sin comprobarlo.", zh: "代码未检查就使用了不存在的对象（null）。", tw: "程式碼未檢查就使用了不存在的物件（null）。"),
        "IndexOutOfRangeException" | "ArgumentOutOfRangeException" | "KeyNotFoundException" => t!("Код обратился к элементу списка, которого нет.", "The code asked for an item that is not in the list.", pt: "O código pediu um item que não existe na lista.", es: "El código pidió un elemento que no está en la lista.", zh: "代码访问了列表中不存在的元素。", tw: "程式碼存取了清單中不存在的項目。"),
        "FileNotFoundException" | "DirectoryNotFoundException" | "DllNotFoundException" => t!("Не нашёлся файл или папка, а код не был к этому готов.", "A file or folder was missing and the code was not ready for it.", pt: "Faltou um arquivo ou pasta, e o código não estava preparado para isso.", es: "Faltaba un archivo o carpeta y el código no estaba preparado.", zh: "缺少文件或文件夹，而代码没有处理这种情况。", tw: "缺少檔案或資料夾，而程式碼沒有處理這種情況。"),
        "UnauthorizedAccessException" | "SecurityException" => t!("Не хватило прав на файл или ресурс, а код не был к этому готов.", "A file or resource was not allowed and the code was not ready for it.", pt: "Faltou permissão para um arquivo ou recurso, e o código não estava preparado para isso.", es: "Faltaban permisos sobre un archivo o recurso y el código no estaba preparado.", zh: "没有文件或资源的访问权限，而代码没有处理。", tw: "沒有檔案或資源的存取權限，而程式碼沒有處理。"),
        "SocketException" | "HttpRequestException" | "WebException" | "TimeoutException" | "TaskCanceledException" => t!("Сеть или сервер не ответили, а код не был к этому готов.", "The network or a server did not answer and the code was not ready for it.", pt: "A rede ou o servidor não respondeu, e o código não estava preparado para isso.", es: "La red o el servidor no respondió y el código no estaba preparado.", zh: "网络或服务器没有响应，而代码没有处理。", tw: "網路或伺服器沒有回應，而程式碼沒有處理。"),
        "OutOfMemoryException" => code_text(0xC000_0017)?,
        "StackOverflowException" => code_text(0xC000_00FD)?,
        "AccessViolationException" => code_text(0xC000_0005)?,
        _ => return None,
    })
}

fn crash(f: &Fault, code: u32, module: &str, module_path: &str, managed: Option<&Managed>) -> Story {
    let app = &f.app;
    let mut blame = match code {
        0xC000_0006 | 0xC000_0017 | 0xE000_0008 | 0xC000_012D => Blame::Computer,
        _ if managed.is_some() => Blame::Code,
        _ => module_owner(app, &f.path, module, module_path),
    };
    let mut why = managed.and_then(|m| exception_text(&m.exception)).or_else(|| code_text(code)).map_or_else(|| tf!("Код ошибки 0x{code:08X}.", "Error code 0x{code:08X}.", pt: "Código do erro 0x{code:08X}.", es: "Código de error 0x{code:08X}.", zh: "错误代码 0x{code:08X}。", tw: "錯誤碼 0x{code:08X}。"), String::from);
    if module.ends_with("_unloaded") {
        why += t!(" Код вызвал библиотеку, которая уже была выгружена.", " The code called a library that had already been unloaded.", pt: " O código chamou uma biblioteca que já tinha sido descarregada.", es: " El código llamó a una biblioteca ya descargada.", zh: " 代码调用了已卸载的库。", tw: " 程式碼呼叫了已卸載的程式庫。");
        if blame == Blame::Unknown { blame = Blame::Code }
    }
    match blame {
        Blame::Addon | Blame::Driver => why += &tf!(" Сбой случился внутри «{module}».", " It happened inside '{module}'.", pt: " A falha aconteceu dentro de '{module}'.", es: " Ocurrió dentro de '{module}'.", zh: " 故障发生在“{module}”中。", tw: " 故障發生在「{module}」中。"),
        Blame::Code if MESSENGERS.contains(&module.to_lowercase().as_str()) => why += &tf!(" «{module}» — часть Windows, где такие ошибки лишь проявляются, а не их источник.", " '{module}' belongs to Windows: such mistakes only show up there, they do not start there.", pt: " '{module}' é do Windows: esse tipo de erro só aparece ali, não nasce ali.", es: " '{module}' es de Windows: estos errores solo se manifiestan ahí, no nacen ahí.", zh: " “{module}”属于 Windows：此类错误只是在那里显现，并非源头。", tw: " 「{module}」屬於 Windows：此類錯誤只是在那裡顯現，並非源頭。"),
        _ => {}
    }
    if let Some(src) = managed.and_then(|m| m.source.as_ref()) {
        why += &tf!(" Место в коде: {src}.", " The place in the code: {src}.", pt: " Lugar no código: {src}.", es: " Lugar en el código: {src}.", zh: " 代码位置：{src}。", tw: " 程式碼位置：{src}。");
    }
    Story { what: t!("Программа закрылась сама из-за сбоя.", "The program crashed and closed.", pt: "O app falhou e fechou sozinho.", es: "La aplicación falló y se cerró sola.", zh: "程序崩溃并关闭。", tw: "程式當機並關閉。").into(), why, blame, fix: fix(blame) }
}

fn stuck(cause: &Cause) -> (String, Blame) {
    match cause {
        Cause::Deadlock => (t!("Взаимная блокировка: потоки ждут друг друга, и ни один не может продолжить. Это ошибка в коде, сама она не проходит.", "A deadlock: threads wait for each other and none can go on. It is a mistake in the code and does not pass by itself.", pt: "Impasse (deadlock): partes do app esperam uma pela outra e nenhuma consegue continuar. É erro no código e não passa sozinho.", es: "Interbloqueo: varios hilos se esperan entre sí y ninguno puede continuar. Es un error del código y no se resuelve solo.", zh: "死锁：线程互相等待，谁都无法继续。这是代码错误，不会自行恢复。", tw: "死結：執行緒互相等待，誰都無法繼續。這是程式碼錯誤，不會自行恢復。").into(), Blame::Code),
        Cause::Busy => (t!("Поток, который отвечает за окно, всё это время считал без остановки: тяжёлая работа или бесконечный цикл. Такую работу надо выполнять в фоне — вероятная ошибка в коде.", "The thread that runs the window was computing all the time: heavy work or an endless loop. Such work belongs in the background, so this is likely a mistake in the code.", pt: "A parte do app que cuida da janela ficou calculando sem parar: trabalho pesado ou um laço infinito. Isso devia rodar em segundo plano, então é provável erro de programação.", es: "El hilo que atiende la ventana estuvo calculando sin parar: trabajo pesado o un bucle infinito. Debería hacerse en segundo plano; probable error de programación.", zh: "负责窗口的线程一直在计算：繁重的工作或死循环。这类工作应在后台进行，很可能是编程错误。", tw: "負責視窗的執行緒一直在計算：繁重的工作或無窮迴圈。這類工作應在背景進行，很可能是程式設計錯誤。").into(), Blame::Code),
        Cause::Other(who) => (tf!("Окно ждало ответа от «{who}». Пока та программа не отвечает, эта стоит.", "The window was waiting for an answer from '{who}'. As long as that one does not answer, this one stands still.", pt: "A janela estava esperando uma resposta de '{who}'. Enquanto ele não responde, este app fica parado.", es: "La ventana esperaba una respuesta de '{who}'. Mientras ese no responda, esta queda parada.", zh: "窗口在等待“{who}”的响应。对方不响应，它就停住。", tw: "視窗在等待「{who}」的回應。對方不回應，它就停住。"), Blame::Other),
        Cause::OwnLock => (t!("Окно ждало другой поток той же программы, который держит нужный ресурс. Окно не должно ждать так — вероятная ошибка в коде.", "The window was waiting for another thread of the same program that holds something it needs. A window should not wait like this, so this is likely a mistake in the code.", pt: "A janela estava esperando outra parte do próprio app, que segurava algo de que ela precisa. A janela não devia esperar assim: provável erro de programação.", es: "La ventana esperaba a otro hilo de la misma aplicación que retenía algo necesario. Una ventana no debería esperar así: probable error de programación.", zh: "窗口在等待同一程序中占用资源的另一个线程。窗口不应这样等待，很可能是编程错误。", tw: "視窗在等待同一程式中佔用資源的另一個執行緒。視窗不應這樣等待，很可能是程式設計錯誤。").into(), Blame::Code),
        Cause::Disk => (t!("В это время программа читала или записывала много данных. Скорее всего, она делала это в потоке окна или диск был занят.", "The program was reading or writing a lot meanwhile. Most likely it did so in the thread of the window, or the disk was busy.", pt: "Nesse tempo o app estava lendo ou gravando muitos dados. O mais provável é que fizesse isso na mesma parte que cuida da janela, ou o disco estava ocupado.", es: "Mientras tanto la aplicación leía o escribía muchos datos. Probablemente lo hacía en el hilo de la ventana, o el disco estaba ocupado.", zh: "当时程序正在大量读写数据。很可能是在窗口线程中进行，或磁盘正忙。", tw: "當時程式正在大量讀寫資料。很可能是在視窗執行緒中進行，或磁碟正忙。").into(), Blame::Unknown),
        Cause::LowMemory => (t!("На компьютере почти не осталось свободной памяти, и Windows выгружала данные на диск.", "The computer had almost no memory left and Windows was moving data to the disk.", pt: "O computador quase não tinha memória livre, e o Windows estava jogando dados para o disco.", es: "Al equipo casi no le quedaba memoria y Windows movía datos al disco.", zh: "电脑几乎没有可用内存，Windows 正在把数据换出到磁盘。", tw: "電腦幾乎沒有可用記憶體，Windows 正在把資料移到磁碟。").into(), Blame::Computer),
        Cause::Unknown => (t!("Окно ждало чего-то и не обрабатывало нажатия: сети, устройства или драйвера. Точнее снаружи не видно.", "The window was waiting for something and ignored all input: the network, a device or a driver. More cannot be seen from outside.", pt: "A janela esperava alguma coisa e parou de responder aos cliques: rede, um dispositivo ou um driver. De fora não dá para ver mais do que isso.", es: "La ventana esperaba algo y no atendía las pulsaciones: la red, un dispositivo o un controlador. Desde fuera no se ve más.", zh: "窗口在等待某些东西而不处理输入：网络、设备或驱动。从外部无法得知更多。", tw: "視窗在等待某些東西而不處理輸入：網路、裝置或驅動程式。從外部無法得知更多。").into(), Blame::Unknown),
    }
}

/// The likely cause of a window that is stuck right now.
pub fn cause_text(c: &Cause) -> String {
    stuck(c).0
}

fn fix(b: Blame) -> String {
    match b {
        Blame::Code => t!("Обновите программу. Если повторяется, отправьте отчёт разработчику: в нём есть модуль и код ошибки.", "Update the program. If it happens again, send the report to its developer: it has the module and the error code.", pt: "Atualize o app. Se continuar, envie o relatório para quem o desenvolve: ele traz o módulo e o código do erro.", es: "Actualice la aplicación. Si se repite, envíe el informe a su desarrollador: incluye el módulo y el código de error.", zh: "请更新程序。如果再次发生，请把报告发送给开发者：其中包含模块和错误代码。", tw: "請更新程式。如果再次發生，請把報告傳給開發者：其中包含模組和錯誤碼。"),
        Blame::Addon => t!("Обновите или удалите программу, которой принадлежит этот модуль.", "Update or remove the program this module belongs to.", pt: "Atualize ou remova o programa dono desse módulo.", es: "Actualice o quite el programa al que pertenece ese módulo.", zh: "请更新或移除该模块所属的程序。", tw: "請更新或移除該模組所屬的程式。"),
        Blame::Other => t!("Посмотрите на ту программу: перезапустите или обновите её.", "Look at that other program: restart or update it.", pt: "Olhe para esse outro programa: reinicie ou atualize ele.", es: "Revise ese otro programa: reinícielo o actualícelo.", zh: "请检查那个程序：重启或更新它。", tw: "請檢查那個程式：重新啟動或更新它。"),
        Blame::Driver => t!("Обновите драйвер устройства, а если сбой начался после обновления — верните прежний.", "Update the driver of the device, or go back to the older one if this began after an update.", pt: "Atualize o driver do dispositivo ou, se começou depois de uma atualização, volte para o anterior.", es: "Actualice el controlador del dispositivo o, si empezó tras una actualización, vuelva al anterior.", zh: "请更新设备驱动；如果是更新后才出现，请回退到旧版本。", tw: "請更新裝置驅動程式；如果是更新後才出現，請還原到舊版本。"),
        Blame::Windows => t!("Установите обновления Windows. Если повторяется, проверьте системные файлы командой sfc /scannow.", "Install the updates of Windows. If it happens again, check the system files with sfc /scannow.", pt: "Instale as atualizações do Windows. Se continuar, verifique os arquivos do sistema com sfc /scannow.", es: "Instale las actualizaciones de Windows. Si se repite, compruebe los archivos del sistema con sfc /scannow.", zh: "请安装 Windows 更新。如果再次发生，请用 sfc /scannow 检查系统文件。", tw: "請安裝 Windows 更新。如果再次發生，請用 sfc /scannow 檢查系統檔案。"),
        Blame::Computer => t!("Закройте лишние программы и проверьте память, диск и питание компьютера.", "Close programs you do not need, and check the memory, the disk and the power supply.", pt: "Feche o que não estiver usando e verifique a memória, o disco e a alimentação do computador.", es: "Cierre lo que no use y compruebe la memoria, el disco y la alimentación del equipo.", zh: "请关闭不需要的程序，并检查内存、磁盘和电源。", tw: "請關閉不需要的程式，並檢查記憶體、磁碟和電源。"),
        Blame::Unknown => t!("Обновите программу и драйверы. Оставьте диспетчер задач открытым или в трее: следующее зависание он разберёт на месте.", "Update the program and the drivers. Keep the task manager open or in the tray: it will look into the next freeze as it happens.", pt: "Atualize o app e os drivers. Deixe o Gerenciador aberto ou na bandeja: no próximo travamento ele examina na hora.", es: "Actualice la aplicación y los controladores. Deje el administrador abierto o en la bandeja: examinará el próximo bloqueo en el momento.", zh: "请更新程序和驱动。让任务管理器保持打开或在托盘中：下次卡死时它会当场分析。", tw: "請更新程式和驅動程式。讓工作管理員保持開啟或在系統匣中：下次當掉時它會當場分析。"),
    }.into()
}

pub fn story(f: &Fault) -> Story {
    match &f.what {
        What::Crash { code, module, module_path, managed, .. } => crash(f, *code, module, module_path, managed.as_ref()),
        What::Hang { across } => {
            let blame = if *across { Blame::Other } else { Blame::Unknown };
            let why = if *across {
                t!("Окно ждало ответа от другой программы. Windows не записала, какой именно.", "The window was waiting for an answer from another program. Windows did not note which one.", pt: "A janela esperava a resposta de outro programa. O Windows não anotou qual.", es: "La ventana esperaba la respuesta de otro programa. Windows no anotó cuál.", zh: "窗口在等待另一个程序的响应。Windows 没有记录是哪一个。", tw: "視窗在等待另一個程式的回應。Windows 沒有記錄是哪一個。")
            } else {
                t!("Окно не отвечало больше 5 секунд. Windows записывает сам факт, но не причину.", "The window did not answer for more than 5 seconds. Windows notes that it happened, not why.", pt: "A janela ficou mais de 5 segundos sem responder. O Windows anota que aconteceu, mas não o motivo.", es: "La ventana no respondió durante más de 5 segundos. Windows anota que ocurrió, no el motivo.", zh: "窗口超过 5 秒没有响应。Windows 只记录发生了，不记录原因。", tw: "視窗超過 5 秒沒有回應。Windows 只記錄發生了，不記錄原因。")
            };
            Story { what: t!("Программа зависла, и её закрыли.", "The program froze and was closed.", pt: "O app travou e foi fechado.", es: "La aplicación se bloqueó y se cerró.", zh: "程序卡死并被关闭。", tw: "程式當掉並被關閉。").into(), why: why.into(), blame, fix: fix(blame) }
        }
        What::Stuck { cause, secs, back } => {
            let (why, blame) = stuck(cause);
            let what = if *back {
                tf!("Окно не отвечало {secs} с, потом ожило.", "The window did not answer for {secs} s, then came back.", pt: "A janela ficou {secs} s travada e depois voltou.", es: "La ventana no respondió durante {secs} s y luego volvió.", zh: "窗口 {secs} 秒没有响应，随后恢复。", tw: "視窗 {secs} 秒沒有回應，隨後恢復。")
            } else {
                tf!("Окно не отвечало {secs} с, и программа закрылась.", "The window did not answer for {secs} s, then the program ended.", pt: "A janela ficou {secs} s travada e o app foi encerrado.", es: "La ventana no respondió durante {secs} s y la aplicación terminó.", zh: "窗口 {secs} 秒没有响应，随后程序结束。", tw: "視窗 {secs} 秒沒有回應，隨後程式結束。")
            };
            Story { what, why, blame, fix: fix(blame) }
        }
        What::Leak { handles, from, to, mins } => Story {
            what: if *handles {
                tf!("За {mins} мин число открытых объектов выросло с {from} до {to}.", "In {mins} min its open handles went from {from} to {to}.", pt: "Em {mins} min os recursos abertos (handles) foram de {from} para {to}.", es: "En {mins} min los identificadores abiertos pasaron de {from} a {to}.", zh: "{mins} 分钟内打开的句柄从 {from} 增加到 {to}。", tw: "{mins} 分鐘內開啟的控制代碼從 {from} 增加到 {to}。")
            } else {
                tf!("За {mins} мин память выросла с {} до {}.", "In {mins} min its memory went from {} to {}.", pt: "Em {mins} min a memória foi de {} para {}.", es: "En {mins} min la memoria pasó de {} a {}.", zh: "{mins} 分钟内内存从 {} 增加到 {}。", tw: "{mins} 分鐘內記憶體從 {} 增加到 {}。", crate::ui::fmt_mem(*from), crate::ui::fmt_mem(*to))
            },
            why: t!("Программа всё время берёт новое и ничего не возвращает. Так выглядит утечка: код забывает освобождать то, что больше не нужно. Большая работа, например рендеринг, может выглядеть так же.", "It keeps taking more and gives nothing back. That is how a leak looks: the code forgets to free what it no longer needs. A large job, such as rendering, can look the same.", pt: "O app só pega mais e não devolve nada. É assim que um vazamento aparece: o código esquece de liberar o que não usa mais. Um trabalho grande, como renderizar um vídeo, pode ter a mesma cara.", es: "Solo toma más y no devuelve nada. Así se ve una fuga: el código olvida liberar lo que ya no usa. Un trabajo grande, como renderizar, puede verse igual.", zh: "它不断占用而从不归还。这就是泄漏的样子：代码忘记释放不再需要的资源。大型任务（如渲染）也可能如此。", tw: "它不斷佔用而從不歸還。這就是洩漏的樣子：程式碼忘記釋放不再需要的資源。大型工作（如算圖）也可能如此。").into(),
            blame: Blame::Code,
            fix: t!("Перезапустите программу, пока она не замедлила компьютер, и обновите её.", "Restart the program before it slows the computer down, and update it.", pt: "Reinicie o app antes que ele deixe o computador lento, e atualize-o.", es: "Reinicie la aplicación antes de que ralentice el equipo y actualícela.", zh: "请在它拖慢电脑之前重启并更新程序。", tw: "請在它拖慢電腦之前重新啟動並更新程式。").into(),
        },
        What::PowerLoss { code, button } => {
            let (why, blame) = if *code != 0 {
                (tf!("Синий экран, код 0x{code:X}. Чаще всего виноват драйвер или неисправное оборудование.", "A blue screen, code 0x{code:X}. Mostly a driver or faulty hardware is behind it.", pt: "Tela azul, código 0x{code:X}. Na maioria das vezes é um driver ou uma peça com defeito.", es: "Pantalla azul, código 0x{code:X}. Suele deberse a un controlador o a hardware defectuoso.", zh: "蓝屏，代码 0x{code:X}。多半由驱动或硬件故障引起。", tw: "藍色畫面，代碼 0x{code:X}。多半由驅動程式或硬體故障引起。"), Blame::Driver)
            } else if *button {
                (t!("Компьютер выключили, удерживая кнопку питания.", "It was switched off by holding the power button.", pt: "Ele foi desligado segurando o botão de energia.", es: "Se apagó manteniendo pulsado el botón de encendido.", zh: "长按电源键强制关机。", tw: "長按電源鍵強制關機。").into(), Blame::Unknown)
            } else {
                (t!("Синего экрана не было: пропало питание, компьютер перегрелся или намертво завис.", "There was no blue screen: the power was cut, it overheated or froze completely.", pt: "Não houve tela azul: faltou energia, ele superaqueceu ou congelou por completo.", es: "No hubo pantalla azul: se cortó la energía, se sobrecalentó o se congeló del todo.", zh: "没有蓝屏：断电、过热或完全死机。", tw: "沒有藍色畫面：斷電、過熱或完全當機。").into(), Blame::Computer)
            };
            Story { what: t!("Компьютер выключился или перезагрузился без завершения работы.", "The computer went off or restarted without shutting down.", pt: "O computador desligou ou reiniciou sem encerrar direito.", es: "El equipo se apagó o reinició sin cerrarse correctamente.", zh: "电脑未正常关机就断电或重启。", tw: "電腦未正常關機就斷電或重新啟動。").into(), why, blame, fix: fix(blame) }
        }
        What::Display { driver } => Story {
            what: t!("Видеодрайвер перестал отвечать, и Windows его перезапустила.", "The graphics driver stopped answering and Windows restarted it.", pt: "O driver de vídeo parou de responder e o Windows o reiniciou.", es: "El controlador de vídeo dejó de responder y Windows lo reinició.", zh: "显卡驱动停止响应，Windows 已将其重启。", tw: "顯示卡驅動程式停止回應，Windows 已將其重新啟動。").into(),
            why: tf!("Драйвер «{driver}» слишком долго выполнял задание: ошибка драйвера, разгон или перегрев видеокарты.", "The driver '{driver}' took too long over a job: a mistake in the driver, overclocking or an overheated card.", pt: "O driver '{driver}' demorou demais em uma tarefa: erro do driver, overclock ou placa de vídeo superaquecida.", es: "El controlador '{driver}' tardó demasiado en una tarea: error del controlador, overclock o tarjeta sobrecalentada.", zh: "驱动“{driver}”处理任务过久：驱动错误、超频或显卡过热。", tw: "驅動程式「{driver}」處理工作過久：驅動程式錯誤、超頻或顯示卡過熱。"),
            blame: Blame::Driver,
            fix: fix(Blame::Driver),
        },
    }
}

/// Everything about a fault as text, for its developer.
pub fn report(f: &Fault) -> String {
    let s = story(f);
    let mut t = format!("{} {}\n{}\n{} UTC (x{})\n\n{}\n{}\n{}\n", f.app, f.version, f.path, f.utc, f.times.len(), s.what, s.why, blame_text(s.blame));
    for (k, v) in details(f) {
        t += &format!("{k}: {v}\n");
    }
    if let What::Crash { managed: Some(m), .. } = &f.what {
        t += &m.stack.iter().map(|l| format!("  at {l}\n")).collect::<String>();
    }
    t
}

/// The traces themselves, for whoever knows what to do with them.
pub fn details(f: &Fault) -> Vec<(&'static str, String)> {
    let mut v = vec![];
    if let What::Crash { code, module, offset, managed, .. } = &f.what {
        v.push((t!("Код", "Code", pt: "Código", es: "Código", zh: "代码", tw: "代碼"), format!("0x{code:08X}")));
        v.push((t!("Модуль", "Module", pt: "Módulo", es: "Módulo", zh: "模块", tw: "模組"), if offset.is_empty() { module.clone() } else { format!("{module} + 0x{}", offset.trim_start_matches("0x").trim_start_matches('0')) }));
        if let Some(m) = managed {
            v.push((t!("Исключение", "Exception", pt: "Exceção", es: "Excepción", zh: "异常", tw: "例外"), format!("{}: {}", m.exception, m.message)));
            v.push((t!("Метод", "Method", pt: "Método", es: "Método", zh: "方法", tw: "方法"), m.method.clone()));
        }
    }
    v.push((t!("Файл", "File", pt: "Arquivo", es: "Archivo", zh: "文件", tw: "檔案"), if f.version.is_empty() { f.path.clone() } else { format!("{} ({})", f.path, f.version) }));
    v.retain(|x| !x.1.trim().is_empty());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_module_tells_whose_fault_it_is() {
        let of = |app: &str, path: &str, module: &str, mp: &str| module_owner(app, path, module, mp);
        let p = r"C:\Program Files\A\a.exe";
        assert_eq!(of("a.exe", p, "a.exe", p), Blame::Code);
        assert_eq!(of("a.exe", p, "lib.dll", r"C:\Program Files\A\lib.dll"), Blame::Code);
        assert_eq!(of("a.exe", p, "KERNELBASE.dll", r"C:\WINDOWS\System32\KERNELBASE.dll"), Blame::Code, "it only came to light there");
        assert_eq!(of("a.exe", p, "overlay.dll", r"C:\Program Files\Overlay\overlay.dll"), Blame::Addon);
        assert_eq!(of("a.exe", p, "amdihk64.dll_unloaded", "amdihk64.dll"), Blame::Driver);
        assert_eq!(of("svchost.exe_web", r"C:\WINDOWS\System32\svchost.exe", "x.dll", r"C:\WINDOWS\System32\x.dll"), Blame::Windows);
        assert_eq!(of("a.exe", p, "unknown", "unknown"), Blame::Unknown);
    }

    #[test]
    fn a_dotnet_crash_names_the_place() {
        let m = Managed { exception: "System.NullReferenceException".into(), message: "x".into(), method: "Shop.Add()".into(), source: Some(r"C:\src\Cart.cs:42".into()), stack: vec!["Shop.Add()".into()] };
        let f = Fault::new("2026-12-28 13:44:13".into(), "a.exe".into(), String::new(), What::Crash { code: 0xE043_4352, module: "KERNELBASE.dll".into(), module_path: String::new(), offset: "00ab".into(), managed: Some(m) });
        let s = story(&f);
        assert_eq!(s.blame, Blame::Code);
        assert!(s.why.contains("null") && s.why.contains("Cart.cs:42"), "{}", s.why);
        let r = report(&f);
        assert!(r.contains("0xE0434352") && r.contains("KERNELBASE.dll + 0xab") && r.contains("  at Shop.Add()"), "{r}");
    }

    #[test]
    fn an_unknown_code_is_still_told() {
        let f = Fault::new("2026-12-28 13:44:13".into(), "a.exe".into(), String::new(), What::Crash { code: 0x1234, module: "a.exe".into(), module_path: String::new(), offset: String::new(), managed: None });
        assert!(story(&f).why.contains("0x00001234"));
    }
}
