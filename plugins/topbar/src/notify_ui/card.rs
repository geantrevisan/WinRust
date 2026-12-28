//! Offscreen card content painting (fonts, DIB wrapper, cached app logos, aligned pills, zero countdown chrome).

use super::*;
use super::draw::{CardTheme, RenderCard};
use super::icons::{action_label, argb, draw_glyph, draw_thumb, island_rrect, island_rrect_stroke, source_badge, BadgeGlyph};
use super::measure::{
    APP_ICON, BADGE_SIZE, CLOSE_BTN, GAP_META_TITLE, GAP_TITLE_BODY, ICON_GAP, PAD_TOP, PAD_X,
    TIME_CLOSE_GAP, TITLE_TIME_GAP, card_button_rects, shot_thumb_rect_measured,
};
use super::model::{CardAction, ToastSource};
use super::place::s;

pub(super) struct Dib {
    pub(super) dc: HDC,
    pub(super) bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub(super) w: i32,
    pub(super) h: i32,
}

impl Dib {
    pub(super) unsafe fn new(screen: HDC, w: i32, h: i32) -> Option<Self> {
        let (w, h) = (w.max(1), h.max(1));
        let dc = CreateCompatibleDC(screen);
        if dc.is_null() {
            return None;
        }
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..zeroed() };
        let mut bits: *mut std::ffi::c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            if !bmp.is_null() { DeleteObject(bmp); }
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bmp);
        let mut dib = Self { dc, bmp, old, bits: bits as *mut u32, w, h };
        dib.slice_mut().fill(0);
        Some(dib)
    }

    pub(super) unsafe fn slice(&self) -> &[u32] {
        std::slice::from_raw_parts(self.bits, (self.w * self.h) as usize)
    }

    pub(super) unsafe fn slice_mut(&mut self) -> &mut [u32] {
        std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

pub(crate) struct CardFonts {
    pub(crate) meta: HFONT,
    pub(crate) title: HFONT,
    pub(crate) body: HFONT,
    pub(crate) btn: HFONT,
}

impl CardFonts {
    pub(crate) unsafe fn new(scale: f32) -> Self {
        let face = wide(winrust_common::style::sans_face());
        let mk = |px: i32, wt: i32| CreateFontW(-(px as f32 * scale).round().max(8.0) as i32, 0, 0, 0, wt, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        Self { meta: mk(12, 500), title: mk(14, 600), body: mk(13, 400), btn: mk(12, 600) }
    }
}

impl Drop for CardFonts {
    fn drop(&mut self) {
        unsafe {
            for f in [self.meta, self.title, self.body, self.btn] {
                if !f.is_null() { DeleteObject(f); }
            }
        }
    }
}

/// The tile a card opens with, `part` of `tint` over the card.
unsafe fn draw_tile(dc: HDC, badge: RECT, tint: u32, part: f32, theme: &CardTheme, scale: f32) {
    let bx = (badge.right - badge.left) as f32;
    island_rrect(dc, badge.left as f32, badge.top as f32, bx, bx, if theme.square { 0.5 } else { 14.0 * scale }, argb(winrust_common::style::mix(theme.bg, tint, part), 255));
}

unsafe fn draw_badge(dc: HDC, glyph: BadgeGlyph, badge: RECT, tint: u32, theme: &CardTheme, scale: f32) {
    draw_tile(dc, badge, tint, if theme.light { 0.14 } else { 0.22 }, theme, scale);
    let gp = s(7, scale);
    draw_glyph(dc, glyph, RECT { left: badge.left + gp, top: badge.top + gp, right: badge.right - gp, bottom: badge.bottom - gp }, tint);
}

/// Vertical offset aligning lining digits' measured TrueType cap-height center with `DT_VCENTER` rect center.
unsafe fn cap_center_dy(dc: HDC) -> i32 {
    use windows_sys::Win32::Graphics::Gdi::{GetOutlineTextMetricsW, OUTLINETEXTMETRICW};
    let mut otm: OUTLINETEXTMETRICW = zeroed();
    otm.otmSize = size_of::<OUTLINETEXTMETRICW>() as u32;
    if GetOutlineTextMetricsW(dc, otm.otmSize, &mut otm) == 0 {
        return 0;
    }
    let tm = otm.otmTextMetrics;
    let cap_h = otm.otmsCapEmHeight as f32;
    if cap_h <= 0.0 || tm.tmHeight <= 0 {
        return 0;
    }
    // In DT_VCENTER, baseline sits at center + (tmAscent - tmHeight/2); cap center sits cap_h/2 above baseline.
    (tm.tmHeight as f32 * 0.5 - tm.tmAscent as f32 + cap_h * 0.5).round() as i32
}

/// Restores rounded-rect alpha over a GDI `StretchBlt` thumbnail region so corners stay AA and interior 100% opaque.
pub(super) unsafe fn stamp_rrect_alpha(dib: &mut Dib, r: RECT, radius: f32) {
    let (w, h, px) = (dib.w, dib.h, dib.slice_mut());
    let (x0, y0, x1, y1) = (r.left.max(0), r.top.max(0), r.right.min(w), r.bottom.min(h));
    let (hw, hh) = ((r.right - r.left) as f32 * 0.5, (r.bottom - r.top) as f32 * 0.5);
    let (cx, cy, rr) = (r.left as f32 + hw, r.top as f32 + hh, radius.max(0.0).min(hw).min(hh));
    for y in y0..y1 {
        let qy = ((y as f32 + 0.5) - cy).abs() - hh + rr;
        for x in x0..x1 {
            let qx = ((x as f32 + 0.5) - cx).abs() - hw + rr;
            let d = super::liquid::sd_from_q(qx, qy, rr);
            let a = (0.5 - d).clamp(0.0, 1.0);
            let p = &mut px[(y * w + x) as usize];
            if a <= 0.0 { *p = 0; } else if a >= 1.0 { *p |= 0xFF00_0000; } else {
                let ak = (a * 255.0).round() as u32;
                *p = ak << 24 | (((*p >> 16) & 255) * ak / 255) << 16 | (((*p >> 8) & 255) * ak / 255) << 8 | ((*p & 255) * ak / 255);
            }
        }
    }
}

pub(super) unsafe fn draw_card_content(dib: &mut Dib, item: &RenderCard<'_>, theme: &CardTheme, fonts: &CardFonts, scale: f32) -> bool {
    let tw = (item.target[2] - item.target[0]).max(2);
    let th = (item.target[3] - item.target[1]).max(2);
    let card = item.card;
    let m = item.measure;
    let pad_x = s(PAD_X, scale);
    let pad_top = s(PAD_TOP, scale);
    let d_pill = if theme.square { 0.5 } else { 14.0 * scale };
    let mix = winrust_common::style::mix;
    let soft_line = if theme.light { mix(theme.bg, theme.line, 0.42) } else { mix(theme.bg, theme.line, 0.56) };
    let translucent = theme.opacity < 75;
    let lift_ink = translucent && !theme.light;
    let dim_fg = if lift_ink { mix(theme.dim, theme.text, 0.78) } else { theme.dim };
    let btn_a = if translucent { 232 } else { 255 };
    SetBkMode(dib.dc, TRANSPARENT as i32);
    dib.slice_mut().fill(0);

    let (glyph, tint) = source_badge(&card.source, theme);
    let close_sz = s(CLOSE_BTN, scale);
    let close_y = s(PAD_TOP - 3, scale);
    let time_right = tw - pad_x + s(4, scale) - close_sz - s(TIME_CLOSE_GAP, scale);
    let min_hdr_x = pad_x + s(BADGE_SIZE, scale) + s(ICON_GAP, scale) + s(48, scale);
    let time_left = (time_right - m.time_w).max(min_hdr_x).min(time_right);

    // Draw cached app logo or vector badge onto the transparent premultiplied foreground DIB.
    let bx = s(BADGE_SIZE, scale);
    let badge = RECT { left: pad_x, top: pad_top, right: pad_x + bx, bottom: pad_top + bx };
    match item.app_icon.filter(|_| !card.source.is_screenshot()) {
        _ if card.picture.is_some() => super::reply::draw_picture(dib, badge, card.picture.as_ref().unwrap(), item.app_icon, theme, scale),
        Some(hicon) => {
            draw_tile(dib.dc, badge, theme.text, if theme.light { 0.06 } else { 0.09 }, theme, scale);
            let isz = s(APP_ICON, scale).min(bx);
            let (ix, iy) = (badge.left + (bx - isz) / 2, badge.top + (bx - isz) / 2);
            // the bar loads its icons at this size: drawn as they are, or smoothly scaled on a monitor with another DPI
            if !crate::mac::draw_icon_temp(dib.dc, hicon, ix as f32, iy as f32, isz as f32)
                && DrawIconEx(dib.dc, ix, iy, hicon, isz, isz, 0, null_mut(), 3 /* DI_NORMAL */) == 0 {
                draw_badge(dib.dc, glyph, badge, tint, theme, scale);
            }
        }
        None => draw_badge(dib.dc, glyph, badge, tint, theme, scale),
    }

    let _pm = winrust_common::dwrite::premultiplied_scope(true);
    winrust_common::dwrite::begin_text_frame(dib.dc, tw, th);
    // Align header timestamp and app label cap-height vertically to the dismiss glyph center via font metrics.
    SelectObject(dib.dc, fonts.meta);
    let meta_dy = cap_center_dy(dib.dc);
    let time_r = RECT { left: time_left, top: close_y + meta_dy, right: time_right, bottom: close_y + close_sz + meta_dy };
    winrust_common::dwrite::draw_text(dib.dc, &card.time, time_r, dim_fg, DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
    let hdr_gap = s(TITLE_TIME_GAP, scale);

    if card.source.is_screenshot() {
        let head_h = m.title_h.max(bx);
        let tx = pad_x + bx + s(ICON_GAP, scale);
        let ty = pad_top + (head_h - m.title_h) / 2; // one line stands in the middle of the tile
        SelectObject(dib.dc, fonts.title);
        let (title_text, title_color) = match card.feedback.as_deref() {
            Some(msg) if !msg.is_empty() => (msg, if lift_ink { mix(theme.bad, theme.text, 0.45) } else { theme.bad }),
            _ => (card.title.as_str(), theme.text),
        };
        winrust_common::dwrite::draw_text(dib.dc, title_text, RECT { left: tx, top: ty, right: (time_left - hdr_gap).max(tx + 1), bottom: pad_top + head_h }, title_color, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
        let tr_abs = shot_thumb_rect_measured([0, 0, tw, th], m.title_h, scale);
        let tr = RECT { left: tr_abs[0], top: tr_abs[1], right: tr_abs[2], bottom: tr_abs[3] };
        let video = matches!(card.source, ToastSource::ScreenshotSaved { video: true, .. });
        draw_thumb(dib.dc, tr, item.thumb, video, theme, scale);
        stamp_rrect_alpha(dib, tr, if theme.square { 0.25 } else { 7.0 * scale });
        if !card.body.is_empty() {
            SelectObject(dib.dc, fonts.body);
            let by = tr.top + (((tr.bottom - tr.top) - m.body_h) / 2).max(0);
            winrust_common::dwrite::draw_text(dib.dc, &card.body, RECT { left: tr.right + s(ICON_GAP, scale), top: by, right: tw - pad_x, bottom: (by + m.body_h).max(tr.bottom) }, dim_fg, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
        }
    } else {
        let tx = pad_x + s(BADGE_SIZE, scale) + s(ICON_GAP, scale);
        SelectObject(dib.dc, fonts.meta);
        let (hdr_text, hdr_color) = match card.feedback.as_deref() {
            Some(msg) if !msg.is_empty() => (msg, if lift_ink { mix(theme.bad, theme.text, 0.45) } else { theme.bad }),
            _ => (card.app.as_str(), dim_fg),
        };
        winrust_common::dwrite::draw_text(dib.dc, hdr_text, RECT { left: tx, top: close_y + meta_dy, right: (time_left - hdr_gap).max(tx + 1), bottom: close_y + close_sz + meta_dy }, hdr_color, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
        let title_y = pad_top + m.meta_h + s(GAP_META_TITLE, scale);
        SelectObject(dib.dc, fonts.title);
        winrust_common::dwrite::draw_text(dib.dc, &card.title, RECT { left: tx, top: title_y, right: tw - pad_x, bottom: title_y + m.title_h }, theme.text, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
        if m.body_h > 0 && !card.body.is_empty() {
            let body_y = title_y + m.title_h + s(GAP_TITLE_BODY, scale);
            SelectObject(dib.dc, fonts.body);
            winrust_common::dwrite::draw_text(dib.dc, &card.body, RECT { left: tx, top: body_y, right: tw - pad_x, bottom: body_y + m.body_h }, dim_fg, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
        }
    }

    for (br, act) in card_button_rects([0, 0, tw, th], m.btn_x, &m.btn_widths, scale) {
        let hot = item.hot == Some(act);
        let down = item.pressed == Some(act);
        let inset = if down { s(1, scale).max(1) } else { 0 };
        let r = RECT { left: br[0] + inset, top: br[1] + inset, right: br[2] - inset, bottom: br[3] - inset };
        let (bw, bh) = ((r.right - r.left).max(2) as f32, (r.bottom - r.top).max(2) as f32);
        if act == CardAction::Dismiss {
            if hot || down {
                let close_bg = if theme.light { mix(theme.bg, theme.bad, if down { 0.24 } else { 0.14 }) } else { mix(theme.bg, theme.bad, if down { 0.85 } else { 0.68 }) };
                island_rrect(dib.dc, r.left as f32, r.top as f32, bw, bh, d_pill, argb(close_bg, 255));
            }
            let p = s(6, scale);
            let close_fg = if hot || down { if theme.light { theme.bad } else { rgb(255, 224, 224) } } else { dim_fg };
            draw_glyph(dib.dc, BadgeGlyph::Close, RECT { left: r.left + p, top: r.top + p, right: r.right - p, bottom: r.bottom - p }, close_fg);
            continue;
        }
        if act == CardAction::Write {
            super::reply::draw_field(dib.dc, r, card, hot, theme, fonts, scale);
            continue;
        }
        let empty = act == CardAction::Send && card.ask.as_ref().is_some_and(|a| a.hint.is_some() && a.text.is_empty());
        let primary = matches!(act, CardAction::EditShot | CardAction::RetryCopy) || (act == CardAction::Send && !empty);
        let base_fill = if primary {
            if hot { mix(theme.accent, theme.text, 0.14) } else { theme.accent }
        } else if hot {
            mix(theme.hover, theme.text, if theme.light { 0.06 } else { 0.10 })
        } else if theme.light {
            mix(theme.bg, theme.hover, 0.78)
        } else {
            theme.hover
        };
        let fill_c = if down { mix(base_fill, theme.bg, 0.18) } else { base_fill };
        let fg = if primary { theme.on_accent } else if empty { dim_fg } else { theme.text };
        island_rrect(dib.dc, r.left as f32, r.top as f32, bw, bh, d_pill, argb(fill_c, if primary { 255 } else { btn_a }));
        if !primary {
            island_rrect_stroke(dib.dc, r.left as f32 + 0.5, r.top as f32 + 0.5, bw - 1.0, bh - 1.0, d_pill, argb(soft_line, btn_a), 1.0);
        }
        if act == CardAction::OpenFolder {
            let p = s(7, scale);
            draw_glyph(dib.dc, BadgeGlyph::Folder, RECT { left: r.left + p, top: r.top + p, right: r.right - p, bottom: r.bottom - p }, fg);
        } else {
            SelectObject(dib.dc, fonts.btn);
            winrust_common::dwrite::draw_text(dib.dc, &action_label(act, card), r, fg, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
        }
    }
    winrust_common::dwrite::finish_text_frame();
    true
}
