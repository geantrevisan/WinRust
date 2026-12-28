//! The page "Crashes and hangs": the faults on the left, the picked one in words on the right. The painting is in
//! `draw::fault_view`.
use super::*;
use crate::faults::{self, Fault, Story, What};

/// The bars of the strip on top: a day each.
pub const DAYS: usize = 30;

/// The four counters: programs that crashed, froze, leaked, and the computer itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FaultKind {
    Crash,
    Hang,
    Leak,
    System,
}

impl FaultKind {
    pub const ALL: [FaultKind; 4] = [FaultKind::Crash, FaultKind::Hang, FaultKind::Leak, FaultKind::System];

    pub fn of(f: &Fault) -> FaultKind {
        match f.what {
            What::Crash { .. } => FaultKind::Crash,
            What::Hang { .. } | What::Stuck { .. } => FaultKind::Hang,
            What::Leak { .. } => FaultKind::Leak,
            What::PowerLoss { .. } | What::Display { .. } => FaultKind::System,
        }
    }
}

/// A block of the explanation: a heading and its text.
#[derive(Clone)]
pub struct Block {
    pub r: R,
    pub head: &'static str,
    pub text: String,
}

/// The list as it is in the window (before scrolling), the explanation from its own top.
#[derive(Clone, Default)]
pub struct FaultLay {
    pub strip: R,
    pub list: R,
    pub rows: Vec<R>,
    pub list_height: i32,
    pub detail: R,
    pub copy: R,
    pub folder: R,
    pub blocks: Vec<Block>,
    /// The names and values of the traces, then the methods a .NET program went through.
    pub facts: Vec<(R, String, String)>,
    pub stack: Vec<(R, String)>,
    pub facts_card: R,
    pub story: Option<Rc<Story>>,
    pub detail_h: i32,
}

pub fn copy_text() -> &'static str {
    t!("Скопировать отчёт", "Copy report", pt: "Copiar relatório", es: "Copiar informe", zh: "复制报告", tw: "複製報告")
}

pub fn folder_text() -> &'static str {
    t!("Показать файл", "Show the file", pt: "Mostrar arquivo", es: "Mostrar archivo", zh: "显示文件", tw: "顯示檔案")
}

/// The picked fault: the newest one until the user picks another.
pub fn picked<'a>(all: &'a [Fault], sel: Option<&str>) -> Option<(usize, &'a Fault)> {
    all.iter().enumerate().find(|f| sel == Some(f.1.key().as_str())).or_else(|| all.iter().enumerate().next())
}

impl FaultLay {
    pub(super) fn new(g: &G, d: &Data, sel: Option<&str>, body: R) -> FaultLay {
        let (pad, gap) = (g.px(20.0), g.px(12.0));
        let strip = R::new(body.l + pad, body.t + g.px(16.0), body.r - pad, body.t + g.px(16.0) + g.px(92.0));
        let top = strip.b + gap;
        let list_w = g.px(300.0).min((strip.w() - gap) * 2 / 5);
        let list = R::new(strip.l, top, strip.l + list_w, body.b - g.px(16.0));
        let detail = R::new(list.r + gap, top, strip.r, list.b);
        let mut lay = FaultLay { strip, list, detail, ..Default::default() };
        let all = d.faults.as_deref().unwrap_or_default();
        let h = g.px(58.0);
        lay.rows = (0..all.len() as i32).map(|i| R::new(list.l + g.px(6.0), list.t + g.px(6.0) + i * h, list.r - g.px(6.0), list.t + g.px(6.0) + (i + 1) * h)).collect();
        lay.list_height = lay.rows.last().map_or(0, |r| r.b - list.t + g.px(6.0));
        let Some((_, f)) = picked(all, sel) else { return lay };
        // the head: the name and the two buttons; then the explanation, card under card
        let (l, r) = (detail.l + g.px(18.0), detail.r - g.px(18.0));
        let by = detail.t + g.px(64.0);
        let bw = |text: &str| g.text_w(text, Font::Ui) + g.px(44.0);
        lay.copy = R::new(l, by, l + bw(copy_text()), by + g.px(32.0));
        if !f.path.is_empty() {
            let x = lay.copy.r + g.px(8.0);
            lay.folder = R::new(x, by, x + bw(folder_text()), by + g.px(32.0));
        }
        let story = faults::story(f);
        let mut y = by + g.px(48.0);
        for (head, text) in [
            (t!("Что произошло", "What happened", pt: "O que aconteceu", es: "Qué pasó", zh: "发生了什么", tw: "發生了什麼"), &story.what),
            (t!("Вероятная причина", "Likely cause", pt: "Causa provável", es: "Causa probable", zh: "可能的原因", tw: "可能的原因"), &story.why),
            (t!("Что делать", "What to do", pt: "O que fazer", es: "Qué hacer", zh: "怎么办", tw: "怎麼辦"), &story.fix),
        ] {
            let th = g.wrap_h(text, Font::Ui, r - l - g.px(28.0));
            lay.blocks.push(Block { r: R::new(l, y, r, y + th + g.px(48.0)), head, text: text.clone() });
            y += th + g.px(58.0);
        }
        let from = y;
        y += g.px(12.0);
        for (k, v) in faults::details(f) {
            let vh = g.wrap_h(&v, Font::Small, r - l - g.px(28.0) - g.px(96.0)).max(g.px(16.0));
            lay.facts.push((R::new(l + g.px(14.0), y, r - g.px(14.0), y + vh), k.into(), v));
            y += vh + g.px(6.0);
        }
        if let What::Crash { managed: Some(m), .. } = &f.what {
            y += g.px(6.0);
            for line in m.stack.iter().take(20) {
                let vh = g.wrap_h(line, Font::Small, r - l - g.px(28.0));
                lay.stack.push((R::new(l + g.px(14.0), y, r - g.px(14.0), y + vh), line.clone()));
                y += vh + g.px(3.0);
            }
        }
        lay.facts_card = R::new(l, from, r, y + g.px(8.0));
        lay.story = Some(Rc::new(story));
        lay.detail_h = lay.facts_card.b + g.px(18.0) - detail.t;
        lay
    }

    pub(super) fn hit(&self, x: i32, y: i32, list: i32, detail: i32) -> Hit {
        if self.list.contains(x, y) {
            return self.rows.iter().position(|r| r.contains(x, y + list)).map_or(Hit::None, Hit::Fault);
        }
        if self.detail.contains(x, y) {
            if self.copy.contains(x, y + detail) {
                return Hit::FaultCopy;
            }
            if self.folder.contains(x, y + detail) {
                return Hit::FaultFolder;
            }
        }
        Hit::None
    }

}

impl App {
    /// Reads the event log on a thread of its own.
    pub fn load_faults(&self) {
        let (tx, hwnd) = (self.fault_read.0.clone(), self.win.handle.hwnd().map_or(0, |h| h as usize));
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = tx.send(faults::read());
            unsafe { PostMessageW(hwnd as _, FAULTS_READ, 0, 0) };
        });
    }

    pub fn on_faults_read(&self) {
        while let Ok(all) = self.fault_read.1.try_recv() {
            self.data.borrow_mut().faults = Some(all);
        }
        self.invalidate();
    }

    pub(super) fn on_fault(&self, hit: Hit) {
        let pick = |i: Option<usize>| {
            let (d, ui) = (self.data.borrow(), self.ui.borrow());
            let all = d.faults.as_deref().unwrap_or_default();
            match i {
                Some(i) => all.get(i).cloned(),
                None => picked(all, ui.fault_sel.as_deref()).map(|f| f.1.clone()),
            }
        };
        match hit {
            Hit::Fault(i) => {
                if let Some(f) = pick(Some(i)) {
                    let mut ui = self.ui.borrow_mut();
                    ui.fault_sel = Some(f.key());
                    ui.fault_scroll = 0.0;
                }
            }
            Hit::FaultCopy => {
                if let Some(f) = pick(None) {
                    nwg::Clipboard::set_data_text(&self.win, &faults::report(&f).replace('\n', "\r\n"));
                    self.toast(t!("Отчёт скопирован", "Report copied", pt: "Relatório copiado", es: "Informe copiado", zh: "报告已复制", tw: "報告已複製"));
                }
            }
            Hit::FaultFolder => {
                if let Some(f) = pick(None) {
                    winrust_common::reveal(&f.path);
                }
            }
            _ => {}
        }
    }

    /// Up and Down walk the list, the page keys move the explanation.
    pub(super) fn fault_key(&self, vk: i32) {
        let n = self.data.borrow().faults.as_ref().map_or(0, Vec::len);
        let cur = {
            let (d, ui) = (self.data.borrow(), self.ui.borrow());
            picked(d.faults.as_deref().unwrap_or_default(), ui.fault_sel.as_deref()).map_or(0, |p| p.0)
        };
        let to = match vk {
            VK_DOWN => cur + 1,
            VK_UP => cur.saturating_sub(1),
            VK_HOME => 0,
            VK_END => n.saturating_sub(1),
            VK_F5 => return self.load_faults(),
            VK_NEXT | VK_PRIOR => {
                self.ui.borrow_mut().fault_scroll += if vk == VK_NEXT { 200.0 } else { -200.0 } * self.scale;
                return self.invalidate();
            }
            _ => return,
        };
        if to < n {
            self.on_fault(Hit::Fault(to));
            let mut ui = self.ui.borrow_mut();
            if let Some((r, list)) = ui.lay.as_ref().and_then(|l| Some((*l.faults.rows.get(to)?, l.faults.list))) {
                let (top, bottom) = ((r.t - list.t) as f64, (r.b - list.b) as f64);
                ui.scroll = ui.scroll.min(top).max(bottom);
            }
        }
        self.invalidate();
    }
}
