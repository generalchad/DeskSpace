//! Pure spiral transform math and astrophysical event-horizon / accretion
//! rendering for the Black hole animation effect (`ROADMAP D12`).
//!
//! Draws inside the space's own rect with fast, trig-free math:
//! - Pitch-black gravitational shadow (`rho < 1.0`)
//! - Razor-thin incandescent photon ring (`rho ~ 1.02`) with Doppler beaming
//! - Gravitationally lensed upper arch and fainter lower mirror arch
//! - Subtle Einstein lensing halo fading smoothly to zero before `MAX_RHO`
//! - Inclined foreground equatorial accretion belt slicing across the shadow

use std::f32::consts::TAU;

use deskspace_core::geometry::Size;

use crate::render::flames::Rows;
use crate::render::math::{lerp, smoothstep};

/// Disk inclination tilt on screen (~-16 degrees).
const TILT_RAD: f32 = -0.28;
/// Vertical squash factor of the foreground equatorial belt.
const DISK_SQUASH: f32 = 0.22;
/// Relativistic azimuthal velocity fraction for Doppler beaming (`v/c`).
const DOPPLER_BETA: f32 = 0.36;
/// Maximum normalized radius in units of `core_r` (`<= 0.40 * min_side` at peak).
const MAX_RHO: f32 = 2.35;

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
        opacity: 1.0 - smooth_range(0.65, 1.0, g),
    }
}

/// Envelope (`0.0..=1.0`) controlling how wide the singularity opens at `gone`.
fn hole_envelope(gone: f32) -> f32 {
    let g = gone.clamp(0.0, 1.0);
    if g <= 0.0 || g >= 1.0 {
        return 0.0;
    }
    let open = smooth_range(0.0, 0.22, g);
    let close = 1.0 - smooth_range(0.72, 1.0, g);
    open * close
}

/// Radius in pixels of the dark event-horizon shadow at `gone` (`0.0..=1.0`).
pub(crate) fn disk_radius(gone: f32, space_size: Size) -> f32 {
    let env = hole_envelope(gone);
    if env <= 0.0 {
        return 0.0;
    }
    let min_side = space_size.width.min(space_size.height).max(0) as f32;
    (min_side * 0.17).min(58.0) * env
}

/// Paints the centered singularity, photon ring, lensed arches, and tilted
/// foreground accretion belt into `pixels` (`size.0` x `size.1` premultiplied
/// BGRA) and returns the touched rows.
pub(crate) fn paint(pixels: &mut [u32], size: (i32, i32), gone: f32, time: f32) -> Rows {
    let (width, height) = size;
    if width <= 0 || height <= 0 {
        return Rows::NONE;
    }
    let core_r = disk_radius(gone, Size::new(width, height));
    if core_r <= 0.5 {
        return Rows::NONE;
    }

    let env = hole_envelope(gone);
    let outer_r = core_r * MAX_RHO;
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    let y0 = ((cy - outer_r - 2.0).floor() as i32).clamp(0, height);
    let y1 = ((cy + outer_r + 2.0).ceil() as i32).clamp(0, height);
    let x0 = ((cx - outer_r - 2.0).floor() as i32).clamp(0, width);
    let x1 = ((cx + outer_r + 2.0).ceil() as i32).clamp(0, width);
    if x0 >= x1 || y0 >= y1 {
        return Rows::NONE;
    }

    let inv_r = 1.0 / core_r;
    let aa = (1.35 * inv_r).clamp(0.015, 0.25);
    let (sin_t, cos_t) = TILT_RAD.sin_cos();
    let ux = cos_t * inv_r;
    let uy = sin_t * inv_r;
    let vx = -sin_t * inv_r;
    let vy = cos_t * inv_r;
    let max_rho2 = MAX_RHO * MAX_RHO;
    let spin_turns = time * 0.55 + gone * 1.0;
    let env_bright = (0.48 + 0.52 * env).clamp(0.0, 1.0);
    let inv_squash = 1.0 / DISK_SQUASH;
    let stride = width as usize;

    for y in y0..y1 {
        let dy = y as f32 + 0.5 - cy;
        let row = y as usize * stride;
        let u_row = dy * uy;
        let v_row = dy * vy;
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - cx;
            let u = dx * ux + u_row;
            let v = dx * vx + v_row;
            let rho2 = u * u + v * v;
            if rho2 > max_rho2 {
                continue;
            }
            let rho = rho2.sqrt();

            // Interior points inside the shadow (`rho < 1 - aa`) outside the
            // tilted foreground belt (`v` in `-0.06..=0.68`) are pure black.
            if rho < 1.0 - aa && !(-0.06..=0.68).contains(&v) {
                pixels[row + x as usize] = 0xFF00_0000;
                continue;
            }

            if let Some(argb) = shade_pixel(u, v, rho, aa, inv_squash, spin_turns, time, env_bright)
            {
                pixels[row + x as usize] = argb;
            }
        }
    }

    Rows::new(y0 as u32, y1 as u32)
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn shade_pixel(
    u: f32,
    v: f32,
    rho: f32,
    aa: f32,
    inv_squash: f32,
    spin_turns: f32,
    time: f32,
    env_bright: f32,
) -> Option<u32> {
    let halo_fade = 1.0 - ramp(rho, 1.55, 1.0 / (MAX_RHO - 0.03 - 1.55));
    if halo_fade <= 0.002 && rho > 1.0 {
        return None;
    }

    let inv_rho = if rho > 0.001 { 1.0 / rho } else { 0.0 };
    let cos_az = -u * inv_rho;
    let doppler = 1.0 / (1.0 - DOPPLER_BETA * cos_az);
    let beam = (doppler * doppler).clamp(0.36, 2.70);
    let heat_shift = ((beam - 0.5) * (1.0 / 1.85)).clamp(0.0, 1.0);

    // 1. Pitch-black gravitational shadow (`1.0` inside, `0.0` outside).
    let shadow_alpha = 1.0 - ramp(rho, 1.0 - aa, 1.0 / (1.5 * aa));

    // 2. Occluded background layers (Einstein lensing halo, lensed arches, photon ring).
    let mut bg_i = 0.0_f32;
    let mut bg_heat = 0.0_f32;
    if shadow_alpha < 0.996 {
        let turns = diamond_turns(u, v);

        // 2a. Subtle Einstein lensing halo + caustic shimmer around `rho ~ 1.65`.
        let r_ex = (rho - 0.96).max(0.07);
        let corona = 0.14 / (r_ex * r_ex * r_ex.sqrt());
        let caustic = fast_bell((rho - 1.65) * 3.8) * 0.22;
        let caustic_mod = 0.65 + 0.35 * wave(turns * 2.0 + rho * 0.45 + time * 0.14);
        let halo_i = (corona + caustic * caustic_mod) * halo_fade * 0.68;
        bg_i += halo_i;
        bg_heat += halo_i * 0.26;

        // 2b. Upper gravitationally lensed arch (far side bent above shadow).
        let upper_mask = 1.0 - ramp(v, -0.08, 1.0 / 0.32);
        if upper_mask > 0.002 && rho > 0.94 && rho < 2.06 {
            let bell = ramp(rho, 0.95, 10.0) * (1.0 - ramp(rho, 1.15, 1.0 / 0.87));
            let shear = turns - spin_turns * 0.72 * inv_rho;
            let bands = 0.56
                + 0.28 * wave(rho * 4.2 + shear)
                + 0.16 * wave(rho * 8.0 - shear * 2.0 - time * 0.24);
            let upper_i = bell * upper_mask * bands.max(0.18) * beam * 0.96;
            bg_i += upper_i;
            bg_heat += upper_i * lerp(0.32, 0.88, heat_shift);
        }

        // 2c. Fainter lower mirror arch (underside bent underneath shadow).
        let lower_mask = ramp(v, -0.10, 1.0 / 0.32);
        if lower_mask > 0.002 && rho > 0.95 && rho < 1.62 {
            let bell = ramp(rho, 0.96, 1.0 / 0.07) * (1.0 - ramp(rho, 1.08, 1.0 / 0.52));
            let shear = turns + spin_turns * 0.68 * inv_rho;
            let bands = 0.58 + 0.42 * wave(rho * 4.8 + shear);
            let lower_i = bell * lower_mask * bands * beam * 0.48;
            bg_i += lower_i;
            bg_heat += lower_i * lerp(0.24, 0.72, heat_shift);
        }

        // 2d. Razor-thin incandescent photon ring hugging `rho == 1.02`.
        let ring_gauss = fast_bell((rho - 1.02) / (0.042 + aa * 0.30));
        if ring_gauss > 0.01 {
            let hotspot = 0.76
                + 0.14 * wave(turns * 2.0 - time * 0.70)
                + 0.12 * wave(turns * 3.0 - time * 0.92);
            let ring_i = ring_gauss * hotspot * (0.62 + 0.78 * beam) * 1.58;
            bg_i += ring_i;
            bg_heat += ring_i * lerp(0.55, 1.0, heat_shift);
        }
    }

    let behind_alpha = (shadow_alpha + bg_i.clamp(0.0, 1.0) * (1.0 - shadow_alpha)).clamp(0.0, 1.0);
    let behind_lum = bg_i * (1.0 - shadow_alpha * 0.94);
    let behind_temp = if bg_i > 0.001 {
        (bg_heat / bg_i).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (br, bg, bb) = blackbody_rgb(behind_lum * env_bright, behind_temp);

    // 3. Foreground equatorial accretion belt cutting cleanly across the shadow.
    let mut fg_lum_mask = 0.0_f32;
    let mut fg_r = 0.0_f32;
    let mut fg_g = 0.0_f32;
    let mut fg_b = 0.0_f32;
    if (-0.06..=0.68).contains(&v) {
        let dy_disk = v * inv_squash;
        let r_disk2 = u * u + dy_disk * dy_disk;
        if r_disk2 > 0.90 && r_disk2 < 5.42 {
            let r_disk = r_disk2.sqrt();
            let near_side = ramp(v, -0.06, 5.0);
            let isco_in = ramp(r_disk, 0.95, 1.0 / 0.15);
            let outer_fade = 1.0 - ramp(r_disk, 1.50, 1.0 / 0.82);
            let disk_env = isco_in * outer_fade * near_side;
            if disk_env > 0.003 {
                let phi_turns = diamond_turns(u, dy_disk);
                let inv_rd = 1.0 / r_disk;
                let kepler = phi_turns + spin_turns * 1.25 * inv_rd;
                let streaks = 0.52
                    + 0.28 * wave(r_disk * 4.5 + kepler * 2.0)
                    + 0.20 * wave(r_disk * 8.5 - kepler * 3.0);
                let inner_hot = 1.0 / (0.32 + (r_disk - 0.96).max(0.04));
                let c = -u * inv_rd;
                let d = 1.0 / (1.0 - DOPPLER_BETA * 1.12 * c);
                let disk_beam = (d * d).clamp(0.42, 2.90);
                let disk_heat = ((disk_beam - 0.4) * (1.0 / 1.95)).clamp(0.0, 1.0);
                let fg_lum = disk_env * inner_hot * streaks * disk_beam * 1.32 * env_bright;
                let temp = (lerp(0.28, 0.98, disk_heat) + inner_hot * 0.18).clamp(0.0, 1.0);
                fg_lum_mask = (disk_env * (0.60 + 0.40 * streaks) * halo_fade).clamp(0.0, 1.0);
                (fg_r, fg_g, fg_b) = blackbody_rgb(fg_lum, temp);
            }
        }
    }

    let total_alpha = (behind_alpha + fg_lum_mask * (1.0 - behind_alpha)).clamp(0.0, 1.0);
    if total_alpha <= 0.004 {
        return None;
    }
    let out_r = (br + fg_r * (1.0 - br * 0.25)).clamp(0.0, 1.0);
    let out_g = (bg + fg_g * (1.0 - bg * 0.25)).clamp(0.0, 1.0);
    let out_b = (bb + fg_b * (1.0 - bb * 0.25)).clamp(0.0, 1.0);

    let a = (total_alpha * 255.0).round() as u32;
    let r = ((out_r * 255.0).round() as u32).min(a);
    let g = ((out_g * 255.0).round() as u32).min(a);
    let b = ((out_b * 255.0).round() as u32).min(a);
    Some((a << 24) | (r << 16) | (g << 8) | b)
}

/// Filmic blackbody color ramp (molten crimson -> amber-orange -> white-gold).
#[inline(always)]
fn blackbody_rgb(luminance: f32, heat: f32) -> (f32, f32, f32) {
    if luminance <= 0.001 {
        return (0.0, 0.0, 0.0);
    }
    let tonemapped = luminance / (1.0 + luminance * 0.52);
    let white_hot = ramp(luminance, 0.50, 1.0 / 1.05);
    let t = (heat * 0.72 + white_hot * 0.58).clamp(0.0, 1.0);

    let (cr, cg, cb) = if t < 0.5 {
        let k = t * 2.0;
        (lerp(0.80, 1.0, k), lerp(0.18, 0.60, k), lerp(0.04, 0.14, k))
    } else {
        let k = (t - 0.5) * 2.0;
        (1.0, lerp(0.60, 0.96, k), lerp(0.14, 0.88, k))
    };

    (
        (cr * tonemapped).clamp(0.0, 1.0),
        (cg * tonemapped).clamp(0.0, 1.0),
        (cb * tonemapped).clamp(0.0, 1.0),
    )
}

/// Fast trig-free full-circle angle in `[0.0, 1.0)` turns.
#[inline(always)]
fn diamond_turns(x: f32, y: f32) -> f32 {
    let denom = x.abs() + y.abs();
    if denom <= 1e-6 {
        return 0.0;
    }
    let q = y / denom;
    if x >= 0.0 { q * 0.25 } else { 0.5 - q * 0.25 }
}

/// Fast parabolic sine wave (`-1.0..=1.0`) for `turns` in whole cycles.
#[inline(always)]
fn wave(turns: f32) -> f32 {
    let f = turns - turns.floor() - 0.5;
    16.0 * f * (0.5 - f.abs())
}

/// Fast rational bell approximating `exp(-d * d)`.
#[inline(always)]
fn fast_bell(d: f32) -> f32 {
    let x = d * d;
    1.0 / (1.0 + x + 0.5 * x * x)
}

#[inline(always)]
fn ramp(x: f32, edge0: f32, inv_span: f32) -> f32 {
    smoothstep(((x - edge0) * inv_span).clamp(0.0, 1.0))
}

#[inline]
fn smooth_range(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    ramp(x, edge0, 1.0 / (edge1 - edge0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(pixel: u32, shift: u32) -> u32 {
        (pixel >> shift) & 0xFF
    }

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
        assert!(mid > 20.0 && mid <= 72.0);
    }

    #[test]
    fn paint_draws_center_doppler_asymmetry_and_clear_borders() {
        let (w, h) = (360, 280);
        let mut pixels = vec![0u32; (w * h) as usize];
        assert_eq!(paint(&mut pixels, (w, h), 0.0, 0.0), Rows::NONE);
        assert_eq!(paint(&mut pixels, (w, h), 1.0, 0.0), Rows::NONE);

        let rows = paint(&mut pixels, (w, h), 0.5, 0.25);
        assert!(!rows.is_empty());

        let (cx, cy) = (w / 2, h / 2);
        let core_r = disk_radius(0.5, Size::new(w, h));
        // Upper dark crescent inside the shadow stays pitch black.
        let shadow_px = pixels[((cy - (core_r * 0.45) as i32) * w + cx) as usize];
        assert_eq!(shadow_px, 0xFF00_0000);

        // Space borders stay clean transparent (`0`).
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[(h as usize - 1) * w as usize + (w as usize - 1)], 0);

        // Relativistic Doppler beaming: approaching left disk wing (`u < 0`) is
        // brighter than receding right disk wing (`u > 0`).
        let left_lum: u32 = (0..10)
            .map(|i| {
                let x = (cx as f32 - core_r * (1.12 + i as f32 * 0.06)).round() as usize;
                let y = (cy as f32 + core_r * 0.26).round() as usize;
                let p = pixels[y * w as usize + x];
                channel(p, 16) + channel(p, 8) + channel(p, 0)
            })
            .sum();
        let right_lum: u32 = (0..10)
            .map(|i| {
                let x = (cx as f32 + core_r * (1.12 + i as f32 * 0.06)).round() as usize;
                let y = (cy as f32 - core_r * 0.26).round() as usize;
                let p = pixels[y * w as usize + x];
                channel(p, 16) + channel(p, 8) + channel(p, 0)
            })
            .sum();
        assert!(
            left_lum > right_lum,
            "Doppler approaching wing ({left_lum}) should outshine receding wing ({right_lum})"
        );

        // Premultiplied BGRA invariant on every painted pixel.
        for &p in &pixels {
            let a = channel(p, 24);
            assert!(channel(p, 16) <= a && channel(p, 8) <= a && channel(p, 0) <= a);
        }
    }

    fn over(src: u32, dst: u32) -> u32 {
        let rest = 255 - (src >> 24);
        let ch = |shift: u32| {
            let s = (src >> shift) & 0xFF;
            let d = (dst >> shift) & 0xFF;
            (s + (d * rest + 127) / 255).min(255)
        };
        0xFF00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
    }

    /// Writes a 3x3 preview sheet to `%TEMP%` and measures release CPU paint
    /// timings on small, medium, and large spaces.
    #[test]
    #[ignore = "writes black hole contact sheet and measures frame time; run by hand"]
    fn black_hole_sheet() {
        use std::time::Instant;
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

        // SAFETY: COM on this test thread for WIC PNG export.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }

        for (label, w, h) in [
            ("320x240", 320, 240),
            ("600x450", 600, 450),
            ("1200x900", 1200, 900),
        ] {
            let mut buf = vec![0u32; (w * h) as usize];
            let mut drawn = Rows::NONE;
            let iters = 30u32;
            let started = Instant::now();
            for i in 0..iters {
                drawn.clear(&mut buf, w as u32, h as u32);
                drawn = paint(&mut buf, (w, h), 0.5, i as f32 * 0.03);
            }
            let avg_ms = started.elapsed().as_secs_f64() * 1000.0 / f64::from(iters);
            println!("black_hole::paint {label}: {avg_ms:.2} ms/frame");
        }

        let (cw, ch) = (360u32, 260u32);
        let cols = 3u32;
        let mut sheet = vec![0xFF1C_222E_u32; (cw * cols * ch * cols) as usize];
        let mut cell = vec![0u32; (cw * ch) as usize];

        for idx in 0..9u32 {
            let gone = (idx + 1) as f32 / 10.0;
            let time = idx as f32 * 0.05;
            cell.fill(0);
            let _ = paint(&mut cell, (cw as i32, ch as i32), gone, time);
            let ox = (idx % cols) * cw;
            let oy = (idx / cols) * ch;
            for y in 0..ch {
                let dst_row = ((oy + y) * cw * cols + ox) as usize;
                let src_row = (y * cw) as usize;
                for x in 0..cw as usize {
                    let checker = if (x as u32 / 24 + y / 24).is_multiple_of(2) {
                        0xFF28_3040
                    } else {
                        0xFF1C_222E
                    };
                    sheet[dst_row + x] = over(cell[src_row + x], checker);
                }
            }
        }
        let path = std::env::temp_dir().join("deskspace-black-hole-sheet.png");
        crate::render::d2d::png::write_pixels(&sheet, cw * cols, ch * cols, &path)
            .expect("write black hole sheet");
        println!("{}", path.display());
    }
}
