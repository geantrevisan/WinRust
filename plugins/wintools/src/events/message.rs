//! The text of an event, as its publisher words it.
use super::Evt;
use crate::gui::{from_w, w};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::EventLog::*;

/// The publishers asked so far: opening one for every event is slow.
#[derive(Default)]
pub(super) struct Publishers(HashMap<String, EVT_HANDLE>);

impl Drop for Publishers {
    fn drop(&mut self) {
        for &meta in self.0.values().filter(|&&m| m != 0) {
            unsafe { EvtClose(meta) };
        }
    }
}

/// The publisher's text for the event, empty when it has none.
pub(super) fn said<'a>(e: &'a Evt, publishers: &mut Publishers) -> &'a str {
    e.said.get_or_init(|| unsafe {
        let meta = *publishers.0.entry(e.provider.clone()).or_insert_with(|| EvtOpenPublisherMetadata(0, w(&e.provider).as_ptr(), null(), 0, 0));
        if meta == 0 {
            return String::new();
        }
        let mut used = 0;
        EvtFormatMessage(meta, e.h, 0, 0, null(), EvtFormatMessageEvent, 0, null_mut(), &mut used);
        let mut b = vec![0u16; used as usize + 1];
        let ok = used > 0 && EvtFormatMessage(meta, e.h, 0, 0, null(), EvtFormatMessageEvent, b.len() as u32, b.as_mut_ptr(), &mut used) != 0;
        if ok { from_w(&b) } else { String::new() }
    })
}

/// What the lower box shows: the text and the raw XML; only the XML when there is no text.
pub(super) fn message(e: &Evt) -> String {
    match said(e, &mut Publishers::default()) {
        "" => lines(&e.xml),
        text => format!("{text}\n\n{}", lines(&e.xml)),
    }
}

/// The XML, which comes in one line, with an element per line, two spaces deeper inside another.
fn lines(xml: &str) -> String {
    let (mut out, mut depth) = (String::with_capacity(xml.len() * 2), 0usize);
    for (i, part) in xml.split("><").enumerate() {
        let closes = part.trim_start_matches('<').starts_with('/');
        depth = depth.saturating_sub(closes as usize);
        if i > 0 {
            out += &format!(">\n{}<", "  ".repeat(depth));
        }
        out += part;
        // <a/> and <a>text</a> hold nothing more
        if !closes && !part.trim_end_matches('>').ends_with('/') && !part.contains("</") {
            depth += 1;
        }
    }
    out
}

#[test]
fn an_element_per_line_and_nothing_lost() {
    let xml = "<Event><System><Provider Name='a>b'/><Level>4</Level></System><EventData><Data Name='x'></Data></EventData></Event>";
    let shown = lines(xml);
    assert_eq!(shown, "<Event>\n  <System>\n    <Provider Name='a>b'/>\n    <Level>4</Level>\n  </System>\n  <EventData>\n    <Data Name='x'>\n    </Data>\n  </EventData>\n</Event>");
    assert_eq!(shown.split('\n').map(str::trim_start).collect::<String>(), xml);
    assert_eq!((lines(""), lines("text")), (String::new(), "text".into()));
}
