//! Shapes with smooth edges, through GDI+: rounded boxes, the lines of the graphs and what is under them.
//! They respect the clip of the DC, like the GDI shapes they replace.
use super::{R, Rgb};
use std::{ptr::null_mut, sync::OnceLock};
use winapi::shared::windef::{HDC, POINT};
use windows_sys::Win32::Graphics::GdiPlus::*;

fn ready() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| unsafe {
        let mut token = 0usize;
        let start = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: 0, SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
        GdiplusStartup(&mut token, &start, null_mut()) == Ok
    })
}

fn argb(c: Rgb, alpha: f32) -> u32 {
    ((alpha.clamp(0.0, 1.0) * 255.0).round() as u32) << 24 | (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32
}

/// Runs `f` with a smoothing GDI+ surface over `dc`. false: there is no GDI+, draw it the old way.
fn on(dc: HDC, f: impl FnOnce(*mut GpGraphics)) -> bool {
    if !ready() {
        return false;
    }
    unsafe {
        let mut g = null_mut();
        if GdipCreateFromHDC(dc as _, &mut g) != Ok || g.is_null() {
            return false;
        }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        f(g);
        GdipDeleteGraphics(g);
    }
    true
}

/// The outline of a box with round corners, `d` across.
unsafe fn outline(l: f32, t: f32, r: f32, b: f32, d: f32) -> *mut GpPath {
    unsafe {
        let mut p = null_mut();
        GdipCreatePath(FillModeAlternate, &mut p);
        let d = d.min(r - l).min(b - t).max(0.1);
        GdipAddPathArc(p, l, t, d, d, 180.0, 90.0);
        GdipAddPathArc(p, r - d, t, d, d, 270.0, 90.0);
        GdipAddPathArc(p, r - d, b - d, d, d, 0.0, 90.0);
        GdipAddPathArc(p, l, b - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(p);
        p
    }
}

/// A box with round corners: its fill and a border one pixel wide.
pub(super) fn round(dc: HDC, r: R, radius: i32, fill: Option<Rgb>, border: Option<Rgb>) -> bool {
    if r.w() <= 0 || r.h() <= 0 {
        return true;
    }
    on(dc, |g| unsafe {
        let (l, t, rr, b, d) = (r.l as f32, r.t as f32, r.r as f32, r.b as f32, radius as f32 * 2.0);
        if let Some(c) = fill {
            let (p, mut brush) = (outline(l, t, rr, b, d), null_mut());
            GdipCreateSolidFill(argb(c, 1.0), &mut brush);
            GdipFillPath(g, brush as *mut GpBrush, p);
            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeletePath(p);
        }
        if let Some(c) = border {
            let (p, mut pen) = (outline(l + 0.5, t + 0.5, rr - 0.5, b - 0.5, d - 1.0), null_mut());
            GdipCreatePen1(argb(c, 1.0), 1.0, UnitPixel, &mut pen);
            GdipDrawPath(g, pen, p);
            GdipDeletePen(pen);
            GdipDeletePath(p);
        }
    })
}

fn points(pts: &[POINT]) -> Vec<PointF> {
    pts.iter().map(|p| PointF { X: p.x as f32, Y: p.y as f32 }).collect()
}

pub(super) fn line(dc: HDC, pts: &[POINT], c: Rgb, width: f32) -> bool {
    on(dc, |g| unsafe {
        let (pts, mut pen) = (points(pts), null_mut());
        GdipCreatePen1(argb(c, 1.0), width, UnitPixel, &mut pen);
        GdipSetPenLineJoin(pen, LineJoinRound);
        GdipDrawLines(g, pen, pts.as_ptr(), pts.len() as i32);
        GdipDeletePen(pen);
    })
}

/// A shape filled with `c`, `top` of it at the upper edge of `r` and `bottom` at the lower one.
pub(super) fn area(dc: HDC, pts: &[POINT], r: R, c: Rgb, top: f32, bottom: f32) -> bool {
    on(dc, |g| unsafe {
        let (pts, mut brush) = (points(pts), null_mut());
        // a pixel wider than the shape: the brush starts over at its edge
        let (from, to) = (PointF { X: 0.0, Y: r.t as f32 - 1.0 }, PointF { X: 0.0, Y: r.b as f32 + 1.0 });
        if GdipCreateLineBrush(&from, &to, argb(c, top), argb(c, bottom), WrapModeTileFlipXY, &mut brush) == Ok {
            GdipFillPolygon(g, brush as *mut GpBrush, pts.as_ptr(), pts.len() as i32, FillModeAlternate);
            GdipDeleteBrush(brush as *mut GpBrush);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_carry_their_opacity() {
        assert_eq!(argb(Rgb(1, 2, 3), 1.0), 0xFF01_0203);
        assert_eq!(argb(Rgb(255, 0, 128), 0.0), 0x00FF_0080);
        assert_eq!(argb(Rgb(0, 0, 0), 7.0), 0xFF00_0000);
    }
}
