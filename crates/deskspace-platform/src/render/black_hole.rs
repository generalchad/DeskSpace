//! Pure spiral transform math and dark event-horizon disk painting for the
//! Black hole animation effect (ROADMAP D12).

use std::f32::consts::TAU;

use deskspace_core::geometry::Size;

use crate::render::flames::Rows;

/// Visual transform and opacity for one frame of the Black hole effect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spiral {
    /// Clockwise rotation around the space's center, in radians.
    pub(crate) rotation: f32,
    /// Uniform shrink factor (`1.0` at rest -> `0.0` vanished).
    pub(crate) scale: f32,
    /// Content/backdrop opacity (`1.0` at rest -> `0.0` vanished).
    pub(crate) opacity: f32,
}

/// Computes the space's rotation, scale, and opacity when `gone` (`0.0..=1.0`)
/// of the way into the black hole.
pub(crate) fn spiral(gone: f32) -> Spiral {
    let g = gone.clamp(0.0, 1.0);
    Spiral {
        rotation: 1.5 * TAU * g * g,
        scale: (1.0 - g).powf(1.5),
        opacity: 1.0 - smoothstep(0.65, 1.0, g),
    }
}

/// Radius in pixels of the dark event-horizon disk at `gone` (`0.0..=1.0`).
pub(crate) fn disk_radius(gone: f32, space_size: Size) -> f32 {
    let g = gone.clamp(0.0, 1.0);
    if g <= 0.0 || g >= 1.0 {
        return 0.0;
    }
    let open = smoothstep(0.0, 0.22, g);
    let close = 1.0 - smoothstep(0.72, 1.0, g);
    let min_side = space_size.width.min(space_size.height).max(0) as f32;
    min_side * 0.24 * open * close
}

/// Paints the centered event-horizon disk and soft swirling rim into `pixels`
/// (`size.0` x `size.1` premultiplied BGRA) and returns the touched rows.
pub(crate) fn paint(pixels: &mut [u32], size: (i32, i32), gone: f32, time: f32) -> Rows {
    let (width, height) = size;
    if width <= 0 || height <= 0 {
        return Rows::NONE;
    }
    let core_r = disk_radius(gone, Size::new(width, height));
    if core_r <= 0.5 {
        return Rows::NONE;
    }

    let outer_r = core_r * 1.48;
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    let y0 = ((cy - outer_r - 2.0).floor() as i32).clamp(0, height);
    let y1 = ((cy + outer_r + 2.0).ceil() as i32).clamp(0, height);
    let x0 = ((cx - outer_r - 2.0).floor() as i32).clamp(0, width);
    let x1 = ((cx + outer_r + 2.0).ceil() as i32).clamp(0, width);
    if x0 >= x1 || y0 >= y1 {
        return Rows::NONE;
    }

    let feather = 1.5_f32;
    let ring_width = (outer_r - core_r).max(1.0);
    let spin = time * 3.5 + gone * 6.0;

    for y in y0..y1 {
        let dy = y as f32 + 0.5 - cy;
        let row = y as usize * width as usize;
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > outer_r + feather {
                continue;
            }

            let core_alpha =
                (1.0 - smoothstep(core_r - feather, core_r + feather * 0.5, dist)).clamp(0.0, 1.0);

            let rim_band = if dist > core_r * 0.85 && dist < outer_r {
                let u = ((dist - core_r * 0.85) / (outer_r - core_r * 0.85)).clamp(0.0, 1.0);
                let envelope = (u * std::f32::consts::PI).sin().powf(1.4);
                let angle = dy.atan2(dx) - spin;
                let arm = 0.65 + 0.35 * (3.0 * angle - (dist - core_r) * (4.0 / ring_width)).sin();
                (envelope * arm * 0.85).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let alpha = (core_alpha + rim_band * (1.0 - core_alpha)).clamp(0.0, 1.0);
            if alpha <= 0.004 {
                continue;
            }
            let glow = (rim_band * (1.0 - core_alpha * 0.9)).clamp(0.0, 1.0);
            let radial = ((dist - core_r) / ring_width).clamp(0.0, 1.0);
            // Warm amber inner rim transitioning into deep violet outer corona (premultiplied BGRA).
            let r = ((255.0 * (1.0 - radial) + 125.0 * radial) * glow).round() as u32;
            let g = ((165.0 * (1.0 - radial) + 85.0 * radial) * glow).round() as u32;
            let b = ((85.0 * (1.0 - radial) + 235.0 * radial) * glow).round() as u32;
            let a = (alpha * 255.0).round() as u32;
            pixels[row + x as usize] = (a << 24) | (r.min(a) << 16) | (g.min(a) << 8) | b.min(a);
        }
    }

    Rows::new(y0 as u32, y1 as u32)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_starts_at_identity_and_collapses_at_end() {
        let start = spiral(0.0);
        assert_eq!(start.rotation, 0.0);
        assert_eq!(start.scale, 1.0);
        assert_eq!(start.opacity, 1.0);

        let end = spiral(1.0);
        assert_eq!(end.scale, 0.0);
        assert_eq!(end.opacity, 0.0);
        assert!(end.rotation > 0.0);

        let mut prev = start;
        for step in 1..=10 {
            let cur = spiral(step as f32 / 10.0);
            assert!(cur.rotation >= prev.rotation);
            assert!(cur.scale <= prev.scale);
            assert!(cur.opacity <= prev.opacity);
            prev = cur;
        }
    }

    #[test]
    fn disk_opens_in_middle_and_closes_at_endpoints() {
        let size = Size::new(400, 300);
        assert_eq!(disk_radius(0.0, size), 0.0);
        assert_eq!(disk_radius(1.0, size), 0.0);
        let mid = disk_radius(0.5, size);
        assert!(mid > 20.0 && mid < 150.0);
    }

    #[test]
    fn paint_draws_center_only_while_disk_is_open() {
        let (w, h) = (120, 120);
        let mut pixels = vec![0u32; (w * h) as usize];
        assert_eq!(paint(&mut pixels, (w, h), 0.0, 0.0), Rows::NONE);
        assert_eq!(paint(&mut pixels, (w, h), 1.0, 0.0), Rows::NONE);

        let rows = paint(&mut pixels, (w, h), 0.5, 0.25);
        assert!(!rows.is_empty());
        let center = pixels[(h / 2) as usize * w as usize + (w / 2) as usize];
        assert_eq!(center, 0xFF00_0000);
        assert_eq!(pixels[0], 0);
    }
}
