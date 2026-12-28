//! What a banner of Windows says, through UI Automation. Only for a banner on the screen: its process sleeps otherwise.

use super::rules::{self, Control};
use crate::notify_ui::model::Ask;
use windows::Win32::{Foundation::HWND as Hwnd, System::Com::*, UI::Accessibility::*};
use windows_core::Interface;

const SETTLE_MS: u64 = 600; // a further notification joins a banner that is up already: its texts take a moment

pub(super) unsafe fn automation() -> windows_core::Result<IUIAutomation> {
    let a: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
    if let Ok(a) = a.cast::<IUIAutomation2>() {
        let _ = a.SetConnectionTimeout(500); // never wait long for a process that hangs
        let _ = a.SetTransactionTimeout(500);
    }
    Ok(a)
}

struct Part { el: IUIAutomationElement, id: String, name: String, kind: UIA_CONTROLTYPE_ID }

unsafe fn parts(a: &IUIAutomation, root: &IUIAutomationElement) -> windows_core::Result<Vec<Part>> {
    let all = root.FindAll(TreeScope_Descendants, &a.CreateTrueCondition()?)?;
    (0..all.Length()?).map(|i| {
        let el = all.GetElement(i)?;
        Ok(Part { id: el.CurrentAutomationId()?.to_string(), name: el.CurrentName()?.to_string(), kind: el.CurrentControlType()?, el })
    }).collect()
}

/// One notification of a banner, and what in it can be pressed.
pub(super) struct Toast {
    el: IUIAutomationElement,
    title: String,
    message: String,
    title_el: Option<IUIAutomationElement>,
    buttons: Vec<Part>,
    send: Option<Part>,
    field: Option<Part>,
    close: Option<Part>,
    other: bool, // it has something our card cannot show: a list, two fields
}

pub(super) unsafe fn rect(el: &IUIAutomationElement) -> Option<[i32; 4]> {
    el.CurrentBoundingRectangle().ok().map(|r| [r.left, r.top, r.right, r.bottom])
}

unsafe fn press(el: &IUIAutomationElement) -> windows_core::Result<()> {
    el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke()
}

impl Toast {
    unsafe fn read(a: &IUIAutomation, el: IUIAutomationElement) -> windows_core::Result<Self> {
        let mut t = Self { title: String::new(), message: String::new(), title_el: None, buttons: Vec::new(), send: None, field: None, close: None, other: false, el };
        for p in parts(a, &t.el)? {
            match rules::control(&p.id, p.kind == UIA_ButtonControlTypeId, p.kind == UIA_EditControlTypeId, p.kind == UIA_ComboBoxControlTypeId) {
                Control::Send if t.send.is_none() => t.send = Some(p),
                Control::Button | Control::Send => t.buttons.push(p),
                Control::Field if t.field.is_none() => t.field = Some(p),
                Control::Field | Control::List => t.other = true,
                Control::Close => t.close = Some(p),
                Control::None if p.id == "Title" => (t.title, t.title_el) = (p.name, Some(p.el)),
                Control::None if p.id == "MessageText" => t.message = p.name,
                Control::None => {}
            }
        }
        Ok(t)
    }

    /// It is the notification with this title and text.
    pub(super) fn says(&self, title: &str, body: &str) -> bool {
        rules::same_note((&self.title, &self.message), (title, body))
    }

    pub(super) fn texts(&self) -> (String, String) {
        (self.title.clone(), self.message.clone())
    }

    pub(super) fn asks(&self) -> bool {
        self.other || self.field.is_some() || self.send.is_some() || !self.buttons.is_empty()
    }

    fn fits_card(&self) -> bool {
        !self.other && self.buttons.len() <= 5
    }

    pub(super) unsafe fn ask(&self, id: u64) -> windows_core::Result<Ask> {
        let mut ask = Ask { id, buttons: self.buttons.iter().map(|b| b.name.clone()).collect(), send: self.send.as_ref().map(|s| s.name.clone()).unwrap_or_default(), ..Ask::default() };
        if let Some(f) = &self.field {
            ask.hint = Some(f.name.clone());
            ask.text = f.el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?.CurrentValue()?.to_string();
            ask.typing = f.el.CurrentHasKeyboardFocus()?.as_bool();
            ask.caret = if ask.typing { caret(&f.el).unwrap_or(usize::MAX) } else { usize::MAX };
        } else {
            self.el.CurrentControlType()?; // an error once the notification is gone
        }
        Ok(ask)
    }

    pub(super) unsafe fn act(&self, act: super::Act) -> windows_core::Result<bool> {
        let part = match act {
            super::Act::Press(i) => self.buttons.get(i as usize),
            super::Act::Send => self.send.as_ref(),
            super::Act::Close => self.close.as_ref(),
            super::Act::Write => self.field.as_ref(),
        };
        let Some(part) = part else { return Ok(false) };
        if act == super::Act::Write {
            part.el.SetFocus()?;
        } else {
            let _ = windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
            press(&part.el)?;
        }
        Ok(true)
    }

    /// Where its picture may be: the notification's own rectangle and its title's.
    pub(super) unsafe fn frame(&self) -> Option<([i32; 4], [i32; 4])> {
        rect(&self.el).zip(rect(self.title_el.as_ref()?))
    }
}

/// How many characters stand before the caret.
unsafe fn caret(field: &IUIAutomationElement) -> windows_core::Result<usize> {
    let text = field.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)?;
    let (sel, before) = (text.GetSelection()?.GetElement(0)?, text.DocumentRange()?);
    before.MoveEndpointByRange(TextPatternRangeEndpoint_End, &sel, TextPatternRangeEndpoint_End)?;
    Ok(before.GetText(-1)?.to_string().chars().count())
}

/// The notifications the banner `w` shows.
pub(super) unsafe fn toasts(a: &IUIAutomation, w: super::HWND) -> windows_core::Result<Vec<Toast>> {
    let all = parts(a, &a.ElementFromHandle(Hwnd(w))?)?;
    all.into_iter().filter(|p| p.id == "NormalToastView").map(|p| Toast::read(a, p.el)).collect()
}

pub(super) enum Look {
    Plain(Vec<Toast>),
    /// Every question of the banner fits on our card.
    Cards(Vec<Toast>),
    /// Something in it can only be answered there: a list, a call with a view of its own.
    Native,
}

/// What the banner `w` shows, once it shows every one of `wanted` (title and text).
pub(super) unsafe fn look(w: super::HWND, wanted: &[(String, String)]) -> Look {
    let from = super::now_ms();
    let Ok(a) = automation() else { return Look::Plain(Vec::new()) };
    loop {
        let seen = toasts(&a, w).unwrap_or_default();
        if wanted.iter().all(|(t, b)| seen.iter().any(|s| s.says(t, b))) || super::now_ms() - from > SETTLE_MS {
            if seen.is_empty() && asks(&a, w) { return Look::Native; }
            return if !seen.iter().any(Toast::asks) { Look::Plain(seen) } else if seen.iter().all(Toast::fits_card) { Look::Cards(seen) } else { Look::Native };
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}

/// Whether a banner with a view of its own has a button or a field.
unsafe fn asks(a: &IUIAutomation, w: super::HWND) -> bool {
    a.ElementFromHandle(Hwnd(w)).and_then(|root| parts(a, &root)).unwrap_or_default().iter().any(|p| {
        !matches!(rules::control(&p.id, p.kind == UIA_ButtonControlTypeId, p.kind == UIA_EditControlTypeId, p.kind == UIA_ComboBoxControlTypeId), Control::None | Control::Close)
    })
}

/// Clicks the notification with this title.
pub(super) unsafe fn click(w: super::HWND, title: &str) -> bool {
    let run = || -> windows_core::Result<bool> {
        let a = automation()?;
        let Some(toast) = toasts(&a, w)?.into_iter().find(|t| rules::same_text(&t.title, title)) else { return Ok(false) };
        let _ = windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX); // the app comes to the front itself
        press(&toast.el)?;
        Ok(true)
    };
    run().unwrap_or(false)
}
