use crate::layout::{GAP_RANGE, GridSpec};
use crate::theme::Theme;
use serde::{Deserialize, Serialize};

/// A space's own look: every look-related setting (the theme, plus the grid's
/// icon spacing and edge padding). It starts as a copy of the global settings
/// when the space is first customized. `theme.ui_mode` is not used: the
/// settings window and menus follow the global setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpaceLook {
    /// The space's own copy of the whole theme; its `ui_mode` is unused.
    pub theme: Theme,
    /// Icon spacing (`GridSpec::gap`).
    pub gap: i32,
    /// Edge padding (`GridSpec::padding`).
    pub padding: i32,
}

impl Default for SpaceLook {
    fn default() -> Self {
        Self::from_global(&Theme::default(), &GridSpec::default())
    }
}

impl SpaceLook {
    /// A look that matches the global settings.
    pub fn from_global(theme: &Theme, layout: &GridSpec) -> Self {
        Self {
            theme: theme.clone(),
            gap: layout.gap,
            padding: layout.padding,
        }
    }

    /// `layout` with this look's spacing.
    pub fn grid(&self, layout: GridSpec) -> GridSpec {
        GridSpec {
            gap: self.gap,
            padding: self.padding,
            ..layout
        }
    }

    /// The look with every ranged value inside its bounds.
    pub fn clamped(mut self) -> Self {
        self.theme = self.theme.clamped();
        self.gap = self.gap.clamp(GAP_RANGE.0, GAP_RANGE.1);
        self.padding = self.padding.clamp(GAP_RANGE.0, GAP_RANGE.1);
        self
    }
}
