//! Pure wallpaper placement, color unpacking, and animation-step math.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RectI {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let (left, top) = (self.left.max(other.left), self.top.max(other.top));
        let (right, bottom) = (self.right.min(other.right), self.bottom.min(other.bottom));
        (right > left && bottom > top).then_some(Self {
            left,
            top,
            right,
            bottom,
        })
    }

    pub fn union_all(rects: &[Self]) -> Self {
        let mut it = rects
            .iter()
            .copied()
            .filter(|r| r.right > r.left && r.bottom > r.top);
        let Some(mut acc) = it.next() else {
            return Self {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
        };
        for r in it {
            acc = Self {
                left: acc.left.min(r.left),
                top: acc.top.min(r.top),
                right: acc.right.max(r.right),
                bottom: acc.bottom.max(r.bottom),
            };
        }
        acc
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Center,
    Tile,
    Stretch,
    Fit,
    Fill,
    Span,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WallpaperDraw {
    /// `[left, top, right, bottom]` in monitor-local pixels.
    Single([f32; 4]),
    Tiled {
        offset_x: f32,
        offset_y: f32,
    },
}

pub fn compute_placement(
    position: Position,
    image_w: u32,
    image_h: u32,
    monitor: RectI,
    virtual_screen: RectI,
) -> WallpaperDraw {
    let (mw, mh) = (
        monitor.width().max(1) as f32,
        monitor.height().max(1) as f32,
    );
    if image_w == 0 || image_h == 0 {
        return WallpaperDraw::Single([0.0, 0.0, mw, mh]);
    }
    let (iw, ih) = (image_w as f32, image_h as f32);
    let centered = |w: f32, h: f32, aw: f32, ah: f32, ox: f32, oy: f32| {
        let (l, t) = (ox + (aw - w) * 0.5, oy + (ah - h) * 0.5);
        [l, t, l + w, t + h]
    };
    match position {
        Position::Center => WallpaperDraw::Single(centered(iw, ih, mw, mh, 0.0, 0.0)),
        Position::Stretch => WallpaperDraw::Single([0.0, 0.0, mw, mh]),
        Position::Fit => {
            let s = (mw / iw).min(mh / ih);
            WallpaperDraw::Single(centered(iw * s, ih * s, mw, mh, 0.0, 0.0))
        }
        Position::Fill => {
            let s = (mw / iw).max(mh / ih);
            WallpaperDraw::Single(centered(iw * s, ih * s, mw, mh, 0.0, 0.0))
        }
        Position::Span => {
            let (vw, vh) = (
                virtual_screen.width().max(1) as f32,
                virtual_screen.height().max(1) as f32,
            );
            let s = (vw / iw).max(vh / ih);
            let (ox, oy) = (
                (virtual_screen.left - monitor.left) as f32,
                (virtual_screen.top - monitor.top) as f32,
            );
            WallpaperDraw::Single(centered(iw * s, ih * s, vw, vh, ox, oy))
        }
        Position::Tile => WallpaperDraw::Tiled {
            offset_x: -(monitor.left.rem_euclid(image_w as i32) as f32),
            offset_y: -(monitor.top.rem_euclid(image_h as i32) as f32),
        },
    }
}

pub fn colorref_to_rgba(c: u32) -> [f32; 4] {
    [
        (c & 0xFF) as f32 / 255.0,
        ((c >> 8) & 0xFF) as f32 / 255.0,
        ((c >> 16) & 0xFF) as f32 / 255.0,
        1.0,
    ]
}

pub const HALF_TICKS: u32 = 60;
pub const HOLD_TICKS: u32 = 45;
pub const TOTAL_TICKS: u32 = 2 * HALF_TICKS + HOLD_TICKS;

pub fn shown(tick: u32) -> f32 {
    if tick < HALF_TICKS {
        1.0 - tick as f32 / HALF_TICKS as f32
    } else if tick < HALF_TICKS + HOLD_TICKS {
        0.0
    } else {
        ((tick - HALF_TICKS - HOLD_TICKS) as f32 / HALF_TICKS as f32).min(1.0)
    }
}

pub fn shuffled(count: usize) -> Vec<usize> {
    let step = (1..count)
        .rev()
        .find(|s| gcd(*s, count) == 1 && *s < count * 2 / 3)
        .unwrap_or(1);
    (0..count).map(|i| (i * step + 7) % count).collect()
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: RectI = RectI {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    fn assert_rect_close(actual: [f32; 4], expected: [f32; 4]) {
        for i in 0..4 {
            assert!(
                (actual[i] - expected[i]).abs() < 1e-3,
                "idx {i}: {actual:?} vs {expected:?}"
            );
        }
    }

    #[test]
    fn placement_center_stretch_fit_fill() {
        assert_eq!(
            compute_placement(Position::Center, 1000, 500, MON, MON),
            WallpaperDraw::Single([460.0, 290.0, 1460.0, 790.0])
        );
        assert_eq!(
            compute_placement(Position::Stretch, 800, 600, MON, MON),
            WallpaperDraw::Single([0.0, 0.0, 1920.0, 1080.0])
        );
        let WallpaperDraw::Single(fit) = compute_placement(Position::Fit, 2000, 1000, MON, MON)
        else {
            panic!("expected Single")
        };
        assert_rect_close(fit, [0.0, 60.0, 1920.0, 1020.0]);
        let WallpaperDraw::Single(fill) = compute_placement(Position::Fill, 1000, 1000, MON, MON)
        else {
            panic!("expected Single")
        };
        assert_rect_close(fill, [0.0, -420.0, 1920.0, 1500.0]);
    }

    #[test]
    fn placement_span_and_tile_across_monitors() {
        let left_mon = RectI {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let virtual_screen = RectI::union_all(&[left_mon, MON]);
        assert_eq!(
            virtual_screen,
            RectI {
                left: -1920,
                top: 0,
                right: 1920,
                bottom: 1080,
            }
        );
        let WallpaperDraw::Single(on_left) =
            compute_placement(Position::Span, 3840, 1080, left_mon, virtual_screen)
        else {
            panic!("expected Single")
        };
        assert_rect_close(on_left, [0.0, 0.0, 3840.0, 1080.0]);
        let WallpaperDraw::Single(on_right) =
            compute_placement(Position::Span, 3840, 1080, MON, virtual_screen)
        else {
            panic!("expected Single")
        };
        assert_rect_close(on_right, [-1920.0, 0.0, 1920.0, 1080.0]);
        let tile_mon = RectI {
            left: -100,
            top: 50,
            right: 1820,
            bottom: 1130,
        };
        assert_eq!(
            compute_placement(Position::Tile, 256, 256, tile_mon, tile_mon),
            WallpaperDraw::Tiled {
                offset_x: -156.0,
                offset_y: -50.0,
            }
        );
    }

    #[test]
    fn colorref_and_animation_helpers() {
        let rgba = colorref_to_rgba(0x0010_80FF);
        assert!((rgba[0] - 1.0).abs() < 1e-4);
        assert!((rgba[1] - 128.0 / 255.0).abs() < 1e-4);
        assert!((rgba[2] - 16.0 / 255.0).abs() < 1e-4);
        assert_eq!(rgba[3], 1.0);
        assert!((shown(0) - 1.0).abs() < 1e-4);
        assert_eq!(shown(HALF_TICKS), 0.0);
        assert_eq!(shown(HALF_TICKS + HOLD_TICKS - 1), 0.0);
        assert!((shown(TOTAL_TICKS) - 1.0).abs() < 1e-4);
        let mut order = shuffled(24 * 16);
        order.sort_unstable();
        assert_eq!(order, (0..24 * 16).collect::<Vec<_>>());
    }
}
