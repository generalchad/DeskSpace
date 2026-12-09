//! Per-space tab chrome settings and pagination state (D45).

use serde::{Deserialize, Serialize};

use crate::lenient::known_or_default;

/// Allowed tab strip thickness range in logical pixels at 96 DPI.
pub const TAB_SIZE_RANGE: (u8, u8) = (20, 120);

/// Default tab strip thickness in logical pixels at 96 DPI.
pub const DEFAULT_TAB_SIZE: u8 = 28;

/// Edge of a space's body where the tab strip sits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabOrientation {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl TabOrientation {
    /// Whether tabs stack along a vertical edge (`Left` or `Right`).
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// Per-space tab strip settings, stored on `Space` (tabs are space chrome,
/// outside `SpaceLook`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabSettings {
    pub enabled: bool,
    pub size: u8,
    #[serde(deserialize_with = "known_or_default")]
    pub orientation: TabOrientation,
}

impl Default for TabSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            size: DEFAULT_TAB_SIZE,
            orientation: TabOrientation::Top,
        }
    }
}

impl TabSettings {
    /// This setting with `size` clamped inside `TAB_SIZE_RANGE`.
    pub fn clamped(mut self) -> Self {
        self.size = self.size.clamp(TAB_SIZE_RANGE.0, TAB_SIZE_RANGE.1);
        self
    }

    /// Whether this matches [`TabSettings::default`], so unchanged spaces omit
    /// `tabs` from `deskspace.toml`.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_clamping_keep_tab_settings_in_range() {
        let defaults = TabSettings::default();
        assert!(!defaults.enabled);
        assert_eq!(defaults.size, DEFAULT_TAB_SIZE);
        assert_eq!(defaults.orientation, TabOrientation::Top);
        assert!(defaults.is_default());

        let too_small = TabSettings {
            enabled: true,
            size: 4,
            orientation: TabOrientation::Left,
        }
        .clamped();
        assert_eq!(too_small.size, TAB_SIZE_RANGE.0);
        assert!(too_small.orientation.is_vertical());

        let too_large = TabSettings {
            enabled: true,
            size: 250,
            orientation: TabOrientation::Bottom,
        }
        .clamped();
        assert_eq!(too_large.size, TAB_SIZE_RANGE.1);
        assert!(!too_large.orientation.is_vertical());
    }

    #[test]
    fn serde_defaults_and_unknown_orientation_load_cleanly() {
        let parsed: TabSettings = toml::from_str("").unwrap();
        assert_eq!(parsed, TabSettings::default());

        let unknown: TabSettings =
            toml::from_str("enabled = true\nsize = 40\norientation = 'future'").unwrap();
        assert!(unknown.enabled);
        assert_eq!(unknown.size, 40);
        assert_eq!(unknown.orientation, TabOrientation::Top);
    }
}
