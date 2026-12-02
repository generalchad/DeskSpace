//! Pure geometry and pixel resampling for the Magic lamp animation (ROADMAP D12).

use deskspace_core::geometry::{Point, Rect};

use crate::render::flames::Rows;

/// Number of horizontal strips dividing the space body during the pour.
pub(crate) const LAMP_SLICES: usize = 48;

/// Fraction of progress spent pouring the body into the title before the title
/// flies to the tray icon (for `LampEnd::Fly`).
pub(crate) const POUR_SPLIT: f32 = 0.7;

/// Where the poured space ends up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LampEnd {
    /// Fold/unfold: the body pours into (or out of) the title bar, which stays
    /// put.
    Title,
    /// Delete or Startup/Exit: after pouring into the title bar, the title
    /// shrinks and arcs into the tray icon target rect.
    Fly(Rect),
}

/// One horizontal slice of the start snapshot mapped onto its overlay rect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Slice {
    /// Source vertical span in snapshot pixel coordinates `(top, bottom)`.
    pub(crate) src_y: (f32, f32),
    /// Destination rectangle in screen coordinates.
    pub(crate) dst: Rect,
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
        LampEnd::Title => space_work_area,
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
    let body_top = rect.y + title_h;
    let body_h = (rect.height - title_h).max(0);
    let title_src = (0.0, title_h as f32);

    let (pour_t, fly_t) = match end {
        LampEnd::Title => (p, 0.0),
        LampEnd::Fly(_) => (
            (p / POUR_SPLIT).clamp(0.0, 1.0),
            ((p - POUR_SPLIT) / (1.0 - POUR_SPLIT)).clamp(0.0, 1.0),
        ),
    };

    let spout_x = rect.x as f32 + rect.width as f32 * 0.5;
    let (title_dst, collapse_point) = match end {
        LampEnd::Title => (
            Rect::new(rect.x, rect.y, rect.width, title_h),
            Point::new(spout_x.round() as i32, body_top),
        ),
        LampEnd::Fly(target) => fly_title_rect(rect, title_h, target, fly_t),
    };

    let mut body = [Slice {
        src_y: (0.0, 0.0),
        dst: Rect::new(collapse_point.x, collapse_point.y, 0, 0),
    }; LAMP_SLICES];

    if pour_t < 1.0 && body_h > 0 && rect.width > 0 {
        let n = LAMP_SLICES as f32;
        let mut edges = [0i32; LAMP_SLICES + 1];
        for (i, edge) in edges.iter_mut().enumerate() {
            let s = i as f32 / n;
            let rem = (s - pour_t).max(0.0);
            *edge = (body_top as f32 + body_h as f32 * rem).round() as i32;
        }
        edges[0] = body_top;
        if pour_t <= 0.0 {
            edges[LAMP_SLICES] = body_top + body_h;
        }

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
                body[i] = Slice {
                    src_y,
                    dst: Rect::new(collapse_point.x, collapse_point.y, 0, 0),
                };
                continue;
            }
            let mid_rem = ((s0 + s1) * 0.5 - pour_t).max(0.0);
            let w_frac = if pour_t <= 0.0 {
                1.0
            } else {
                (1.0 - pour_t * (1.0 - smoothstep(mid_rem))).clamp(0.0, 1.0)
            };
            let w = (rect.width as f32 * w_frac).round() as i32;
            let x = if w == rect.width {
                rect.x
            } else {
                (spout_x - w as f32 * 0.5).round() as i32
            };
            body[i] = Slice {
                src_y,
                dst: Rect::new(x, y, w.max(0), h),
            };
        }
    }

    LampLayout {
        title: Slice {
            src_y: title_src,
            dst: title_dst,
        },
        body,
    }
}

/// Paints `layout` by sampling `src_pixels` into `dst_pixels` (overlay buffer
/// anchored at `dst_origin`), returning the rows touched in this draw.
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
    let r = slice.dst;
    if r.is_empty() {
        return Rows::NONE;
    }
    let (dst_w, dst_h) = dst_size;
    let (src_w, src_h) = src_size;
    let dx0 = (r.x - dst_origin.x).clamp(0, dst_w);
    let dx1 = (r.right() - dst_origin.x).clamp(0, dst_w);
    let dy0 = (r.y - dst_origin.y).clamp(0, dst_h);
    let dy1 = (r.bottom() - dst_origin.y).clamp(0, dst_h);
    if dx0 >= dx1 || dy0 >= dy1 {
        return Rows::NONE;
    }

    let slice_w = r.width.max(1) as f32;
    let slice_h = r.height.max(1) as f32;
    let src_span_y = slice.src_y.1 - slice.src_y.0;

    for dy in dy0..dy1 {
        let v = ((dy - (r.y - dst_origin.y)) as f32 + 0.5) / slice_h;
        let sy = ((slice.src_y.0 + v * src_span_y) as i32).clamp(0, src_h - 1) as usize;
        let src_row = sy * src_w as usize;
        let dst_row = dy as usize * dst_w as usize;
        for dx in dx0..dx1 {
            let u = ((dx - (r.x - dst_origin.x)) as f32 + 0.5) / slice_w;
            let sx = ((u * src_w as f32) as i32).clamp(0, src_w - 1) as usize;
            let pixel = src_pixels[src_row + sx];
            if pixel != 0 {
                dst_pixels[dst_row + dx as usize] = pixel;
            }
        }
    }
    Rows::new(dy0 as u32, dy1 as u32)
}

fn fly_title_rect(rect: Rect, title_h: i32, target: Rect, fly_t: f32) -> (Rect, Point) {
    let target_cx = target.x as f32 + target.width as f32 * 0.5;
    let target_cy = target.y as f32 + target.height as f32 * 0.5;
    if fly_t <= 0.0 {
        let r = Rect::new(rect.x, rect.y, rect.width, title_h);
        return (
            r,
            Point::new(
                (rect.x as f32 + rect.width as f32 * 0.5).round() as i32,
                rect.y + title_h,
            ),
        );
    }
    if fly_t >= 1.0 {
        let pt = Point::new(target_cx.round() as i32, target_cy.round() as i32);
        return (Rect::new(pt.x, pt.y, 0, 0), pt);
    }

    let move_t = smoothstep(fly_t);
    let shrink = (1.0 - fly_t * fly_t).clamp(0.0, 1.0);
    let start_cx = rect.x as f32 + rect.width as f32 * 0.5;
    let start_cy = rect.y as f32 + title_h as f32 * 0.5;
    let arc_lift = ((rect.width as f32 * 0.12).clamp(16.0, 72.0)) * (4.0 * move_t * (1.0 - move_t));
    let cx = start_cx + (target_cx - start_cx) * move_t;
    let cy = start_cy + (target_cy - start_cy) * move_t - arc_lift;

    let w = (rect.width as f32 * shrink).round().max(0.0) as i32;
    let h = (title_h as f32 * shrink).round().max(0.0) as i32;
    let x = (cx - w as f32 * 0.5).round() as i32;
    let y = (cy - h as f32 * 0.5).round() as i32;
    (
        Rect::new(x, y, w, h),
        Point::new(cx.round() as i32, cy.round() as i32),
    )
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
    const TARGET: Rect = Rect::new(1500, 1040, 24, 24);

    #[test]
    fn progress_zero_tiles_space_rect_exactly() {
        let layout = lamp_slices(0.0, SPACE, TITLE_H, LampEnd::Title);
        assert_eq!(layout.title.dst, Rect::new(200, 120, 320, TITLE_H));
        assert_eq!(layout.body[0].dst.y, SPACE.y + TITLE_H);
        assert_eq!(layout.body[LAMP_SLICES - 1].dst.bottom(), SPACE.bottom());
        for i in 0..LAMP_SLICES {
            assert_eq!(layout.body[i].dst.x, SPACE.x);
            assert_eq!(layout.body[i].dst.width, SPACE.width);
            assert!(layout.body[i].dst.height > 0);
            if i + 1 < LAMP_SLICES {
                assert_eq!(layout.body[i].dst.bottom(), layout.body[i + 1].dst.y);
            }
        }
    }

    #[test]
    fn title_end_collapses_body_to_spout_and_keeps_title() {
        let layout = lamp_slices(1.0, SPACE, TITLE_H, LampEnd::Title);
        assert_eq!(layout.title.dst, Rect::new(200, 120, 320, TITLE_H));
        for slice in layout.body {
            assert!(slice.dst.is_empty());
            assert_eq!(slice.dst.x, SPACE.x + SPACE.width / 2);
            assert_eq!(slice.dst.y, SPACE.y + TITLE_H);
        }
    }

    #[test]
    fn fly_end_collapses_title_and_body_at_target() {
        let layout = lamp_slices(1.0, SPACE, TITLE_H, LampEnd::Fly(TARGET));
        let cx = TARGET.x + TARGET.width / 2;
        let cy = TARGET.y + TARGET.height / 2;
        assert!(layout.title.dst.is_empty());
        assert_eq!(layout.title.dst.x, cx);
        assert_eq!(layout.title.dst.y, cy);
        for slice in layout.body {
            assert!(slice.dst.is_empty());
            assert_eq!(slice.dst.x, cx);
            assert_eq!(slice.dst.y, cy);
        }
    }

    #[test]
    fn widths_never_grow_and_slices_never_overlap() {
        let steps = 20;
        let mut prev_widths = [i32::MAX; LAMP_SLICES];
        for step in 0..=steps {
            let p = step as f32 / steps as f32;
            let layout = lamp_slices(p, SPACE, TITLE_H, LampEnd::Fly(TARGET));
            let mut last_bottom = i32::MIN;
            for (i, slice) in layout.body.iter().enumerate() {
                assert!(
                    slice.dst.width <= prev_widths[i],
                    "slice {i} grew at progress {p}: {} -> {}",
                    prev_widths[i],
                    slice.dst.width
                );
                prev_widths[i] = slice.dst.width;
                if !slice.dst.is_empty() {
                    assert!(
                        slice.dst.y >= last_bottom,
                        "slice {i} overlapped at progress {p}: {} < {last_bottom}",
                        slice.dst.y
                    );
                    last_bottom = slice.dst.bottom();
                }
            }
        }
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
        assert_eq!(lamp_overlay_rect(work, work, LampEnd::Title), work);
        let multi = lamp_overlay_rect(work, other_work, LampEnd::Fly(far_target));
        assert_eq!(multi, Rect::new(0, 0, 3840, 1040));
    }
}
