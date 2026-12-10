//! Visual model and geometry helpers for live alignment and spacing guides
//! shown while moving or resizing a space.

use deskspace_core::geometry::Rect;
use deskspace_core::{Color, GapGuide, GuideAxis, SnapGuides};

use super::BASE_DPI;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuidesVisual {
    /// Monitor work area in desktop coordinates.
    pub bounds: Rect,
    pub guides: SnapGuides,
    pub dpi: u32,
    pub accent: Color,
    pub dark: bool,
}

impl GuidesVisual {
    pub(crate) fn scale(&self) -> f32 {
        (self.dpi as f32 / BASE_DPI as f32).max(1.0)
    }
}

pub(crate) fn format_gap_label(gap: &GapGuide) -> String {
    if gap.equal_to_others {
        format!("= {} px", gap.pixels)
    } else {
        format!("{} px", gap.pixels)
    }
}

/// Computes the rounded badge rectangle for a `gap` measurement pill, placing
/// it centered on wide gutters or shifted cleanly beside the dimension line on
/// narrow gutters, clamped inside `bounds`.
pub(crate) fn badge_rect(
    gap: &GapGuide,
    label_w: i32,
    label_h: i32,
    pad_x: i32,
    pad_y: i32,
    offset: i32,
    bounds: Rect,
) -> Rect {
    let w = (label_w + pad_x * 2).max(1);
    let h = (label_h + pad_y * 2).max(1);
    let mid = (gap.start + gap.end) / 2;
    let span = (gap.end - gap.start).max(0);

    let (raw_x, raw_y) = match gap.axis {
        GuideAxis::Horizontal => {
            let x = mid - w / 2;
            let y = if span >= w + 8 {
                gap.cross_position - h / 2
            } else if gap.cross_position - offset - h >= bounds.y {
                gap.cross_position - offset - h
            } else {
                gap.cross_position + offset
            };
            (x, y)
        }
        GuideAxis::Vertical => {
            let y = mid - h / 2;
            let x = if span >= h + 6 {
                gap.cross_position - w / 2
            } else if gap.cross_position + offset + w <= bounds.right() {
                gap.cross_position + offset
            } else {
                gap.cross_position - offset - w
            };
            (x, y)
        }
    };

    let max_x = (bounds.right() - w).max(bounds.x);
    let max_y = (bounds.bottom() - h).max(bounds.y);
    Rect::new(
        raw_x.clamp(bounds.x, max_x),
        raw_y.clamp(bounds.y, max_y),
        w,
        h,
    )
}

/// Tight bounding rectangle inside `visual.bounds` covering every alignment
/// line, dimension bar, and gap badge, or `None` when nothing is visible.
pub(crate) fn overlay_bounds(visual: &GuidesVisual) -> Option<Rect> {
    if visual.guides.is_empty() || visual.bounds.is_empty() {
        return None;
    }
    let scale = visual.scale();
    let line_pad = (3.0 * scale).ceil() as i32;
    let badge_pad_x = (64.0 * scale).ceil() as i32;
    let badge_pad_y = (40.0 * scale).ceil() as i32;

    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;

    let mut include = |x0: i32, y0: i32, x1: i32, y1: i32| {
        min_x = min_x.min(x0);
        min_y = min_y.min(y0);
        max_x = max_x.max(x1);
        max_y = max_y.max(y1);
    };

    for guide in &visual.guides.alignments {
        match guide.axis {
            GuideAxis::Vertical => include(
                guide.position - line_pad,
                guide.span_start - line_pad,
                guide.position + line_pad,
                guide.span_end + line_pad,
            ),
            GuideAxis::Horizontal => include(
                guide.span_start - line_pad,
                guide.position - line_pad,
                guide.span_end + line_pad,
                guide.position + line_pad,
            ),
        }
    }

    for gap in &visual.guides.gaps {
        match gap.axis {
            GuideAxis::Horizontal => include(
                gap.start - badge_pad_x,
                gap.cross_position - badge_pad_y,
                gap.end + badge_pad_x,
                gap.cross_position + badge_pad_y,
            ),
            GuideAxis::Vertical => include(
                gap.cross_position - badge_pad_x,
                gap.start - badge_pad_y,
                gap.cross_position + badge_pad_x,
                gap.end + badge_pad_y,
            ),
        }
    }

    let clamped_left = min_x.max(visual.bounds.left());
    let clamped_top = min_y.max(visual.bounds.top());
    let clamped_right = max_x.min(visual.bounds.right());
    let clamped_bottom = max_y.min(visual.bounds.bottom());
    let rect = Rect::new(
        clamped_left,
        clamped_top,
        clamped_right - clamped_left,
        clamped_bottom - clamped_top,
    );
    (!rect.is_empty()).then_some(rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use deskspace_core::AlignmentGuide;

    #[test]
    fn formats_gap_labels_with_equal_prefix_when_matched() {
        let regular = GapGuide {
            axis: GuideAxis::Horizontal,
            start: 100,
            end: 132,
            cross_position: 200,
            pixels: 32,
            equal_to_others: false,
        };
        let matched = GapGuide {
            equal_to_others: true,
            ..regular
        };
        assert_eq!(format_gap_label(&regular), "32 px");
        assert_eq!(format_gap_label(&matched), "= 32 px");
    }

    #[test]
    fn badge_centers_on_wide_gap_and_offsets_and_clamps_on_narrow_gap() {
        let bounds = Rect::new(0, 0, 1920, 1040);
        let wide = GapGuide {
            axis: GuideAxis::Horizontal,
            start: 200,
            end: 320,
            cross_position: 300,
            pixels: 120,
            equal_to_others: false,
        };
        let wide_badge = badge_rect(&wide, 36, 14, 6, 3, 14, bounds);
        assert_eq!(wide_badge.center().x, 260);
        assert_eq!(wide_badge.center().y, 300);

        let narrow = GapGuide {
            axis: GuideAxis::Horizontal,
            start: 200,
            end: 216,
            cross_position: 10,
            pixels: 16,
            equal_to_others: true,
        };
        // Near top edge (`cross_position = 10` cannot fit above `bounds.y = 0`), shifts below.
        let narrow_badge = badge_rect(&narrow, 42, 14, 6, 3, 12, bounds);
        assert_eq!(narrow_badge.y, 10 + 12);
        assert!(narrow_badge.x >= bounds.x);
    }

    #[test]
    fn overlay_bounds_is_none_when_empty_and_tight_otherwise() {
        let bounds = Rect::new(0, 0, 1920, 1040);
        let empty = GuidesVisual {
            bounds,
            guides: SnapGuides::default(),
            dpi: 96,
            accent: Color::rgb(0, 120, 212),
            dark: true,
        };
        assert_eq!(overlay_bounds(&empty), None);

        let non_empty = GuidesVisual {
            bounds,
            guides: SnapGuides {
                alignments: vec![AlignmentGuide {
                    axis: GuideAxis::Vertical,
                    position: 100,
                    span_start: 100,
                    span_end: 400,
                }],
                gaps: vec![],
            },
            dpi: 96,
            accent: Color::rgb(0, 120, 212),
            dark: true,
        };
        let rect = overlay_bounds(&non_empty).unwrap();
        assert!(rect.width < 20);
        assert!(rect.height >= 300 && rect.height <= 310);
    }
}
