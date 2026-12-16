use serde::{Deserialize, Serialize};

/// The accent a checked item check box is filled with when the system accent is
/// unknown. Explorer always fills a checked box with the accent; Windows blue
/// is the fallback.
pub const CHECK_ACCENT: Color = Color::rgb(0x00, 0x78, 0xD4);

/// How many recently picked colors the color picker shows and the config
/// keeps.
pub const RECENT_COLORS_LIMIT: usize = 14;

/// The default rubber-band selection box color. Explorer draws the box in the
/// system highlight color; Windows blue is what it resolves to by default.
pub const MARQUEE_COLOR_DEFAULT: Color = Color::rgb(0x00, 0x78, 0xD4);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

const fn mix_channel(a: u8, b: u8, weight: u8) -> u8 {
    let w = weight as u16;
    let inv = 255 - w;
    ((a as u16 * inv + b as u16 * w + 127) / 255) as u8
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// Scales the alpha channel by `factor / 255`.
    pub const fn fade(self, factor: u8) -> Self {
        self.with_alpha(((self.a as u16 * factor as u16 + 127) / 255) as u8)
    }

    /// Blends `other` over `self` by `weight` in `0..=255` (opaque result).
    pub const fn mix_rgb(self, other: Self, weight: u8) -> Self {
        Self::rgb(
            mix_channel(self.r, other.r, weight),
            mix_channel(self.g, other.g, weight),
            mix_channel(self.b, other.b, weight),
        )
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
    }

    pub fn to_rgb_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        let parse = |s: &str| u8::from_str_radix(s, 16).ok();
        match hex.len() {
            6 => Some(Self::rgb(
                parse(&hex[0..2])?,
                parse(&hex[2..4])?,
                parse(&hex[4..6])?,
            )),
            8 => Some(Self::rgba(
                parse(&hex[0..2])?,
                parse(&hex[2..4])?,
                parse(&hex[4..6])?,
                parse(&hex[6..8])?,
            )),
            _ => None,
        }
    }

    /// Relative luminance per WCAG 2.x, in `0.0..=1.0`.
    /// https://www.w3.org/TR/WCAG21/#dfn-relative-luminance
    pub fn luminance(self) -> f32 {
        fn channel(value: u8) -> f32 {
            let c = value as f32 / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    /// Converts to HSV, dropping alpha.
    /// https://en.wikipedia.org/wiki/HSL_and_HSV#From_RGB
    pub fn to_hsv(self) -> Hsv {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let hue = if delta == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / delta) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        Hsv {
            h: if hue < 0.0 { hue + 360.0 } else { hue },
            s: if max == 0.0 { 0.0 } else { delta / max },
            v: max,
        }
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

/// A color in HSV: hue in degrees `0..360`, saturation and value in `0.0..=1.0`.
/// The color picker edits in this space so dragging saturation or value keeps
/// the hue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    /// Converts back to RGB with the given alpha. Out-of-range components are
    /// clamped so a pointer mapping at the edge of a control is safe.
    /// https://en.wikipedia.org/wiki/HSL_and_HSV#HSV_to_RGB
    pub fn to_color(self, a: u8) -> Color {
        let h = self.h.rem_euclid(360.0);
        let s = self.s.clamp(0.0, 1.0);
        let v = self.v.clamp(0.0, 1.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        let (r, g, b) = match h as u32 / 60 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let channel = |value: f32| ((value + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Color::rgba(channel(r), channel(g), channel(b), a)
    }
}

/// Converts a percentage (clamped to 100) into an alpha byte.
pub const fn percent_to_alpha(percent: u8) -> u8 {
    let percent = if percent > 100 { 100 } else { percent };
    ((percent as u16 * 255 + 50) / 100) as u8
}

/// Puts `color` at the front of `recent`, dropping an earlier copy of it and
/// anything past `RECENT_COLORS_LIMIT`.
pub fn remember_color(recent: &mut Vec<Color>, color: Color) {
    recent.retain(|existing| *existing != color);
    recent.insert(0, color);
    recent.truncate(RECENT_COLORS_LIMIT);
}
