//! The name, the value and the state of everything one can click in a panel.

use super::*;

type Told = (Role, String, String, State);

/// What the panel's names are made of, read once for all of its items.
pub(super) struct Names {
    tiles: Vec<(String, String, bool)>,
    apps: Vec<String>, // Start's list, as it is shown
    letters: [Vec<String>; 3], // the rail's, the grid's, the headings' by their place in the layout
    page: std::rc::Rc<CalendarPage>,
}

fn button(name: impl Into<String>) -> Option<Told> { Some((Role::Button, name.into(), String::new(), State::None)) }
fn level(name: String, v: i32) -> Option<Told> { Some((Role::Slider, name, format!("{v}%"), State::Level(f64::from(v.clamp(0, 100)) / 100.0))) }
fn switch(name: impl Into<String>, on: bool) -> Option<Told> { Some((Role::Switch, name.into(), String::new(), State::On(on))) }

fn pin_name(path: &str) -> String { app_name_for_path(&lock_apps(), path) }

/// Day `d` counted from the shown month's 1st, written out.
fn day(d: i32) -> String {
    let (y, m) = CAL.get();
    let (y, m, d) = cal_wheel::glide::day_date(crate::lunar::days_from_civil(y, m as u32, 1) + d - 1);
    unsafe {
        let mut t: SYSTEMTIME = zeroed();
        (t.wYear, t.wMonth, t.wDay) = (y as u16, m as u16, d as u16);
        let mut b = [0u16; 80];
        let n = GetDateFormatW(0x0400, 2, &t, null(), b.as_mut_ptr(), 80).max(1) as usize - 1; // DATE_LONGDATE
        String::from_utf16_lossy(&b[..n])
    }
}

impl Names {
    pub(super) unsafe fn now(k: Kind) -> Self {
        let tiles = if k == Kind::Quick {
            let (_, on, faces) = draw::tile_faces();
            faces.into_iter().zip(on).map(|((_, name, sub), on)| (name, sub, on)).collect()
        } else { Vec::new() };
        let (mut apps, mut letters) = Default::default();
        if k == Kind::Start {
            let list = filtered(); // before the lock: it takes APPS itself
            let all = lock_apps();
            apps = list.iter().map(|&i| all.get(i).map_or(String::new(), |a| a.name.clone())).collect();
            drop(all);
            if !crate::start_mac() && !crate::start_win7() {
                let w = size(k).0;
                let page = start_layout(w);
                let heads = page.nodes.iter().map(|n| if let StartNode::LetterHeader { label, .. } = n { label.clone() } else { String::new() });
                letters = [page.rail.iter().map(|l| l.label.clone()).collect(), start_letter_cells(w).into_iter().map(|c| c.label).collect(), heads.collect()];
            }
        }
        Names { tiles, apps, letters, page: calendar_page() }
    }

    /// None: not worth a stop.
    pub(super) unsafe fn of(&self, a: Act) -> Option<Told> {
        let volume = || t!("Громкость", "Volume", pt: "Volume", es: "Volumen", zh: "音量", tw: "音量");
        let back = || button(t!("Назад", "Back", pt: "Voltar", es: "Atrás", zh: "返回", tw: "返回"));
        let scan = || button(t!("Искать снова", "Search again", pt: "Procurar de novo", es: "Buscar de nuevo", zh: "重新搜索", tw: "重新搜尋"));
        let off = |name: &str| button(tf!("Отключиться: {}", "Disconnect {}", pt: "Desconectar {}", es: "Desconectar {}", zh: "断开 {}", tw: "中斷 {}", name));
        let more = |i: usize| {
            let name = self.tiles.get(i).map_or("", |t| t.0.as_str());
            button(tf!("{}: ещё", "{}: more", pt: "{}: mais opções", es: "{}: más opciones", zh: "{}：更多", tw: "{}：更多", name))
        };
        match a {
            Act::VolSlide => level(volume().into(), VOL.get().0.max(0)),
            Act::BrightSlide => level(t!("Яркость", "Brightness", pt: "Brilho", es: "Brillo", zh: "亮度", tw: "亮度").into(), BRIGHT.get()),
            Act::Mute => switch(t!("Без звука", "Muted", pt: "Sem som", es: "Silenciado", zh: "静音", tw: "靜音"), VOL.get().1),
            Act::AppMute(id) | Act::AppSlide(id) => mixer::MIXER_APPS.with_borrow(|v| {
                let x = v.iter().find(|x| x.id == id)?;
                if a == Act::AppSlide(id) { return level(x.name.clone(), x.vol); }
                switch(tf!("{}: без звука", "{}: muted", pt: "{}: sem som", es: "{}: silenciado", zh: "{}：静音", tw: "{}：靜音", x.name), x.muted)
            }),
            Act::Outputs | Act::MixerOutputs => {
                let name = OUTPUT_NAME.with_borrow(Clone::clone);
                Some((Role::Choice, t!("Вывод звука", "Sound output", pt: "Saída de som", es: "Salida de sonido", zh: "声音输出", tw: "聲音輸出").into(), name, State::None))
            }
            Act::Mixer => button(mixer::title()),
            Act::MixerBack | Act::WifiBack | Act::BtBack | Act::MenuBack => back(),
            Act::WifiSwitch => switch("Wi‑Fi", wifi_on()),
            Act::BtSwitch => switch("Bluetooth", BT_ON.get() == Some(true)),
            Act::WifiScan | Act::BtScan => scan(),
            Act::Tile(i) => self.tiles.get(i as usize).map(|(name, sub, on)| (Role::Switch, name.clone(), sub.clone(), State::On(*on))),
            Act::WifiMore => more(0),
            Act::BtMore => more(1),
            Act::NightMenu => more(7),
            Act::QuietMenu => more(11),
            Act::VpnApp => more(9),
            Act::VpnQuit => button(t!("Закрыть VPN", "Close the VPN", pt: "Fechar a VPN", es: "Cerrar la VPN", zh: "关闭 VPN", tw: "關閉 VPN")),
            Act::BtDev(i) => BT_DEVS.with_borrow(|v| v.get(i).map(|d| (Role::Line, d.name.clone(), String::new(), State::Selected(d.connected)))),
            Act::BtOff(i) => BT_DEVS.with_borrow(|v| off(&v.get(i)?.name)),
            Act::Net(i) => NETS.with_borrow(|v| v.get(i).map(|n| {
                let value = tf!("сигнал {}%", "signal {}%", pt: "sinal {}%", es: "señal {}%", zh: "信号 {}%", tw: "訊號 {}%", n.q);
                (Role::Line, n.ssid.clone(), value, State::Selected(n.connected))
            })),
            Act::NetOff(i) => NETS.with_borrow(|v| off(&v.get(i)?.ssid)),
            Act::Portal => button(t!("Войти в сеть", "Sign in to the network", pt: "Entrar na rede", es: "Iniciar sesión en la red", zh: "登录网络", tw: "登入網路")),
            Act::Ctx(j) => CTX.with_borrow(|c| {
                let (ssid, g, ..) = c.as_ref()?;
                button(ctx_items(ssid, g).get(j as usize)?.0.clone())
            }),
            Act::Settings(to) => button(match to {
                "ms-settings:network-vpn" => "VPN",
                "ms-settings:network-mobilehotspot" => return more(6),
                _ => t!("Параметры", "Settings", pt: "Configurações", es: "Configuración", zh: "设置", tw: "設定"),
            }),
            Act::Menu(i) => MITEMS.with_borrow(|v| v.get(i as usize).map(|m| {
                let value = if m.sub.is_empty() { m.hint.to_string() } else { m.sub.clone() };
                (Role::Line, m.label.clone(), value, if m.on { State::Selected(true) } else { State::None })
            })),
            Act::MenuClose(i) => MITEMS.with_borrow(|v| {
                button(tf!("Закрыть: {}", "Close {}", pt: "Fechar {}", es: "Cerrar {}", zh: "关闭 {}", tw: "關閉 {}", v.get(i as usize)?.label))
            }),
            Act::MenuHead => MHEAD.with_borrow(|h| h.as_ref().map(|h| (Role::Button, h.2.clone(), h.3.clone(), State::None))),
            Act::Media(j) => button(match j {
                0 => t!("Предыдущая запись", "Previous track", pt: "Faixa anterior", es: "Pista anterior", zh: "上一首", tw: "上一首"),
                1 => t!("Воспроизведение или пауза", "Play or pause", pt: "Reproduzir ou pausar", es: "Reproducir o pausar", zh: "播放或暂停", tw: "播放或暫停"),
                _ => t!("Следующая запись", "Next track", pt: "Próxima faixa", es: "Pista siguiente", zh: "下一首", tw: "下一首"),
            }),
            Act::Tool(key) => button(crate::popups::tip_text(key)),
            Act::CalPrev | Act::CalNext | Act::CalToday | Act::CalDay(_) | Act::RemEvery | Act::RemAdd | Act::RemTime(_) | Act::RemDel(_)
                | Act::Note(_) | Act::NoteOpen(_) | Act::NoteClear => self.calendar(a),
            _ => self.start(a),
        }
    }

    unsafe fn calendar(&self, a: Act) -> Option<Told> {
        let note = |id: u32| self.page.notes.as_ref()?.iter().find(|n| n.id == id);
        match a {
            Act::CalPrev => button(t!("Предыдущий месяц", "Previous month", pt: "Mês anterior", es: "Mes anterior", zh: "上个月", tw: "上個月")),
            Act::CalNext => button(t!("Следующий месяц", "Next month", pt: "Próximo mês", es: "Mes siguiente", zh: "下个月", tw: "下個月")),
            Act::CalToday => button(t!("Сегодня", "Today", pt: "Hoje", es: "Hoy", zh: "今天", tw: "今天")),
            Act::CalDay(d) => Some((Role::Line, day(d), String::new(), State::None)),
            Act::RemEvery => {
                let value = match every_label(REM_EVERY.get()) {
                    "" => t!("Один раз", "Once", pt: "Uma vez", es: "Una vez", zh: "一次", tw: "一次"),
                    s => s,
                };
                Some((Role::Choice, t!("Повтор", "Repeat", pt: "Repetição", es: "Repetición", zh: "重复", tw: "重複").into(), value.into(), State::None))
            }
            Act::RemAdd => button(t!("Добавить напоминание", "Add a reminder", pt: "Adicionar lembrete", es: "Añadir recordatorio", zh: "添加提醒", tw: "新增提醒")),
            Act::RemTime(_) => button(t!("Время напоминания", "Reminder time", pt: "Hora do lembrete", es: "Hora del recordatorio", zh: "提醒时间", tw: "提醒時間")),
            Act::RemDel(i) => button(tf!("Удалить напоминание: {}", "Delete the reminder {}", pt: "Excluir o lembrete {}", es: "Eliminar el recordatorio {}",
                zh: "删除提醒 {}", tw: "刪除提醒 {}", self.page.reminders.0.get(i)?.text)),
            Act::NoteOpen(id) => note(id).map(|n| (Role::Line, n.app.clone(), n.text.clone(), State::None)),
            Act::Note(id) => button(tf!("Убрать уведомление: {}", "Dismiss the notification from {}", pt: "Dispensar a notificação de {}",
                es: "Descartar la notificación de {}", zh: "清除 {} 的通知", tw: "清除 {} 的通知", note(id)?.app)),
            _ => button(t!("Очистить все уведомления", "Clear all notifications", pt: "Limpar todas as notificações", es: "Borrar todas las notificaciones",
                zh: "清除所有通知", tw: "清除所有通知")),
        }
    }

    unsafe fn start(&self, a: Act) -> Option<Told> {
        match a {
            Act::App(i) => Some((Role::Line, self.apps.get(i)?.clone(), String::new(), State::None)),
            Act::Fav(i) => button(lock_apps().get(i)?.name.clone()),
            Act::PinItem(i) => match lock_pins().items.get(i).cloned()? {
                crate::start_pins::StartItem::App(path) => button(pin_name(&path)),
                crate::start_pins::StartItem::Group { name, apps } => {
                    let value = tf!("группа, приложений: {}", "group, apps: {}", pt: "grupo, apps: {}", es: "grupo, aplicaciones: {}", zh: "组，应用数：{}", tw: "群組，應用程式數：{}", apps.len());
                    Some((Role::Button, name, value, State::None))
                }
            },
            Act::PinGroupMember(j) => button(pin_name(open_group_snapshot()?.2.get(j)?)),
            Act::PinGroupTitle => Some((Role::Button, open_group_snapshot()?.1, t!("название группы", "group name", pt: "nome do grupo",
                es: "nombre del grupo", zh: "组名称", tw: "群組名稱").into(), State::None)),
            Act::StartLetter(i) => button(self.letters[0].get(i)?.clone()),
            Act::JumpLetter(i) => button(self.letters[1].get(i)?.clone()),
            Act::LetterHeader(i) => Some((Role::Button, self.letters[2].get(i)?.clone(),
                t!("выбрать букву", "choose a letter", pt: "escolher uma letra", es: "elegir una letra", zh: "选择字母", tw: "選擇字母").into(), State::None)),
            Act::Power(p) => button(power_face(p).1),
            Act::PowerMenu => button(t!("Другие способы завершения", "More power options", pt: "Mais opções de energia", es: "Más opciones de energía", zh: "更多电源选项", tw: "更多電源選項")),
            Act::PowerGo(p) => button(tf!("Да, {}", "Yes, {}", pt: "Sim, {}", es: "Sí, {}", zh: "是，{}", tw: "是，{}", power_face(p).1)),
            Act::PowerNo => button(t!("Отмена", "Cancel", pt: "Cancelar", es: "Cancelar", zh: "取消", tw: "取消")),
            Act::Keyboard => button(crate::popups::tip_text(crate::KEYB)),
            Act::Store => button(t!("Магазин модов", "Mod store", pt: "Loja de mods", es: "Tienda de mods", zh: "模组商店", tw: "模組商店")),
            Act::Link(i) => {
                let &(_, ru, en, ja, pt, zh, _) = i18n::style::START_LINKS.get(i as usize)?;
                button(t!(ru, en, ja: ja, pt: pt, zh: zh))
            }
            _ => None,
        }
    }
}
