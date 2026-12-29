//! Unified, adaptive, theme-aware notification cards for topbar.
//! Keeps provider state separate from layout, animation, rendering, and the Win32 host window.
//!
//! Buttons and the reply field of other programs' notifications come from the banner Windows holds (`native_toast/live.rs`);
//! nothing is made up for a program that offers none.
//!
//! Deferred scope / known limitations for future contributors:
//! - Once Windows' banner is gone (its time is a Windows setting) a card has no buttons of the app any more.
//! - Remaining client-specific Discord compatibility differences (e.g., Phoenix `LocalServer32` path mismatch).
//! - Advanced provider integrations (e.g., Discord RPC, KDE Connect cooperative reply pipes).

use super::*;

pub(crate) mod anim;
mod api;
pub(crate) mod native;
pub(crate) mod app_icon;
mod cache;
mod card;
pub(crate) mod draw;
pub(crate) mod icons;
pub(crate) mod liquid;
mod liquid_draw;
mod input;
pub(crate) mod measure;
pub(crate) mod model;
pub(crate) mod place;
pub(crate) mod queue;
mod reply;
pub(crate) mod spring;
pub(crate) mod swipe;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod close_tests;
#[cfg(feature = "notify-preview")]
pub(crate) mod preview;
#[cfg(feature = "notify-preview")]
mod preview_export;
#[cfg(feature = "notify-preview")]
mod preview_v5;
#[cfg(feature = "notify-preview")]
mod preview_bench;
#[cfg(feature = "notify-preview")]
mod preview_v5_4;
mod wnd;
mod wnd_sync;

pub(crate) use api::{
    apply_activate_result, drain_and_show, enqueue, filetime_hms, flush_pending, on_destroy, on_fullscreen,
    on_quiet_changed, on_theme_changed, prune_toast_meta, push_shot_auto, push_shot_saved,
    record_toast_meta, remove_shot_auto, split_toast_parts, toast_texts, update_shot_auto_copied,
};
pub(crate) use model::{ToastCard, ToastSource};
