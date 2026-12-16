use crate::layout::{GAP_RANGE, GridSpec, TITLE_HEIGHT_RANGE};
use crate::space::DEFAULT_TITLE_HEIGHT;
use crate::theme::Theme;
use crate::typography::Typography;
use serde::{Deserialize, Serialize};

/// A space's own look: every look-related setting (the theme, plus the grid's
/// icon spacing, edge padding, title bar height, and optional space
/// typography). It starts as a copy of the global settings when the space is
/// first customized. `theme.ui_mode` is not used: the settings window and menus
/// follow the global setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpaceLook {
    /// The space's own copy of the whole theme; its `ui_mode` is unused.
    pub theme: Theme,
    /// Icon spacing (`GridSpec::gap`).
    pub gap: i32,
    /// Edge padding (`GridSpec::padding`).
    pub padding: i32,
    /// Title bar height (`GridSpec::title_height`, clamped to `TITLE_HEIGHT_RANGE`).
    pub title_height: i32,
    /// Optional space typography (`Role::SPACES`); `None` follows the global table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typography: Option<Typography>,
}

impl Default for SpaceLook {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            gap: GridSpec::default().gap,
            padding: GridSpec::default().padding,
            title_height: DEFAULT_TITLE_HEIGHT,
            typography: None,
        }
    }
}

impl SpaceLook {
    /// A look that matches the global settings.
    pub fn from_global(theme: &Theme, layout: &GridSpec) -> Self {
        Self {
            theme: theme.clone(),
            gap: layout.gap,
            padding: layout.padding,
            title_height: layout.title_height,
            typography: None,
        }
    }

    /// A look that matches the global settings including space typography.
    pub fn from_global_with_typography(
        theme: &Theme,
        layout: &GridSpec,
        typography: &Typography,
    ) -> Self {
        Self {
            theme: theme.clone(),
            gap: layout.gap,
            padding: layout.padding,
            title_height: layout.title_height,
            typography: Some(typography.clone()),
        }
    }

    /// `layout` with this look's spacing and title height.
    pub fn grid(&self, layout: GridSpec) -> GridSpec {
        GridSpec {
            gap: self.gap,
            padding: self.padding,
            title_height: self.title_height,
            ..layout
        }
    }

    /// The look with every ranged value inside its bounds.
    pub fn clamped(mut self) -> Self {
        self.theme = self.theme.clamped();
        self.gap = self.gap.clamp(GAP_RANGE.0, GAP_RANGE.1);
        self.padding = self.padding.clamp(GAP_RANGE.0, GAP_RANGE.1);
        self.title_height = self
            .title_height
            .clamp(TITLE_HEIGHT_RANGE.0, TITLE_HEIGHT_RANGE.1);
        self.typography = self.typography.map(|t| t.clamped());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typography::{Font, Role};

    #[test]
    fn clamped_bounds_title_height_and_typography() {
        let mut typography = Typography::new();
        typography.set(Role::SpaceTitle, Font::new("Tahoma", 999.0, 400));
        let look = SpaceLook {
            title_height: 4,
            typography: Some(typography),
            ..SpaceLook::default()
        }
        .clamped();
        assert_eq!(look.title_height, TITLE_HEIGHT_RANGE.0);
        assert!(look.typography.unwrap().font(Role::SpaceTitle).size < 999.0);
    }

    #[test]
    fn grid_applies_spacing_and_title_height() {
        let look = SpaceLook {
            gap: 12,
            padding: 16,
            title_height: 22,
            ..SpaceLook::default()
        };
        let grid = look.grid(GridSpec::default());
        assert_eq!(grid.gap, 12);
        assert_eq!(grid.padding, 16);
        assert_eq!(grid.title_height, 22);
    }
}
