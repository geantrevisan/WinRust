//! Pure typed notification card model and action routing.

use std::path::PathBuf;

pub(crate) const MAX_VISIBLE: usize = 4;
pub(crate) const MAX_PENDING: usize = 20;
pub(crate) const DEFAULT_TIMEOUT_MS: u64 = 6000;
pub(crate) const SHOT_TIMEOUT_MS: u64 = 8000;

/// Typed notification origin. First-party providers carry exact IDs so stale cards never act on newer data.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ToastSource {
    App { notif_id: u32, aumid: String },
    ScreenshotAuto { capture_id: u64, copied: bool, w: i32, h: i32, has_bmp: bool },
    ScreenshotSaved { path: PathBuf, size: String, video: bool },
    LowBattery { pct: i32 },
    Reminder,
    TrayBalloon,
}

impl ToastSource {
    pub(crate) fn is_screenshot(&self) -> bool {
        matches!(self, Self::ScreenshotAuto { .. } | Self::ScreenshotSaved { .. })
    }

    pub(crate) fn capture_id(&self) -> Option<u64> {
        match self {
            Self::ScreenshotAuto { capture_id, .. } => Some(*capture_id),
            _ => None,
        }
    }
}

/// Action buttons and card click targets. Replies and buttons of other programs are only what they offer, never made up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardAction {
    OpenCard,
    OpenApp,
    EditShot,
    RetryCopy,
    CopySaved,
    OpenFolder,
    ToggleExpand,
    Dismiss,
    /// The app's own: its reply field, the button beside it, and its other buttons by their place.
    Write,
    Send,
    Press(u8),
}

/// What a notification asks for, as the banner of Windows shows it right now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ask {
    pub(crate) id: u64,
    pub(crate) buttons: Vec<String>,
    pub(crate) hint: Option<String>, // there is a field to write in, and this is what it says while empty
    pub(crate) send: String,
    pub(crate) text: String,
    pub(crate) typing: bool,
    pub(crate) caret: usize, // characters before the caret, usize::MAX = at the end
}

/// A square picture (0x00RRGGBB) that a notification brought: who wrote, or the site's icon.
#[derive(Clone, Debug)]
pub(crate) struct Picture(pub(crate) std::sync::Arc<(i32, Vec<u32>)>);

impl Picture {
    pub(crate) fn new(side: i32, px: Vec<u32>) -> Self { Self(std::sync::Arc::new((side, px))) }
}

/// One live notification card in the stack.
#[derive(Clone, Debug)]
pub(crate) struct ToastCard {
    pub(crate) uid: u64,
    pub(crate) source: ToastSource,
    pub(crate) app: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) time: String,
    pub(crate) expanded: bool,
    pub(crate) timeout_ms: u64,
    pub(crate) remaining_ms: f32,
    pub(crate) leaving: bool,
    pub(crate) closed: bool, // sent away by hand or done with: the pointer over it does not bring it back
    pub(crate) hovered: bool,
    pub(crate) feedback: Option<String>,
    pub(crate) ask: Option<Ask>,
    pub(crate) picture: Option<Picture>,
    pub(crate) through: bool, // it comes while "Do not disturb" is on too
}

impl ToastCard {
    pub(crate) fn new(source: ToastSource, app: String, title: String, body: String, time: String, timeout_ms: u64) -> Self {
        let timeout_ms = timeout_ms.max(1000);
        Self { uid: 0, source, app, title, body, time, expanded: false, timeout_ms, remaining_ms: timeout_ms as f32, leaving: false, closed: false, hovered: false, feedback: None, ask: None, picture: None, through: false }
    }

    /// It goes and stays away. A card whose time ran out goes too, but the pointer can still catch that one.
    pub(crate) fn close(&mut self) {
        (self.leaving, self.closed, self.hovered) = (true, true, false);
    }

    /// Its time does not run: the pointer is on it, or it can still be answered (Windows decides how long).
    pub(crate) fn held(&self) -> bool {
        self.hovered || self.ask.is_some()
    }

    pub(crate) fn can_expand(&self) -> bool {
        self.body.chars().count() > 80 || self.body.contains('\n')
    }
}

/// Returns the ordered pill actions shown on `card` (excluding the always-present close glyph).
pub(crate) fn actions_for(card: &ToastCard) -> Vec<CardAction> {
    let mut out = Vec::new();
    match &card.source {
        ToastSource::App { aumid, .. } => {
            if let Some(ask) = &card.ask {
                if ask.hint.is_some() { out.push(CardAction::Write); }
                if !ask.send.is_empty() { out.push(CardAction::Send); }
                out.extend((0..ask.buttons.len() as u8).map(CardAction::Press));
            } else if !aumid.is_empty() {
                out.push(CardAction::OpenApp);
            }
            if card.can_expand() {
                out.push(CardAction::ToggleExpand);
            }
        }
        ToastSource::ScreenshotAuto { copied, has_bmp, .. } => {
            if *has_bmp && !*copied {
                out.push(CardAction::RetryCopy);
            }
            if *has_bmp {
                out.push(CardAction::EditShot);
            }
        }
        ToastSource::ScreenshotSaved { video, .. } => {
            if !*video {
                out.push(CardAction::CopySaved);
            }
            out.push(CardAction::EditShot);
            out.push(CardAction::OpenFolder);
        }
        ToastSource::LowBattery { .. } | ToastSource::Reminder | ToastSource::TrayBalloon => {
            if card.can_expand() {
                out.push(CardAction::ToggleExpand);
            }
        }
    }
    out
}
