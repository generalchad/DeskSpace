//! Pure Genie S-curve geometry and premultiplied-alpha bilinear pixel
//! resampling for the Magic lamp animation (ROADMAP D12).

use deskspace_core::geometry::{Point, Rect};

use crate::render::flames::Rows;

/// Number of horizontal strips dividing the space body during the pour.
pub(crate) const LAMP_SLICES: usize = 64;

/// Fraction of `rect.width` at the centered Genie waist on full-width fold.
const FULL_WIDTH_WAIST_FRAC: f32 = 0.22;

/// Where the poured space ends up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LampEnd {
    /// Fold/unfold into `Rect` (full-width title bar or compact pill).
    Fold(Rect),
    /// Delete or Startup/Exit: stream continuously along a Genie S-curve funnel
    /// straight into the tray icon target rect.
    Fly(Rect),
}

/// One horizontal strip of the start snapshot mapped onto its overlay buffer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Slice {
    /// Source vertical span in snapshot pixel coordinates `(top, bottom)`.
    pub(crate) src_y: (f32, f32),
    /// Destination top row in screen coordinates.
    pub(crate) dst_y: i32,
    /// Destination height in integer scanlines.
    pub(crate) dst_h: i32,
    /// Fractional left X in screen coordinates (for subpixel edge AA).
    pub(crate) dst_left: f32,
    /// Fractional right X in screen coordinates (for subpixel edge AA).
    pub(crate) dst_right: f32,
}

impl Slice {
    fn is_empty(self) -> bool {
        self.dst_h <= 0 || self.dst_right <= self.dst_left
    }

    #[cfg(test)]
    fn width(self) -> f32 {
        (self.dst_right - self.dst_left).max(0.0)
    }
}

/// Complete slice layout for one Magic lamp frame: the title bar plus the
/// `LAMP_SLICES` body strips.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LampLayout {
    pub(crate) title: Slice,
    pub(crate) body: [Slice; LAMP_SLICES],
}

/// Picks the target rectangle for `LampEnd::Fly`:
/// 1. DeskSpace's tray icon when visible and on the space's monitor;
/// 2. otherwise the primary monitor's notification area;
/// 3. otherwise the middle of the bottom edge of the space's work area.
pub(crate) fn lamp_target(
    tray_icon: Option<Rect>,
    space_monitor: Rect,
    space_work_area: Rect,
    primary_notification: Option<Rect>,
) -> Rect {
    if let Some(icon) = tray_icon.filter(|r| !r.is_empty() && contains_center(space_monitor, *r)) {
        return icon;
    }
    if let Some(notify) = primary_notification.filter(|r| !r.is_empty()) {
        return notify;
    }
    let w = 24.min(space_work_area.width.max(1));
    let h = 4.min(space_work_area.height.max(1));
    let x = space_work_area.x + (space_work_area.width - w) / 2;
    let y = space_work_area.bottom() - h;
    Rect::new(x, y, w, h)
}

/// Bounding overlay rectangle in screen coordinates that covers the whole
/// Magic lamp motion across the space's monitor work area and, for `Fly`, the
/// target monitor work area plus tray target.
pub(crate) fn lamp_overlay_rect(
    space_work_area: Rect,
    target_work_area: Rect,
    end: LampEnd,
) -> Rect {
    match end {
        LampEnd::Fold(_) => space_work_area,
        LampEnd::Fly(target) => rect_union(rect_union(space_work_area, target_work_area), target),
    }
}

/// Computes the slice destinations at `progress` (`0.0` = full space at rest,
/// `1.0` = collapsed into `end`).
pub(crate) fn lamp_slices(
    progress: f32,
    rect: Rect,
    title_height: i32,
    end: LampEnd,
) -> LampLayout {
    let p = progress.clamp(0.0, 1.0);
    let title_h = title_height.clamp(0, rect.height.max(0));
    match end {
        LampEnd::Fold(folded) => fold_slices(p, rect, title_h, folded),
        LampEnd::Fly(target) => fly_slices(p, rect, title_h, target),
    }
}

fn fold_slices(p: f32, rect: Rect, title_h: i32, folded: Rect) -> LampLayout {
    let body_top = rect.y + title_h;
    let body_h = (rect.height - title_h).max(0);
    let title_src = (0.0, title_h as f32);

    let full_left = rect.x as f32;
    let full_right = rect.right() as f32;
    let pill_t = smoothstep(p);
    let title_left = lerp(full_left, folded.x as f32, pill_t);
    let title_right = lerp(full_right, folded.right() as f32, pill_t);
    let title = Slice {
        src_y: title_src,
        dst_y: rect.y,
        dst_h: title_h,
        dst_left: title_left,
        dst_right: title_right.max(title_left),
    };

    let collapse_cx = (folded.x as f32 + folded.width as f32 * 0.5).round() as i32;
    let mut body = [Slice {
        src_y: (0.0, 0.0),
        dst_y: body_top,
        dst_h: 0,
        dst_left: collapse_cx as f32,
        dst_right: collapse_cx as f32,
    }; LAMP_SLICES];

    if p >= 1.0 || body_h <= 0 || rect.width <= 0 {
        return LampLayout { title, body };
    }

    let is_compact = folded.width < rect.width;
    let bend_t = smoothstep((p / 0.35).clamp(0.0, 1.0));
    let pull_t = smoothstep(p);
    let (neck_left, neck_right) = if is_compact {
        (title_left, title_right)
    } else {
        let waist_w = rect.width as f32 * lerp(1.0, FULL_WIDTH_WAIST_FRAC, bend_t);
        let cx = full_left + rect.width as f32 * 0.5;
        (cx - waist_w * 0.5, cx + waist_w * 0.5)
    };
    let base_narrow = bend_t * 0.12;
    let base_left = lerp(full_left, neck_left, base_narrow);
    let base_right = lerp(full_right, neck_right, base_narrow);

    let n = LAMP_SLICES as f32;
    let mut edges = [0i32; LAMP_SLICES + 1];
    for (i, edge) in edges.iter_mut().enumerate() {
        let s = i as f32 / n;
        let rem = (s - pull_t).max(0.0);
        *edge = (body_top as f32 + body_h as f32 * rem).round() as i32;
    }
    edges[0] = body_top;
    if pull_t <= 0.0 {
        edges[LAMP_SLICES] = body_top + body_h;
    }

    let rem_span = (1.0 - pull_t).max(0.001);
    for i in 0..LAMP_SLICES {
        let s0 = i as f32 / n;
        let s1 = (i + 1) as f32 / n;
        let src_y = (
            title_h as f32 + s0 * body_h as f32,
            title_h as f32 + s1 * body_h as f32,
        );
        let y = edges[i];
        let h = (edges[i + 1] - y).max(0);
        if h == 0 {
            continue;
        }
        let mid_rem = ((s0 + s1) * 0.5 - pull_t).max(0.0);
        // Normalize position along the remaining vertical funnel [0..1]
        // and shape widths with a cubic S-curve so top slices pinch cleanly
        // into the pill or genie waist while the bottom flares organically.
        let eta = (mid_rem / rem_span).clamp(0.0, 1.0);
        let s_curve = smoothstep(eta);
        let left = lerp(neck_left, base_left, s_curve);
        let right = lerp(neck_right, base_right, s_curve).max(left);
        body[i] = Slice {
            src_y,
            dst_y: y,
            dst_h: h,
            dst_left: left,
            dst_right: right,
        };
    }

    LampLayout { title, body }
}

fn fly_slices(p: f32, rect: Rect, title_h: i32, target: Rect) -> LampLayout {
    let target_cx = target.x as f32 + target.width as f32 * 0.5;
    let target_cy = target.y as f32 + target.height as f32 * 0.5;
    let total_h = rect.height.max(0) as f32;
    let title_src = (0.0, title_h as f32);

    if p <= 0.0 || total_h <= 0.0 || rect.width <= 0 {
        let title = Slice {
            src_y: title_src,
            dst_y: rect.y,
            dst_h: if p >= 1.0 { 0 } else { title_h },
            dst_left: if p >= 1.0 { target_cx } else { rect.x as f32 },
            dst_right: if p >= 1.0 {
                target_cx
            } else {
                rect.right() as f32
            },
        };
        let mut body = [Slice {
            src_y: (0.0, 0.0),
            dst_y: if p >= 1.0 {
                target_cy.round() as i32
            } else {
                rect.y + title_h
            },
            dst_h: 0,
            dst_left: target_cx,
            dst_right: target_cx,
        }; LAMP_SLICES];
        if p <= 0.0 && rect.height > title_h {
            let body_top = rect.y + title_h;
            let body_h = rect.height - title_h;
            let n = LAMP_SLICES as f32;
            let mut edges = [0i32; LAMP_SLICES + 1];
            for (i, edge) in edges.iter_mut().enumerate() {
                *edge = (body_top as f32 + body_h as f32 * (i as f32 / n)).round() as i32;
            }
            edges[0] = body_top;
            edges[LAMP_SLICES] = rect.bottom();
            for i in 0..LAMP_SLICES {
                let s0 = i as f32 / n;
                let s1 = (i + 1) as f32 / n;
                body[i] = Slice {
                    src_y: (
                        title_h as f32 + s0 * body_h as f32,
                        title_h as f32 + s1 * body_h as f32,
                    ),
                    dst_y: edges[i],
                    dst_h: (edges[i + 1] - edges[i]).max(0),
                    dst_left: rect.x as f32,
                    dst_right: rect.right() as f32,
                };
            }
        }
        return LampLayout { title, body };
    }

    if p >= 1.0 {
        let cy = target_cy.round() as i32;
        return LampLayout {
            title: Slice {
                src_y: title_src,
                dst_y: cy,
                dst_h: 0,
                dst_left: target_cx,
                dst_right: target_cx,
            },
            body: [Slice {
                src_y: (0.0, 0.0),
                dst_y: cy,
                dst_h: 0,
                dst_left: target_cx,
                dst_right: target_cx,
            }; LAMP_SLICES],
        };
    }

    let center_y = rect.y as f32 + total_h * 0.5;
    let downward = target_cy >= center_y;
    let reach_t = smoothstep((p * 2.8).clamp(0.0, 1.0));
    let trail_t = smoothstep(p * p);
    let bend_t = smoothstep((p * 2.2).clamp(0.0, 1.0));
    let pull_t = smoothstep(p);

    let full_left = rect.x as f32;
    let full_right = rect.right() as f32;
    let tip_left = lerp(full_left, target.x as f32, bend_t);
    let tip_right = lerp(full_right, target.right() as f32, bend_t);
    let trail_left = lerp(full_left, target.x as f32, pull_t * 0.9);
    let trail_right = lerp(full_right, target.right() as f32, pull_t * 0.9);

    let (top_y, bottom_y) = if downward {
        let trail_y = lerp(rect.y as f32, target_cy, trail_t);
        let tip_y = lerp(rect.bottom() as f32, target_cy, reach_t).max(trail_y);
        (trail_y, tip_y)
    } else {
        let trail_y = lerp(rect.bottom() as f32, target_cy, trail_t);
        let tip_y = lerp(rect.y as f32, target_cy, reach_t).min(trail_y);
        (tip_y, trail_y)
    };

    let y_at = |s: f32| lerp(top_y, bottom_y, s);
    let bounds_at = |s: f32| {
        let funnel_u = if downward { s } else { 1.0 - s };
        let k = smoothstep(funnel_u);
        let left = lerp(trail_left, tip_left, k);
        let right = lerp(trail_right, tip_right, k).max(left);
        (left, right)
    };

    let title_frac = (title_h as f32 / total_h).clamp(0.0, 1.0);
    let title_top_i = y_at(0.0).round() as i32;
    let title_bot_i = y_at(title_frac).round() as i32;
    let (tl, tr) = bounds_at(title_frac * 0.5);
    let title = Slice {
        src_y: title_src,
        dst_y: title_top_i,
        dst_h: (title_bot_i - title_top_i).max(0),
        dst_left: tl,
        dst_right: tr,
    };

    let mut body = [Slice {
        src_y: (0.0, 0.0),
        dst_y: title_bot_i,
        dst_h: 0,
        dst_left: target_cx,
        dst_right: target_cx,
    }; LAMP_SLICES];

    let body_h = (rect.height - title_h).max(0) as f32;
    if body_h > 0.0 {
        let n = LAMP_SLICES as f32;
        let mut edges = [0i32; LAMP_SLICES + 1];
        for (i, edge) in edges.iter_mut().enumerate() {
            let s = lerp(title_frac, 1.0, i as f32 / n);
            *edge = y_at(s).round() as i32;
        }
        edges[0] = title_bot_i;
        for i in 0..LAMP_SLICES {
            let b0 = i as f32 / n;
            let b1 = (i + 1) as f32 / n;
            let src_y = (title_h as f32 + b0 * body_h, title_h as f32 + b1 * body_h);
            let h = (edges[i + 1] - edges[i]).max(0);
            if h == 0 {
                continue;
            }
            let s_mid = lerp(title_frac, 1.0, (b0 + b1) * 0.5);
            let (left, right) = bounds_at(s_mid);
            body[i] = Slice {
                src_y,
                dst_y: edges[i],
                dst_h: h,
                dst_left: left,
                dst_right: right,
            };
        }
    }

    LampLayout { title, body }
}

/// Paints `layout` by resampling `src_pixels` into `dst_pixels` (overlay
/// buffer anchored at `dst_origin`) using premultiplied-alpha bilinear
/// interpolation and subpixel left/right edge AA.
pub(crate) fn paint_slices(
    dst_pixels: &mut [u32],
    dst_origin: Point,
    dst_size: (i32, i32),
    src_pixels: &[u32],
    src_size: (i32, i32),
    layout: &LampLayout,
) -> Rows {
    let (dst_w, dst_h) = dst_size;
    let (src_w, src_h) = src_size;
    if dst_w <= 0 || dst_h <= 0 || src_w <= 0 || src_h <= 0 {
        return Rows::NONE;
    }

    let mut dirty = Rows::NONE;
    for slice in std::iter::once(&layout.title).chain(layout.body.iter()) {
        let rows = paint_one_slice(
            dst_pixels,
            dst_origin,
            (dst_w, dst_h),
            src_pixels,
            (src_w, src_h),
            *slice,
        );
        dirty = dirty.union(rows);
    }
    dirty
}

fn paint_one_slice(
    dst_pixels: &mut [u32],
    dst_origin: Point,
    dst_size: (i32, i32),
    src_pixels: &[u32],
    src_size: (i32, i32),
    slice: Slice,
) -> Rows {
    if slice.is_empty() {
        return Rows::NONE;
    }
    let (dst_w, dst_h) = dst_size;
    let (src_w, src_h) = src_size;
    let left_px = slice.dst_left - dst_origin.x as f32;
    let right_px = slice.dst_right - dst_origin.x as f32;
    let dx0 = (left_px.floor() as i32).clamp(0, dst_w);
    let dx1 = (right_px.ceil() as i32).clamp(0, dst_w);
    let dy0 = (slice.dst_y - dst_origin.y).clamp(0, dst_h);
    let dy1 = (slice.dst_y + slice.dst_h - dst_origin.y).clamp(0, dst_h);
    if dx0 >= dx1 || dy0 >= dy1 {
        return Rows::NONE;
    }

    let span_w = (right_px - left_px).max(0.001);
    let slice_h = slice.dst_h.max(1) as f32;
    let src_span_y = slice.src_y.1 - slice.src_y.0;

    for dy in dy0..dy1 {
        let v = ((dy - (slice.dst_y - dst_origin.y)) as f32 + 0.5) / slice_h;
        let sy = slice.src_y.0 + v * src_span_y;
        let dst_row = dy as usize * dst_w as usize;
        for dx in dx0..dx1 {
            let cov = ((dx as f32 + 1.0).min(right_px) - (dx as f32).max(left_px)).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let u = (((dx as f32 + 0.5) - left_px) / span_w).clamp(0.0, 1.0);
            let sx = u * src_w as f32;
            let bgra = sample_bilinear(src_pixels, src_w, src_h, sx, sy);
            let packed = pack_pbgra(bgra, cov);
            if packed != 0 {
                dst_pixels[dst_row + dx as usize] = packed;
            }
        }
    }
    Rows::new(dy0 as u32, dy1 as u32)
}

fn sample_bilinear(src: &[u32], src_w: i32, src_h: i32, sx: f32, sy: f32) -> [f32; 4] {
    let max_x = (src_w - 1).max(0) as f32;
    let max_y = (src_h - 1).max(0) as f32;
    let x = (sx - 0.5).clamp(0.0, max_x);
    let y = (sy - 0.5).clamp(0.0, max_y);
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let x1 = (x0 + 1).min(src_w - 1);
    let y1 = (y0 + 1).min(src_h - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let p00 = src[y0 as usize * src_w as usize + x0 as usize];
    let p10 = src[y0 as usize * src_w as usize + x1 as usize];
    let p01 = src[y1 as usize * src_w as usize + x0 as usize];
    let p11 = src[y1 as usize * src_w as usize + x1 as usize];

    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let mut out = [0.0f32; 4];
    for (channel, slot) in out.iter_mut().enumerate() {
        let shift = channel * 8;
        *slot = ((p00 >> shift) & 0xff) as f32 * w00
            + ((p10 >> shift) & 0xff) as f32 * w10
            + ((p01 >> shift) & 0xff) as f32 * w01
            + ((p11 >> shift) & 0xff) as f32 * w11;
    }
    out
}

fn pack_pbgra(bgra: [f32; 4], coverage: f32) -> u32 {
    let c = |v: f32| (v * coverage).round().clamp(0.0, 255.0) as u32;
    c(bgra[0]) | (c(bgra[1]) << 8) | (c(bgra[2]) << 16) | (c(bgra[3]) << 24)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn contains_center(outer: Rect, inner: Rect) -> bool {
    let cx = inner.x + inner.width / 2;
    let cy = inner.y + inner.height / 2;
    cx >= outer.x && cx < outer.right() && cy >= outer.y && cy < outer.bottom()
}

fn rect_union(a: Rect, b: Rect) -> Rect {
    if a.is_empty() {
        return b;
    }
    if b.is_empty() {
        return a;
    }
    let left = a.x.min(b.x);
    let top = a.y.min(b.y);
    let right = a.right().max(b.right());
    let bottom = a.bottom().max(b.bottom());
    Rect::new(left, top, right - left, bottom - top)
}

fn smoothstep(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACE: Rect = Rect::new(200, 120, 320, 400);
    const TITLE_H: i32 = 36;
    const FULL_FOLDED: Rect = Rect::new(200, 120, 320, TITLE_H);
    const TARGET: Rect = Rect::new(1500, 1040, 24, 24);

    #[test]
    fn progress_zero_tiles_space_rect_exactly() {
        let layout = lamp_slices(0.0, SPACE, TITLE_H, LampEnd::Fold(FULL_FOLDED));
        assert_eq!(layout.title.dst_y, 120);
        assert_eq!(layout.title.dst_h, TITLE_H);
        assert_eq!(layout.title.dst_left, 200.0);
        assert_eq!(layout.title.dst_right, 520.0);
        assert_eq!(layout.body[0].dst_y, SPACE.y + TITLE_H);
        assert_eq!(
            layout.body[LAMP_SLICES - 1].dst_y + layout.body[LAMP_SLICES - 1].dst_h,
            SPACE.bottom()
        );
        for i in 0..LAMP_SLICES {
            assert_eq!(layout.body[i].dst_left, SPACE.x as f32);
            assert_eq!(layout.body[i].dst_right, SPACE.right() as f32);
            assert!(layout.body[i].dst_h > 0);
            if i + 1 < LAMP_SLICES {
                assert_eq!(
                    layout.body[i].dst_y + layout.body[i].dst_h,
                    layout.body[i + 1].dst_y
                );
            }
        }
    }

    #[test]
    fn full_width_fold_pinches_neck_toward_genie_waist_and_collapses() {
        let mid = lamp_slices(0.35, SPACE, TITLE_H, LampEnd::Fold(FULL_FOLDED));
        let top_active = mid.body.iter().find(|s| !s.is_empty()).unwrap();
        let bottom_active = mid.body.iter().rfind(|s| !s.is_empty()).unwrap();
        assert!(
            top_active.width() < SPACE.width as f32 * 0.35,
            "neck pinches near 22% waist: {}",
            top_active.width()
        );
        assert!(
            bottom_active.width() > top_active.width() * 2.0,
            "S-curve funnel flares toward bottom: {} vs {}",
            bottom_active.width(),
            top_active.width()
        );

        let done = lamp_slices(1.0, SPACE, TITLE_H, LampEnd::Fold(FULL_FOLDED));
        assert_eq!(done.title.dst_left, FULL_FOLDED.x as f32);
        assert_eq!(done.title.dst_right, FULL_FOLDED.right() as f32);
        assert_eq!(done.title.dst_h, TITLE_H);
        for slice in done.body {
            assert!(slice.is_empty());
        }
    }

    #[test]
    fn compact_fold_shrinks_title_bar_to_pill_for_each_anchor() {
        for pill in [
            Rect::new(200, 120, 110, TITLE_H), // Left
            Rect::new(305, 120, 110, TITLE_H), // Center
            Rect::new(410, 120, 110, TITLE_H), // Right
        ] {
            let mid = lamp_slices(0.5, SPACE, TITLE_H, LampEnd::Fold(pill));
            assert!(mid.title.width() > 110.0 && mid.title.width() < SPACE.width as f32);
            let top_active = mid.body.iter().find(|s| !s.is_empty()).unwrap();
            assert!(
                (top_active.dst_left - mid.title.dst_left).abs() < 8.0
                    && (top_active.dst_right - mid.title.dst_right).abs() < 8.0,
                "body neck meets shrinking pill: {:?} vs {:?}",
                (top_active.dst_left, top_active.dst_right),
                (mid.title.dst_left, mid.title.dst_right)
            );
            let done = lamp_slices(1.0, SPACE, TITLE_H, LampEnd::Fold(pill));
            assert_eq!(done.title.dst_left, pill.x as f32);
            assert_eq!(done.title.dst_right, pill.right() as f32);
            for slice in done.body {
                assert!(slice.is_empty());
            }
        }
    }

    #[test]
    fn fly_end_streams_continuously_and_collapses_at_target() {
        for p in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let layout = lamp_slices(p, SPACE, TITLE_H, LampEnd::Fly(TARGET));
            let mut last_bottom = i32::MIN;
            for slice in std::iter::once(&layout.title).chain(layout.body.iter()) {
                assert!(slice.dst_right >= slice.dst_left);
                assert!(slice.dst_h >= 0);
                if !slice.is_empty() {
                    assert!(slice.dst_y >= last_bottom);
                    last_bottom = slice.dst_y + slice.dst_h;
                }
            }
        }
        let done = lamp_slices(1.0, SPACE, TITLE_H, LampEnd::Fly(TARGET));
        let cx = TARGET.x as f32 + TARGET.width as f32 * 0.5;
        let cy = (TARGET.y as f32 + TARGET.height as f32 * 0.5).round() as i32;
        assert!(done.title.is_empty());
        assert_eq!(done.title.dst_y, cy);
        assert_eq!(done.title.dst_left, cx);
        for slice in done.body {
            assert!(slice.is_empty());
            assert_eq!(slice.dst_y, cy);
        }
    }

    #[test]
    fn bilinear_and_subpixel_edge_aa_produce_smooth_edges() {
        let src = vec![0xFFFF_FFFF; 4 * 2];
        let mut dst = vec![0u32; 10 * 2];
        let layout = LampLayout {
            title: Slice {
                src_y: (0.0, 2.0),
                dst_y: 0,
                dst_h: 2,
                dst_left: 2.5,
                dst_right: 6.25,
            },
            body: [Slice {
                src_y: (0.0, 0.0),
                dst_y: 0,
                dst_h: 0,
                dst_left: 0.0,
                dst_right: 0.0,
            }; LAMP_SLICES],
        };
        let dirty = paint_slices(&mut dst, Point::ZERO, (10, 2), &src, (4, 2), &layout);
        assert_eq!(dirty, Rows::new(0, 2));
        // Left half-covered pixel x=2 gets ~50% premultiplied white; interior x=3 gets 100%.
        let a_left = (dst[2] >> 24) & 0xff;
        let a_mid = (dst[3] >> 24) & 0xff;
        let a_right = (dst[6] >> 24) & 0xff;
        assert!((120..=136).contains(&a_left), "left AA alpha={a_left}");
        assert_eq!(a_mid, 255);
        assert!((56..=72).contains(&a_right), "right AA alpha={a_right}");
    }

    #[test]
    fn target_picker_covers_all_three_fallbacks() {
        let mon = Rect::new(0, 0, 1920, 1080);
        let work = Rect::new(0, 0, 1920, 1040);
        let tray_on_mon = Rect::new(1800, 1048, 24, 24);
        let tray_other_mon = Rect::new(3800, 1048, 24, 24);
        let primary_notify = Rect::new(1600, 1032, 320, 48);

        assert_eq!(
            lamp_target(Some(tray_on_mon), mon, work, Some(primary_notify)),
            tray_on_mon
        );
        assert_eq!(
            lamp_target(Some(tray_other_mon), mon, work, Some(primary_notify)),
            primary_notify
        );
        let fallback = lamp_target(None, mon, work, None);
        assert_eq!(fallback.x + fallback.width / 2, work.x + work.width / 2);
        assert_eq!(fallback.bottom(), work.bottom());
    }

    #[test]
    fn overlay_rect_covers_space_and_target_across_monitors() {
        let work = Rect::new(0, 0, 1920, 1040);
        let other_work = Rect::new(1920, 0, 1920, 1040);
        let far_target = Rect::new(2200, 900, 48, 48);
        assert_eq!(
            lamp_overlay_rect(work, work, LampEnd::Fold(FULL_FOLDED)),
            work
        );
        let multi = lamp_overlay_rect(work, other_work, LampEnd::Fly(far_target));
        assert_eq!(multi, Rect::new(0, 0, 3840, 1040));
    }
}
