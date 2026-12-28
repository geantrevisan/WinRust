//! The right click on a meter: how this one looks. What is changed step by step (its size) opens the menu again.

use super::*;
use super::menus::{below_line, changed, row, show, tick};
use winrust_common::meter_look::{Field, Looks};

unsafe fn change(f: impl FnOnce(&mut Looks)) {
    let mut l = meters::strip::looks();
    f(&mut l);
    meters::strip::save(l);
    changed();
}

pub(crate) fn shows() -> [&'static str; 3] {
    [
        t!("Только число", "Number only", pt: "Só o número", es: "Solo el número", zh: "仅数字", tw: "僅數字"),
        t!("Только график", "Graph only", pt: "Só o gráfico", es: "Solo el gráfico", zh: "仅图表", tw: "僅圖表"),
        t!("Число и график", "Number and graph", pt: "Número e gráfico", es: "Número y gráfico", zh: "数字和图表", tw: "數字和圖表"),
    ]
}

fn kinds() -> [&'static str; 5] {
    [
        t!("График: столбики", "Graph: bars", pt: "Gráfico: barras", es: "Gráfico: barras", zh: "图表：柱形", tw: "圖表：長條"),
        t!("График: линия", "Graph: line", pt: "Gráfico: linha", es: "Gráfico: línea", zh: "图表：折线", tw: "圖表：折線"),
        t!("График: заливка", "Graph: filled line", pt: "Gráfico: linha preenchida", es: "Gráfico: línea rellena", zh: "图表：面积", tw: "圖表：面積"),
        t!("График: кольцо", "Graph: ring", pt: "Gráfico: anel", es: "Gráfico: anillo", zh: "图表：圆环", tw: "圖表：圓環"),
        t!("График: уровень", "Graph: level", pt: "Gráfico: coluna", es: "Gráfico: nivel", zh: "图表：液位", tw: "圖表：水位"),
    ]
}

pub(super) unsafe fn open(m: Meter, x: i32) {
    let l = meters::strip::looks();
    let me = Some(m as usize);
    let get = |f| l.get(me, f);
    let set = move |f: Field, v: u32| -> Box<dyn FnOnce()> { Box::new(move || unsafe { change(|l| l.set(me, f, Some(v))) }) };
    let mut head = fly::MItem::new(meters::name(m));
    head.head = true;
    let mut v: Vec<(fly::MItem, Box<dyn FnOnce()>)> = vec![(head, Box::new(|| {}))];
    for (i, s) in shows().into_iter().enumerate() { v.push(tick(s, get(Field::Show) == i as u32, set(Field::Show, i as u32))); }
    if !meters::tag(m).is_empty() {
        let on = get(Field::Tag);
        v.push(below_line(tick(&tf!("Название «{}»", "Name “{}”", pt: "Nome “{}”", es: "Nombre «{}»", zh: "名称“{}”", tw: "名稱「{}」", meters::tag(m)), on != 0, set(Field::Tag, 1 - on))));
    }
    let step = move |label: &str, by: &'static [(Field, i32)]| row(label, move || unsafe {
        change(|l| for &(f, d) in by { let v = f.moved(l.get(me, f), d); l.set(me, f, Some(v)); });
        open(m, x);
    });
    v.push(below_line(step(t!("Крупнее", "Larger", pt: "Aumentar", es: "Más grande", zh: "放大", tw: "放大"), &[(Field::Text, 10), (Field::Height, 6)])));
    v.push(step(t!("Мельче", "Smaller", pt: "Diminuir", es: "Más pequeño", zh: "缩小", tw: "縮小"), &[(Field::Text, -10), (Field::Height, -6)]));
    if get(Field::Show) != 0 {
        v.push(step(t!("График шире", "Wider graph", pt: "Gráfico mais largo", es: "Gráfico más ancho", zh: "图表加宽", tw: "圖表加寬"), &[(Field::Width, 8)]));
        v.push(step(t!("График уже", "Narrower graph", pt: "Gráfico mais estreito", es: "Gráfico más estrecho", zh: "图表变窄", tw: "圖表變窄"), &[(Field::Width, -8)]));
        for (i, s) in kinds().into_iter().enumerate() {
            let one = tick(s, get(Field::Kind) == i as u32, set(Field::Kind, i as u32));
            v.push(if i == 0 { below_line(one) } else { one });
        }
    }
    v.push(below_line(row(t!("Так же для всех показателей", "Use for all meters", pt: "Usar em todos os medidores", es: "Usar en todos los medidores", zh: "应用到所有指标", tw: "套用到所有指標"), move || unsafe { change(|l| l.spread(m as usize)) })));
    v.push(row(t!("Вернуть обычный вид", "Back to the usual look", pt: "Voltar ao visual padrão", es: "Volver al aspecto habitual", zh: "恢复默认外观", tw: "還原預設外觀"), move || unsafe { change(|l| l.clear(me)) }));
    v.push(row(t!("Убрать с панели", "Remove from the bar", pt: "Tirar da barra", es: "Quitar de la barra", zh: "从栏中移除", tw: "從列中移除"), move || unsafe { menus::switch_part(Part::Meter(m)) }));
    v.push(below_line(row(t!("Вся строка меню…", "The whole menu bar…", pt: "Barra do topo inteira…", es: "Toda la barra de menús…", zh: "整个菜单栏…", tw: "整個選單列…"), move || unsafe { menus::customize(x) })));
    show(x, v, true);
}
