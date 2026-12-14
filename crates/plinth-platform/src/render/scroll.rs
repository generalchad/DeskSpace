//! Pure geometry for the Scroll animation (ROADMAP D12): curling a space's
//! body into a shaded cylinder along the rolling edge.

use std::f32::consts::{FRAC_PI_2, PI};

/// How many bands the front half of the scroll cylinder is sliced into.
pub const SCROLL_STRIPS: usize = 24;
/// The cylinder's smallest radius at 96 DPI, when rolling begins.
pub const SCROLL_RADIUS_MIN: f32 = 6.0;
/// The cylinder's largest radius at 96 DPI, once enough of the body has wound.
pub const SCROLL_RADIUS_MAX: f32 = 28.0;
/// How quickly the roll thickens with rolled length at 96 DPI (pixels squared
/// per pixel of rolled length).
const SCROLL_THICKNESS_GROWTH: f32 = 1.5;

/// One horizontal or vertical band of the curled cylinder, along the rolling
/// axis only: the source slice in the space's snapshot, the destination slice
/// in space coordinates, and its lighting (`cos θ`, 0 at the rims, 1 at the
/// middle).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Strip {
    pub src: (f32, f32),
    pub dst: (f32, f32),
    pub shade: f32,
}

/// The cylinder's radius in physical pixels for `rolled_px` of rolled length
/// at display `scale` (1.0 is 96 DPI): grows with the square root of the
/// rolled length between `SCROLL_RADIUS_MIN` and `SCROLL_RADIUS_MAX` times
/// `scale`.
pub fn scroll_radius(rolled_px: f32, scale: f32) -> f32 {
    let scale = scale.max(0.1);
    let logical = (rolled_px / scale).max(0.0);
    let radius = (SCROLL_RADIUS_MIN * SCROLL_RADIUS_MIN + logical * SCROLL_THICKNESS_GROWTH).sqrt();
    radius.clamp(SCROLL_RADIUS_MIN, SCROLL_RADIUS_MAX) * scale
}

/// Slices the cylinder's front half (`θ` from `-π/2` to `π/2`) into
/// `SCROLL_STRIPS` contiguous bands into `out`, with no allocation.
///
/// `progress` runs from 0 (fully open; nothing rolled, no source rows used) to
/// 1 (fully rolled into `body.0`). `body` is `(anchor, free_end)` along the
/// rolling axis in space coordinates (`anchor < free_end` when rolling toward
/// Top or Left, `anchor > free_end` when rolling toward Bottom or Right).
pub fn scroll_strips(
    progress: f32,
    body: (f32, f32),
    radius: f32,
    out: &mut [Strip; SCROLL_STRIPS],
) {
    let progress = progress.clamp(0.0, 1.0);
    let (anchor, free_end) = body;
    let span = free_end - anchor;
    let edge = free_end - progress * span;
    let dir = if span >= 0.0 { 1.0 } else { -1.0 };
    let body_min = anchor.min(free_end);
    let body_max = anchor.max(free_end);

    if progress <= 0.0 || span.abs() <= 0.0 || radius <= 0.0 {
        for strip in out.iter_mut() {
            *strip = Strip {
                src: (edge, edge),
                dst: (edge, edge),
                shade: 1.0,
            };
        }
        return;
    }

    let step = PI / SCROLL_STRIPS as f32;
    for (index, strip) in out.iter_mut().enumerate() {
        let theta0 = -FRAC_PI_2 + index as f32 * step;
        let theta1 = theta0 + step;
        let theta_mid = 0.5 * (theta0 + theta1);

        let dst0 = edge + dir * radius * theta0.sin();
        let dst1 = edge + dir * radius * theta1.sin();

        let arc0 = radius * (theta0 + FRAC_PI_2);
        let arc1 = radius * (theta1 + FRAC_PI_2);
        let src0 = (edge + dir * arc0).clamp(body_min, body_max);
        let src1 = (edge + dir * arc1).clamp(body_min, body_max);

        let shade = theta_mid.cos().clamp(0.0, 1.0);
        *strip = Strip {
            src: (src0, src1),
            dst: (dst0, dst1),
            shade,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radius_grows_with_rolled_length_and_stays_in_range() {
        assert_eq!(scroll_radius(0.0, 1.0), SCROLL_RADIUS_MIN);
        assert_eq!(scroll_radius(-50.0, 1.0), SCROLL_RADIUS_MIN);
        let small = scroll_radius(40.0, 1.0);
        let medium = scroll_radius(160.0, 1.0);
        let huge = scroll_radius(100_000.0, 1.0);
        assert!(small > SCROLL_RADIUS_MIN);
        assert!(medium > small);
        assert_eq!(huge, SCROLL_RADIUS_MAX);
        // Scales linearly with the display scale.
        assert!((scroll_radius(0.0, 1.5) - SCROLL_RADIUS_MIN * 1.5).abs() < 1e-4);
        assert!((scroll_radius(100_000.0, 1.5) - SCROLL_RADIUS_MAX * 1.5).abs() < 1e-4);
    }

    #[test]
    fn at_progress_zero_nothing_is_rolled_and_no_source_rows_are_used() {
        let mut strips = [Strip::default(); SCROLL_STRIPS];
        let radius = scroll_radius(0.0, 1.0);
        assert_eq!(radius, SCROLL_RADIUS_MIN);
        scroll_strips(0.0, (32.0, 232.0), radius, &mut strips);
        for strip in strips {
            assert_eq!(strip.src.0, strip.src.1);
            assert_eq!(strip.dst.0, strip.dst.1);
            assert_eq!(strip.src.0, 232.0);
        }
    }

    #[test]
    fn bands_are_contiguous_in_order_within_radius_and_peak_in_the_middle() {
        let mut strips = [Strip::default(); SCROLL_STRIPS];
        let body = (32.0, 432.0);
        let progress = 0.5;
        let edge = 232.0;
        let radius = scroll_radius(200.0, 1.0);
        scroll_strips(progress, body, radius, &mut strips);

        // Sources start at the edge's row.
        assert!((strips[0].src.0 - edge).abs() < 1e-4);

        for (index, strip) in strips.iter().enumerate() {
            // Destination lies within `radius` of the edge.
            assert!(strip.dst.0 >= edge - radius - 1e-3);
            assert!(strip.dst.1 <= edge + radius + 1e-3);
            assert!(strip.dst.1 > strip.dst.0, "in order at {index}");
            assert!(
                strip.src.1 >= strip.src.0,
                "sources non-decreasing at {index}"
            );
            if index + 1 < SCROLL_STRIPS {
                assert!(
                    (strip.dst.1 - strips[index + 1].dst.0).abs() < 1e-4,
                    "contiguous dst at {index}"
                );
                assert!(
                    (strip.src.1 - strips[index + 1].src.0).abs() < 1e-4,
                    "contiguous src at {index}"
                );
            }
        }

        // Shade peaks in the middle bands and is darkest at the rims.
        let mid = SCROLL_STRIPS / 2;
        assert!(strips[mid].shade > 0.99);
        assert!(strips[mid - 1].shade > 0.99);
        assert!(strips[0].shade < 0.2);
        assert!(strips[SCROLL_STRIPS - 1].shade < 0.2);
        assert!((strips[0].shade - strips[SCROLL_STRIPS - 1].shade).abs() < 1e-4);
    }

    #[test]
    fn reversed_body_rolls_toward_bottom_or_right() {
        let mut strips = [Strip::default(); SCROLL_STRIPS];
        let body = (400.0, 0.0);
        let progress = 0.5;
        let edge = 200.0;
        let radius = 20.0;
        scroll_strips(progress, body, radius, &mut strips);

        assert!((strips[0].src.0 - edge).abs() < 1e-4);
        assert!((strips[0].dst.0 - (edge + radius)).abs() < 1e-3);
        assert!((strips[SCROLL_STRIPS - 1].dst.1 - (edge - radius)).abs() < 1e-3);
        for pair in strips.windows(2) {
            assert!((pair[0].dst.1 - pair[1].dst.0).abs() < 1e-4);
        }
    }
}
