//! The meters of the menu bar: processor, memory, video card, disks and network traffic. Each is switched on by itself; its
//! panel (`panel`: the pointer rests on the meter, or a click) shows the last minute and the apps that use most.

use super::*;
use std::collections::VecDeque;

mod model;
mod paint;
pub(super) mod panel;
pub(super) mod strip;
mod worker;
pub(crate) use model::Meter;

/// The readings of the last minute, newest last.
#[derive(Default)]
struct Past {
    at: u64,
    cpu: (u64, u64),
    net: widgets::Rates,
    traffic: (u64, u64),
    samples: [VecDeque<f32>; 5],
}

thread_local! {
    static PAST: RefCell<Past> = RefCell::new(Past::default());
}

pub(super) fn switch(m: Meter) -> Opt {
    match m {
        Meter::Cpu => Opt::MenuBarCpu,
        Meter::Memory => Opt::MenuBarMem,
        Meter::Gpu => Opt::MenuBarGpu,
        Meter::Disk => Opt::MenuBarDisk,
        Meter::Traffic => Opt::MenuBarTraffic,
    }
}

pub(super) fn name(m: Meter) -> &'static str {
    match m {
        Meter::Cpu => t!("Процессор", "Processor", pt: "Processador", es: "Procesador", zh: "处理器", tw: "處理器"),
        Meter::Memory => t!("Память", "Memory", pt: "Memória", es: "Memoria", zh: "内存", tw: "記憶體"),
        Meter::Gpu => t!("Видеокарта", "Video card", pt: "Placa de vídeo", es: "Tarjeta gráfica", zh: "显卡", tw: "顯示卡"),
        Meter::Disk => t!("Диск", "Disk", pt: "Disco", es: "Disco", zh: "磁盘", tw: "磁碟"),
        Meter::Traffic => t!("Трафик сети", "Network traffic", pt: "Tráfego de rede", es: "Tráfico de red", zh: "网络流量", tw: "網路流量"),
    }
}

/// The word before the number on the bar; the traffic's arrows need none.
pub(super) fn tag(m: Meter) -> &'static str {
    match m {
        Meter::Cpu => "CPU",
        Meter::Memory => "RAM",
        Meter::Gpu => "GPU",
        Meter::Disk => t!("Диск", "Disk", pt: "Disco", es: "Disco", zh: "磁盘", tw: "磁碟"),
        Meter::Traffic => "",
    }
}

/// Reads the meters that are switched on, once a second however often it is asked.
pub(super) fn tick() {
    let now = unsafe { now_ms() };
    let on = Meter::ALL.map(|m| opt(switch(m)) != 0);
    PAST.with_borrow_mut(|p| {
        if !on.contains(&true) || now.saturating_sub(p.at) < 900 { return; }
        p.at = now;
        let note = |m: Meter, v: f32, all: &mut [VecDeque<f32>; 5]| {
            let s = &mut all[m as usize];
            s.push_back(v);
            if s.len() > model::HISTORY { s.pop_front(); }
        };
        if on[Meter::Cpu as usize] {
            let t = widgets::cpu_times();
            let was = std::mem::replace(&mut p.cpu, t);
            if was.1 > 0 { note(Meter::Cpu, widgets::busy(was, t) as f32, &mut p.samples); }
        }
        if on[Meter::Memory as usize] { note(Meter::Memory, widgets::mem_load() as f32, &mut p.samples); }
        if on[Meter::Gpu as usize] { note(Meter::Gpu, widgets::gpu_load() as f32, &mut p.samples); }
        if on[Meter::Disk as usize] { note(Meter::Disk, widgets::disks().busy as f32, &mut p.samples); }
        if on[Meter::Traffic as usize] {
            p.traffic = widgets::rates(&mut p.net, widgets::net_octets()).unwrap_or_default();
            note(Meter::Traffic, (p.traffic.0 + p.traffic.1) as f32, &mut p.samples);
        }
    });
    unsafe { panel::refresh(); }
}

/// The meter's text on the bar, without its tag.
pub(super) fn reading(m: Meter) -> String {
    PAST.with_borrow(|p| match m {
        Meter::Traffic => widgets::traffic(p.traffic),
        _ => p.samples[m as usize].back().map_or("–".into(), |v| format!("{v:.0}%")),
    })
}

/// The widest `reading` gets: the bar must not shift with every digit.
pub(super) fn widest(m: Meter) -> &'static str {
    if m == Meter::Traffic { "↓999K ↑999K" } else { "100%" }
}

/// The last `n` readings as heights of 0..100.
pub(super) fn trail(m: Meter, n: usize) -> Vec<u8> {
    PAST.with_borrow(|p| {
        let s = &p.samples[m as usize];
        let last: Vec<f32> = s.iter().skip(s.len().saturating_sub(n)).copied().collect();
        model::heights(&last, m != Meter::Traffic)
    })
}

/// The line under the panel's title: the amounts behind the percent.
fn detail(m: Meter) -> String {
    match m {
        Meter::Memory => {
            let (total, free) = widgets::memory();
            tf!("{} из {}", "{} of {}", pt: "{} de {}", es: "{} de {}", zh: "{} / {}", tw: "{} / {}", model::size((total - free) as f64), model::size(total as f64))
        }
        Meter::Disk => {
            let d = widgets::disks();
            tf!("Чтение {} · запись {}", "Reading {} · writing {}", pt: "Lendo {} · gravando {}", es: "Leyendo {} · escribiendo {}", zh: "读取 {} · 写入 {}", tw: "讀取 {} · 寫入 {}",
                model::speed(d.read as f64), model::speed(d.written as f64))
        }
        Meter::Traffic => {
            let (down, up) = PAST.with_borrow(|p| p.traffic);
            tf!("Приём {} · отправка {}", "Down {} · up {}", pt: "Recebendo {} · enviando {}", es: "Bajada {} · subida {}", zh: "下载 {} · 上传 {}", tw: "下載 {} · 上傳 {}",
                model::speed(down as f64), model::speed(up as f64))
        }
        Meter::Cpu | Meter::Gpu => t!("Последняя минута", "The last minute", pt: "Último minuto", es: "Último minuto", zh: "最近一分钟", tw: "最近一分鐘").to_string(),
    }
}
