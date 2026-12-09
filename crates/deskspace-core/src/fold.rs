//! Per-space fold policy and compact folded title-bar geometry (ROADMAP D35).

use serde::{Deserialize, Serialize};

use crate::geometry::Rect;
use crate::lenient::known_or_default;

/// Default delay before hovering a folded space unfolds it, in milliseconds.
pub const FOLD_HOVER_DELAY_DEFAULT: u16 = 250;
/// Bounds for `FoldSettings::hover_delay_ms`.
pub const FOLD_HOVER_DELAY_RANGE: (u16, u16) = (0, 2000);
/// Bounds for `FoldSettings::idle_fold_secs` (`0` = disabled).
pub const FOLD_IDLE_SECS_RANGE: (u16, u16) = (0, 3600);

/// How a folded space opens on pointer interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoldOpenMode {
    /// Fold and unfold only when the user explicitly toggles it.
    #[default]
    Manual,
    /// Temporarily unfold when the pointer rests over the folded title bar.
    Hover,
    /// Temporarily unfold on a plain click on the folded title bar.
    Click,
}

/// Which horizontal edge of `Space.rect` a compact folded title bar hugs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoldAnchor {
    #[default]
    Left,
    Center,
    Right,
}

/// Per-space fold behavior and compact-bar options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldSettings {
    #[serde(deserialize_with = "known_or_default")]
    pub open_mode: FoldOpenMode,
    /// Delay before `FoldOpenMode::Hover` unfolds, in milliseconds (`0` = instant).
    pub hover_delay_ms: u16,
    /// Seconds without interaction before an open space folds (`0` = off).
    pub idle_fold_secs: u16,
    /// Shrink the folded title bar horizontally to fit its title and chrome.
    pub compact: bool,
    /// Horizontal anchor of a compact folded title bar relative to `Space.rect`.
    #[serde(deserialize_with = "known_or_default")]
    pub anchor: FoldAnchor,
}

impl Default for FoldSettings {
    fn default() -> Self {
        Self {
            open_mode: FoldOpenMode::Manual,
            hover_delay_ms: FOLD_HOVER_DELAY_DEFAULT,
            idle_fold_secs: 0,
            compact: false,
            anchor: FoldAnchor::Left,
        }
    }
}

impl FoldSettings {
    /// Whether every field matches the default, so `PersistedSpace` can omit it.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Returns a copy with numeric fields clamped to their valid ranges.
    pub fn clamped(self) -> Self {
        Self {
            hover_delay_ms: self
                .hover_delay_ms
                .clamp(FOLD_HOVER_DELAY_RANGE.0, FOLD_HOVER_DELAY_RANGE.1),
            idle_fold_secs: self
                .idle_fold_secs
                .clamp(FOLD_IDLE_SECS_RANGE.0, FOLD_IDLE_SECS_RANGE.1),
            ..self
        }
    }
}

/// Computes the compact folded title-bar rectangle inside `space_rect` for a
/// title `desired_width` wide, clamped between a small legible floor and
/// `space_rect.width` and aligned to `anchor`.
pub fn compact_title_rect(
    space_rect: Rect,
    title_height: i32,
    desired_width: i32,
    anchor: FoldAnchor,
) -> Rect {
    if space_rect.width <= 0 {
        return Rect::new(space_rect.x, space_rect.y, 0, title_height);
    }
    let min_width = (title_height * 3).max(80).min(space_rect.width);
    let width = desired_width.clamp(min_width, space_rect.width);
    let x = match anchor {
        FoldAnchor::Left => space_rect.x,
        FoldAnchor::Center => space_rect.x + (space_rect.width - width) / 2,
        FoldAnchor::Right => space_rect.right() - width,
    };
    Rect::new(x, space_rect.y, width, title_height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_clamping_keep_ranges_valid() {
        let def = FoldSettings::default();
        assert!(def.is_default());
        assert_eq!(def.open_mode, FoldOpenMode::Manual);
        assert_eq!(def.hover_delay_ms, FOLD_HOVER_DELAY_DEFAULT);
        assert_eq!(def.idle_fold_secs, 0);
        assert!(!def.compact);
        assert_eq!(def.anchor, FoldAnchor::Left);

        let out_of_range = FoldSettings {
            open_mode: FoldOpenMode::Hover,
            hover_delay_ms: 9999,
            idle_fold_secs: 9999,
            compact: true,
            anchor: FoldAnchor::Right,
        }
        .clamped();
        assert_eq!(out_of_range.hover_delay_ms, FOLD_HOVER_DELAY_RANGE.1);
        assert_eq!(out_of_range.idle_fold_secs, FOLD_IDLE_SECS_RANGE.1);
    }

    #[test]
    fn compact_title_rect_anchors_and_clamps_width() {
        let space = Rect::new(100, 200, 400, 300);
        assert_eq!(
            compact_title_rect(space, 28, 160, FoldAnchor::Left),
            Rect::new(100, 200, 160, 28)
        );
        assert_eq!(
            compact_title_rect(space, 28, 160, FoldAnchor::Center),
            Rect::new(220, 200, 160, 28)
        );
        assert_eq!(
            compact_title_rect(space, 28, 160, FoldAnchor::Right),
            Rect::new(340, 200, 160, 28)
        );
        // Too small clamps to floor (max(80, 28*3) = 84); too large clamps to space width.
        assert_eq!(
            compact_title_rect(space, 28, 10, FoldAnchor::Left).width,
            84
        );
        assert_eq!(
            compact_title_rect(space, 28, 900, FoldAnchor::Right),
            Rect::new(100, 200, 400, 28)
        );
    }
}
