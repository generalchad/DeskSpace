//! `App` zoom: per-space Ctrl+wheel, zoom keys, and zoom pop-up actions (D52),
//! plus empty-desktop global zoom (D9) and the zoom pop-up (F-57).

use plinth_core::theme::{ICON_SIZE_DEFAULT, ICON_SIZE_RANGE, Palette, Theme};
use plinth_core::{Backdrop, Command, Rect, SPACE_ICON_SIZE_RANGE, SpaceId, SpaceView, ViewMode};
use plinth_platform::{
    DESKTOP_ICON_RANGE, DESKTOP_ICON_STEP, ITEM_ICON_SIZE, Ui, ZoomAction, ZoomBar,
    next_desktop_icon_size, space_dpi, work_area_at,
};

use super::effect::Effect;
use super::{App, ICON_SIZE_WHEEL_STEP, Surface, Timer, WHEEL_DELTA};
use crate::scene::space_style;

/// How long the zoom pop-up stays after the last zoom, unless the pointer is
/// over it.
const ZOOM_BAR_MS: u32 = 2_000;

/// The least tint opacity the pop-up is drawn with, so its text stays readable
/// over any wallpaper even when the spaces are nearly see-through.
const ZOOM_BAR_MIN_TINT_ALPHA: u8 = 160;

/// Explorer's non-icon views in zoom-out order past 16 px (D52).
const NON_ICON_VIEWS: [ViewMode; 5] = [
    ViewMode::SmallIcons,
    ViewMode::List,
    ViewMode::Details,
    ViewMode::Tiles,
    ViewMode::Content,
];

/// The icon size or view state that zooming changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ZoomLevel {
    /// Under "Match Explorer's display": the desktop's own icon size, in
    /// pixels, which spaces without a per-space override follow.
    Desktop(i32),
    /// Otherwise for the desktop: Plinth's global icon size, in percent.
    Custom(u8),
    /// A single space zoomed per-space across `16..=256 px` or Explorer views.
    Space {
        px: u16,
        mode: ViewMode,
        has_override: bool,
        switches_views: bool,
    },
}

impl ZoomLevel {
    /// The size as a percentage of the default. The desktop's 48 px ("Medium
    /// icons") is 100 %, as Plinth's own icon size is.
    fn percent(self) -> u32 {
        match self {
            Self::Desktop(pixels) => {
                ((pixels.max(0) * 100 + ITEM_ICON_SIZE / 2) / ITEM_ICON_SIZE) as u32
            }
            Self::Custom(percent) => percent.into(),
            Self::Space { px, .. } => {
                ((i32::from(px) * 100 + ITEM_ICON_SIZE / 2) / ITEM_ICON_SIZE) as u32
            }
        }
    }

    fn can_zoom_out(self) -> bool {
        match self {
            Self::Desktop(pixels) => pixels > DESKTOP_ICON_RANGE.0,
            Self::Custom(percent) => percent > ICON_SIZE_RANGE.0,
            Self::Space {
                px,
                mode,
                switches_views,
                ..
            } => {
                if mode.places_by_order() {
                    mode != ViewMode::Content
                } else {
                    switches_views || px > SPACE_ICON_SIZE_RANGE.0
                }
            }
        }
    }

    fn can_zoom_in(self) -> bool {
        match self {
            Self::Desktop(pixels) => pixels < DESKTOP_ICON_RANGE.1,
            Self::Custom(percent) => percent < ICON_SIZE_RANGE.1,
            Self::Space {
                px,
                mode,
                switches_views,
                ..
            } => {
                if mode.places_by_order() {
                    switches_views || mode != ViewMode::SmallIcons
                } else {
                    px < SPACE_ICON_SIZE_RANGE.1
                }
            }
        }
    }

    fn is_default(self) -> bool {
        match self {
            Self::Desktop(pixels) => pixels == ITEM_ICON_SIZE,
            Self::Custom(percent) => percent == ICON_SIZE_DEFAULT,
            Self::Space {
                mode, has_override, ..
            } => mode == ViewMode::Icons && !has_override,
        }
    }
}

/// Computes the next `SpaceView` for `notches` zoom steps (`> 0` zooms in,
/// `< 0` zooms out), starting from `current_icon_px` when in an icon view.
pub(super) fn step_space_view(
    view: &SpaceView,
    current_icon_px: u16,
    notches: i32,
    switches_views: bool,
) -> SpaceView {
    if notches == 0 {
        return view.clone();
    }
    let min_px = i32::from(SPACE_ICON_SIZE_RANGE.0);
    let max_px = i32::from(SPACE_ICON_SIZE_RANGE.1);
    if let Some(idx) = NON_ICON_VIEWS.iter().position(|&mode| mode == view.mode) {
        if notches < 0 {
            let next = idx
                .saturating_add(notches.unsigned_abs() as usize)
                .min(NON_ICON_VIEWS.len() - 1);
            return view.with_mode(NON_ICON_VIEWS[next]);
        }
        let steps = notches as usize;
        if !switches_views || steps <= idx {
            return view.with_mode(NON_ICON_VIEWS[idx.saturating_sub(steps)]);
        }
        let extra = steps - idx;
        let px = (min_px + (extra as i32 - 1) * DESKTOP_ICON_STEP).clamp(min_px, max_px) as u16;
        return view.with_icon_size(Some(px));
    }

    if notches > 0 {
        let next =
            (i32::from(current_icon_px) + notches * DESKTOP_ICON_STEP).clamp(min_px, max_px) as u16;
        return view.with_icon_size(Some(next));
    }

    let mut px = i32::from(current_icon_px);
    let mut remaining = -notches;
    while remaining > 0 && px > min_px {
        px = (px - DESKTOP_ICON_STEP).max(min_px);
        remaining -= 1;
    }
    if remaining == 0 || !switches_views {
        return view.with_icon_size(Some(px as u16));
    }
    let idx = (remaining as usize - 1).min(NON_ICON_VIEWS.len() - 1);
    view.with_mode(NON_ICON_VIEWS[idx])
}

/// Formats `level` as an Explorer view label for non-icon modes or a
/// percentage string for icon sizes.
fn zoom_readout(level: ZoomLevel) -> String {
    if let ZoomLevel::Space { mode, .. } = level
        && mode.places_by_order()
        && let Some(&(_, label, _)) = crate::settings::VIEW_MODES
            .iter()
            .find(|&&(entry_mode, _, _)| entry_mode == mode)
    {
        return label.to_owned();
    }
    format!("{} %", level.percent())
}

/// The pop-up for `level`, optionally anchored above a target space, in
/// `theme` and `palette`. A clear backdrop would leave nothing behind the text,
/// so the pop-up uses acrylic instead.
fn zoom_bar(
    level: ZoomLevel,
    title: Option<String>,
    anchor: Option<Rect>,
    theme: &Theme,
    palette: &Palette,
    typography: Option<plinth_core::typography::Typography>,
    system_dark: bool,
) -> ZoomBar {
    let mut look = theme.clone();
    if look.backdrop == Backdrop::Clear {
        look.backdrop = Backdrop::Acrylic;
    }
    ZoomBar {
        title,
        readout: zoom_readout(level),
        anchor,
        can_zoom_out: level.can_zoom_out(),
        can_zoom_in: level.can_zoom_in(),
        can_reset: !level.is_default(),
        style: space_style(&look, system_dark),
        tint: palette
            .tint
            .with_alpha(palette.tint.a.max(ZOOM_BAR_MIN_TINT_ALPHA)),
        text: palette.title_text,
        hover: palette.hover_fill,
        border: palette.border,
        typography,
    }
}

impl App {
    pub(super) fn zoom_level(&self) -> ZoomLevel {
        match self.system.shell().icon_size {
            Some(pixels) if self.config.theme.match_explorer() => ZoomLevel::Desktop(pixels),
            _ => ZoomLevel::Custom(
                self.config
                    .theme
                    .icon_size
                    .clamp(ICON_SIZE_RANGE.0, ICON_SIZE_RANGE.1),
            ),
        }
    }

    fn is_zoomable(&self, surface: Surface) -> bool {
        match surface {
            Surface::Desktop => true,
            Surface::Space(id) => self
                .config
                .desktop
                .space(id)
                .is_some_and(|space| !space.folded()),
        }
    }

    /// Resolves the target for `Ctrl+Scroll`: a focused space takes precedence
    /// over `hovered`, otherwise falls back to `hovered`. Folded spaces ignore
    /// zoom.
    pub(super) fn wheel_zoom_target(&self, hovered: Surface) -> Option<Surface> {
        let target = match self.selection.surface {
            Some(Surface::Space(id)) if self.config.desktop.space(id).is_some() => {
                Surface::Space(id)
            }
            _ => hovered,
        };
        self.is_zoomable(target).then_some(target)
    }

    /// Resolves the target for keyboard zoom (`Ctrl+Plus`, `Ctrl+Minus`,
    /// `Ctrl+0`): the current surface or desktop fallback. Folded spaces ignore
    /// zoom.
    pub(super) fn key_zoom_target(&self) -> Option<Surface> {
        let target = self.selection.surface.unwrap_or(Surface::Desktop);
        self.is_zoomable(target).then_some(target)
    }

    /// Resolves the target for zoom-bar button clicks: the active `zoom_target`
    /// (falling back to current surface or desktop).
    fn bar_zoom_target(&self) -> Option<Surface> {
        let target = self
            .zoom_target
            .or(self.selection.surface)
            .unwrap_or(Surface::Desktop);
        self.is_zoomable(target).then_some(target)
    }

    /// Logical 96-DPI icon size currently shown by space `id`, whether set via
    /// a fixed view, a per-space zoom override, or inherited from All spaces /
    /// Explorer.
    fn current_space_icon_px(&self, id: SpaceId) -> u16 {
        let min_px = i32::from(SPACE_ICON_SIZE_RANGE.0);
        let max_px = i32::from(SPACE_ICON_SIZE_RANGE.1);
        let Some(space) = self.config.desktop.space(id) else {
            return ITEM_ICON_SIZE as u16;
        };
        if let Some(px) = space.view().icon_px() {
            return px.clamp(min_px, max_px) as u16;
        }
        let theme = self.theme_for(id);
        let logical = if theme.match_explorer()
            && let Some(pixels) = self.system.shell().icon_size
        {
            (pixels as f32 / space_dpi(id.0).max(0.1)).round() as i32
        } else {
            (i32::from(theme.icon_size) * ITEM_ICON_SIZE + 50) / 100
        };
        logical.clamp(min_px, max_px) as u16
    }

    fn space_zoom_level(&self, id: SpaceId) -> Option<ZoomLevel> {
        let space = self.config.desktop.space(id)?;
        let view = space.view();
        Some(ZoomLevel::Space {
            px: self.current_space_icon_px(id),
            mode: view.mode,
            has_override: view.icon_size.is_some(),
            switches_views: self.committed_window().zoom_switches_views,
        })
    }

    /// A zoom pop-up button or zoom key: one notch either way, or back to
    /// default.
    pub(super) fn zoom(&mut self, ui: &mut Ui, action: ZoomAction) {
        let Some(target) = self.bar_zoom_target() else {
            return;
        };
        let effects = self.zoom_effects_on(target, action);
        self.run(ui, effects);
    }

    /// Ctrl+wheel: `delta` is the wheel's, in `WHEEL_DELTA` units.
    pub(super) fn adjust_icon_size(&mut self, ui: &mut Ui, hovered: Surface, delta: i32) {
        let Some(target) = self.wheel_zoom_target(hovered) else {
            return;
        };
        let effects = self.wheel_zoom_effects_on(target, delta);
        self.run(ui, effects);
    }

    /// Ctrl+Plus, Ctrl+Minus, and Ctrl+0 on `selection.surface` (or desktop).
    pub(super) fn zoom_key(&mut self, ui: &mut Ui, action: ZoomAction) {
        let Some(target) = self.key_zoom_target() else {
            return;
        };
        let effects = self.zoom_effects_on(target, action);
        self.run(ui, effects);
    }

    /// Hides the pop-up once the pointer is off it. The timer repeats, so a
    /// hovered pop-up is checked again until the pointer leaves.
    pub(super) fn on_zoom_bar_timer(&mut self, ui: &mut Ui) {
        let hovered = ui.is_zoom_bar_hovered();
        self.run(ui, zoom_bar_timer_effects(hovered));
    }

    fn zoom_effects_on(&mut self, target: Surface, action: ZoomAction) -> Vec<Effect> {
        match target {
            Surface::Desktop => {
                self.zoom_target = Some(Surface::Desktop);
                self.zoom_effects(action)
            }
            Surface::Space(id) => match action {
                ZoomAction::In => self.step_space_zoom(id, 1),
                ZoomAction::Out => self.step_space_zoom(id, -1),
                ZoomAction::Reset => {
                    let Some(view) = self
                        .config
                        .desktop
                        .space(id)
                        .map(|space| space.view().with_icon_size(None))
                    else {
                        return Vec::new();
                    };
                    self.space_zoom_effects(id, view)
                }
            },
        }
    }

    fn wheel_zoom_effects_on(&mut self, target: Surface, delta: i32) -> Vec<Effect> {
        match target {
            Surface::Desktop => {
                self.zoom_target = Some(Surface::Desktop);
                self.wheel_zoom_effects(delta)
            }
            Surface::Space(id) => self.step_space_zoom(id, delta / WHEEL_DELTA),
        }
    }

    fn step_space_zoom(&mut self, id: SpaceId, notches: i32) -> Vec<Effect> {
        let Some(view) = self
            .config
            .desktop
            .space(id)
            .map(|space| space.view().clone())
        else {
            return Vec::new();
        };
        let current_px = self.current_space_icon_px(id);
        let next = step_space_view(
            &view,
            current_px,
            notches,
            self.config.window.zoom_switches_views,
        );
        self.space_zoom_effects(id, next)
    }

    /// Applies a per-space zoom step directly through `Command::SetSpaceView`
    /// without per-notch undo spam, reflowing only `id` and debouncing saves.
    fn space_zoom_effects(&mut self, id: SpaceId, next: SpaceView) -> Vec<Effect> {
        self.zoom_target = Some(Surface::Space(id));
        let Some(space) = self.config.desktop.space(id) else {
            return Vec::new();
        };
        let current = space.view().clone();
        let mut effects = Vec::new();
        if current != next {
            let layout = self.layout_for(id);
            let bounds = work_area_at(space.rect().center());
            if self
                .config
                .desktop
                .apply_with_layout(
                    Command::SetSpaceView {
                        id,
                        view: next.clone(),
                    },
                    layout,
                    bounds,
                )
                .is_applied()
            {
                if current.mode != next.mode {
                    self.view_cache.set_scroll_x(id, 0);
                }
                effects.extend([
                    Effect::ReflowSpace(id),
                    Effect::ScheduleSave,
                    Effect::ResnapshotSettings(id),
                ]);
            }
        }
        effects.extend(show_zoom_bar_effects());
        effects
    }

    fn zoom_effects(&mut self, action: ZoomAction) -> Vec<Effect> {
        match action {
            ZoomAction::Out => self.wheel_zoom_effects(-WHEEL_DELTA),
            ZoomAction::In => self.wheel_zoom_effects(WHEEL_DELTA),
            ZoomAction::Reset => self.reset_zoom_effects(),
        }
    }

    /// Empty-desktop Ctrl+wheel: changes the desktop's icon size under
    /// `MatchExplorer` or Plinth's global icon size under `Custom`.
    fn wheel_zoom_effects(&mut self, delta: i32) -> Vec<Effect> {
        let mut effects = match self.zoom_level() {
            ZoomLevel::Desktop(current) => desktop_zoom_effects(current, delta),
            ZoomLevel::Custom(current) => {
                let step = delta * ICON_SIZE_WHEEL_STEP / WHEEL_DELTA;
                let next = (i32::from(current) + step)
                    .clamp(ICON_SIZE_RANGE.0.into(), ICON_SIZE_RANGE.1.into());
                self.set_global_icon_size(next as u8)
            }
            ZoomLevel::Space { .. } => Vec::new(),
        };
        effects.extend(show_zoom_bar_effects());
        effects
    }

    fn reset_zoom_effects(&mut self) -> Vec<Effect> {
        let mut effects = match self.zoom_level() {
            ZoomLevel::Desktop(_) => vec![
                Effect::SetDesktopIconSize(ITEM_ICON_SIZE),
                Effect::RefreshShellDisplay,
            ],
            ZoomLevel::Custom(_) => self.set_global_icon_size(ICON_SIZE_DEFAULT),
            ZoomLevel::Space { .. } => Vec::new(),
        };
        effects.extend(show_zoom_bar_effects());
        effects
    }

    fn set_global_icon_size(&mut self, size: u8) -> Vec<Effect> {
        if size == self.config.theme.icon_size {
            return Vec::new();
        }
        self.config.theme.icon_size = size;
        if let Some(session) = self.settings_ui.session_mut() {
            session.saved_theme.icon_size = size;
        }
        vec![
            Effect::RelayoutAll,
            Effect::ScheduleSave,
            Effect::RefreshSettings,
        ]
    }

    /// Builds the zoom pop-up state for `zoom_target` (space-anchored when a
    /// space is targeted, compact top-center for the desktop).
    pub(super) fn build_zoom_bar(&self) -> ZoomBar {
        if let Some(Surface::Space(id)) = self.zoom_target
            && let Some(space) = self.config.desktop.space(id)
            && let Some(level) = self.space_zoom_level(id)
        {
            let palette = self.palette_for(id);
            // A title Privacy mode hides stays hidden in the pop-up too.
            let title = if self.masking(Surface::Space(id)).titles {
                crate::scene::redacted(space.title())
            } else {
                space.title().to_owned()
            };
            return zoom_bar(
                level,
                Some(title),
                Some(space.visible_rect()),
                self.theme_for(id),
                &palette,
                space.look().and_then(|l| l.typography.clone()),
                self.system.dark(),
            );
        }
        let palette = self.surface_palette(Surface::Desktop);
        zoom_bar(
            self.zoom_level(),
            None,
            None,
            &self.config.theme,
            &palette,
            None,
            self.system.dark(),
        )
    }

    /// Shows the pop-up with the current size of `zoom_target` (or desktop).
    pub(super) fn show_zoom_bar(&self, ui: &mut Ui) {
        ui.show_zoom_bar(self.build_zoom_bar());
    }
}

/// Ctrl+wheel under "Match Explorer's display": the desktop's own size moves
/// by whole notches, so a partial one (a precision wheel) changes nothing.
fn desktop_zoom_effects(current: i32, delta: i32) -> Vec<Effect> {
    let notches = delta / WHEEL_DELTA;
    if notches == 0 {
        return Vec::new();
    }
    vec![
        Effect::SetDesktopIconSize(next_desktop_icon_size(current, notches)),
        Effect::RefreshShellDisplay,
    ]
}

/// Shows the pop-up and (re)starts its hide timer.
fn show_zoom_bar_effects() -> [Effect; 2] {
    [
        Effect::ShowZoomBar,
        Effect::SetTimer(Timer::ZoomBar, ZOOM_BAR_MS),
    ]
}

fn zoom_bar_timer_effects(hovered: bool) -> Vec<Effect> {
    if hovered {
        return Vec::new();
    }
    vec![Effect::HideZoomBar, Effect::ClearTimer(Timer::ZoomBar)]
}

#[cfg(test)]
mod tests {
    use super::*;

    use plinth_config::{Config, ConfigStore};
    use plinth_core::theme::Preset;
    use plinth_core::{Point, Size};
    use plinth_platform::ShellDisplay;

    /// An app whose global zoom changes `preset`'s size: Plinth's own
    /// `icon_size`, or under Match Explorer the desktop's `desktop_size`.
    fn zoom_app(preset: Preset, icon_size: u8, desktop_size: Option<i32>) -> App {
        let mut config = Config::new();
        config.theme.preset = preset;
        config.theme.icon_size = icon_size;
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(config, store, false);
        app.system.set_shell(ShellDisplay {
            icon_size: desktop_size,
            ..ShellDisplay::default()
        });
        app
    }

    fn space_in_app(app: &mut App, title: &str, mode: ViewMode) -> SpaceId {
        let id = app.config.desktop.next_space_id();
        crate::fixtures::apply(
            &mut app.config.desktop,
            Command::CreateSpace {
                title: title.to_owned(),
                at: Point::ZERO,
                size: Size::new(240, 120),
                locked: false,
                icon: plinth_core::SpaceIcon::None,
                view: SpaceView::default().with_mode(mode),
            },
        );
        id
    }

    fn then_show_bar(mut effects: Vec<Effect>) -> Vec<Effect> {
        effects.extend(show_zoom_bar_effects());
        effects
    }

    const SIZE_CHANGED: [Effect; 3] = [
        Effect::RelayoutAll,
        Effect::ScheduleSave,
        Effect::RefreshSettings,
    ];

    #[test]
    fn a_custom_zoom_changes_the_global_size_and_shows_the_bar() {
        let mut app = zoom_app(Preset::Custom, ICON_SIZE_DEFAULT, Some(ITEM_ICON_SIZE));
        let effects = app.zoom_effects(ZoomAction::In);
        assert_eq!(effects, then_show_bar(SIZE_CHANGED.to_vec()));
        let step = ICON_SIZE_WHEEL_STEP as u8;
        assert_eq!(app.config.theme.icon_size, ICON_SIZE_DEFAULT + step);

        let effects = app.zoom_effects(ZoomAction::Out);
        assert_eq!(effects, then_show_bar(SIZE_CHANGED.to_vec()));
        assert_eq!(app.config.theme.icon_size, ICON_SIZE_DEFAULT);
    }

    #[test]
    fn a_custom_zoom_at_either_end_only_shows_the_bar() {
        let (small, large) = ICON_SIZE_RANGE;
        let mut app = zoom_app(Preset::Custom, large, None);
        assert_eq!(app.zoom_effects(ZoomAction::In), then_show_bar(vec![]));
        assert_eq!(app.config.theme.icon_size, large);

        let mut app = zoom_app(Preset::Custom, small, None);
        assert_eq!(app.zoom_effects(ZoomAction::Out), then_show_bar(vec![]));
        assert_eq!(app.config.theme.icon_size, small);
    }

    #[test]
    fn a_custom_reset_changes_only_a_size_away_from_the_default() {
        let mut app = zoom_app(Preset::Custom, ICON_SIZE_DEFAULT, None);
        assert_eq!(app.zoom_effects(ZoomAction::Reset), then_show_bar(vec![]));

        let mut app = zoom_app(Preset::Custom, ICON_SIZE_RANGE.1, None);
        let effects = app.zoom_effects(ZoomAction::Reset);
        assert_eq!(effects, then_show_bar(SIZE_CHANGED.to_vec()));
        assert_eq!(app.config.theme.icon_size, ICON_SIZE_DEFAULT);
    }

    #[test]
    fn a_match_explorer_zoom_asks_explorer_and_leaves_the_global_size() {
        let mut app = zoom_app(
            Preset::MatchExplorer,
            ICON_SIZE_DEFAULT,
            Some(ITEM_ICON_SIZE),
        );
        let effects = app.zoom_effects(ZoomAction::In);
        let next = next_desktop_icon_size(ITEM_ICON_SIZE, 1);
        assert!(next > ITEM_ICON_SIZE);
        assert_eq!(
            effects,
            then_show_bar(vec![
                Effect::SetDesktopIconSize(next),
                Effect::RefreshShellDisplay,
            ])
        );
        assert_eq!(app.config.theme.icon_size, ICON_SIZE_DEFAULT);
    }

    #[test]
    fn a_match_explorer_zoom_at_either_end_stays_in_range() {
        let (small, large) = DESKTOP_ICON_RANGE;
        for (size, action) in [(large, ZoomAction::In), (small, ZoomAction::Out)] {
            let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, Some(size));
            assert_eq!(
                app.zoom_effects(action),
                then_show_bar(vec![
                    Effect::SetDesktopIconSize(size),
                    Effect::RefreshShellDisplay,
                ])
            );
        }
    }

    #[test]
    fn a_match_explorer_reset_asks_for_medium_icons() {
        let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, Some(96));
        assert_eq!(
            app.zoom_effects(ZoomAction::Reset),
            then_show_bar(vec![
                Effect::SetDesktopIconSize(ITEM_ICON_SIZE),
                Effect::RefreshShellDisplay,
            ])
        );
    }

    #[test]
    fn a_partial_wheel_notch_leaves_the_desktop_size_alone() {
        let mut app = zoom_app(
            Preset::MatchExplorer,
            ICON_SIZE_DEFAULT,
            Some(ITEM_ICON_SIZE),
        );
        let effects = app.wheel_zoom_effects(WHEEL_DELTA / 2);
        assert_eq!(effects, then_show_bar(vec![]));
    }

    #[test]
    fn an_unreadable_desktop_size_zooms_the_global_size() {
        let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, None);
        let effects = app.zoom_effects(ZoomAction::In);
        assert_eq!(effects, then_show_bar(SIZE_CHANGED.to_vec()));
    }

    #[test]
    fn the_bar_hides_only_once_the_pointer_is_off_it() {
        assert_eq!(zoom_bar_timer_effects(true), vec![]);
        assert_eq!(
            zoom_bar_timer_effects(false),
            vec![Effect::HideZoomBar, Effect::ClearTimer(Timer::ZoomBar)]
        );
    }

    #[test]
    fn the_desktop_size_reads_as_a_percent_of_medium_icons() {
        assert_eq!(ZoomLevel::Desktop(48).percent(), 100);
        assert_eq!(ZoomLevel::Desktop(96).percent(), 200);
        assert_eq!(ZoomLevel::Desktop(16).percent(), 33);
        assert_eq!(ZoomLevel::Desktop(56).percent(), 117);
        assert_eq!(ZoomLevel::Custom(110).percent(), 110);
    }

    #[test]
    fn zooming_stops_at_both_ends_of_its_range() {
        let (small, large) = DESKTOP_ICON_RANGE;
        assert!(!ZoomLevel::Desktop(small).can_zoom_out());
        assert!(ZoomLevel::Desktop(small).can_zoom_in());
        assert!(!ZoomLevel::Desktop(large).can_zoom_in());
        let (small, large) = ICON_SIZE_RANGE;
        assert!(!ZoomLevel::Custom(small).can_zoom_out());
        assert!(!ZoomLevel::Custom(large).can_zoom_in());
        assert!(ZoomLevel::Custom(ICON_SIZE_DEFAULT).can_zoom_in());
    }

    #[test]
    fn reset_applies_only_away_from_the_default() {
        assert!(ZoomLevel::Desktop(ITEM_ICON_SIZE).is_default());
        assert!(!ZoomLevel::Desktop(64).is_default());
        assert!(ZoomLevel::Custom(ICON_SIZE_DEFAULT).is_default());
        let theme = Theme::default();
        let bar = zoom_bar(
            ZoomLevel::Custom(120),
            None,
            None,
            &theme,
            &theme.palette(false),
            None,
            false,
        );
        assert!(bar.can_reset);
        assert_eq!(bar.readout, "120 %");
    }

    #[test]
    fn a_clear_theme_still_gets_a_material_and_a_readable_tint() {
        let theme = Theme {
            backdrop: Backdrop::Clear,
            ..Theme::default()
        };
        let mut palette = theme.palette(false);
        palette.tint = palette.tint.with_alpha(20);
        let bar = zoom_bar(
            ZoomLevel::Custom(100),
            None,
            None,
            &theme,
            &palette,
            None,
            false,
        );
        assert_eq!(bar.style.backdrop, Backdrop::Acrylic);
        assert_eq!(bar.tint.a, ZOOM_BAR_MIN_TINT_ALPHA);
    }

    #[test]
    fn focused_space_beats_hovered_surface_for_ctrl_scroll() {
        let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, Some(48));
        let focused = space_in_app(&mut app, "Focused", ViewMode::Icons);
        let hovered = space_in_app(&mut app, "Hovered", ViewMode::Icons);

        // No focused space: hovered space or desktop wins.
        assert_eq!(
            app.wheel_zoom_target(Surface::Space(hovered)),
            Some(Surface::Space(hovered))
        );
        assert_eq!(
            app.wheel_zoom_target(Surface::Desktop),
            Some(Surface::Desktop)
        );

        // Focused space takes precedence over hovered space and hovered desktop.
        app.selection.surface = Some(Surface::Space(focused));
        assert_eq!(
            app.wheel_zoom_target(Surface::Space(hovered)),
            Some(Surface::Space(focused))
        );
        assert_eq!(
            app.wheel_zoom_target(Surface::Desktop),
            Some(Surface::Space(focused))
        );

        // Selecting desktop clears space precedence so hovered space can zoom.
        app.selection.surface = Some(Surface::Desktop);
        assert_eq!(
            app.wheel_zoom_target(Surface::Space(hovered)),
            Some(Surface::Space(hovered))
        );
    }

    #[test]
    fn folded_spaces_ignore_zoom() {
        let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, Some(48));
        let id = space_in_app(&mut app, "Folded", ViewMode::Icons);
        crate::fixtures::apply(&mut app.config.desktop, Command::ToggleFold { id });

        assert_eq!(app.wheel_zoom_target(Surface::Space(id)), None);
        app.selection.surface = Some(Surface::Space(id));
        assert_eq!(app.wheel_zoom_target(Surface::Desktop), None);
        assert_eq!(app.key_zoom_target(), None);
        assert_eq!(app.bar_zoom_target(), None);
    }

    #[test]
    fn step_space_view_scales_smoothly_and_crosses_explorer_views_when_enabled() {
        let base = SpaceView::default();
        assert_eq!(step_space_view(&base, 48, 0, true), base);
        assert_eq!(
            step_space_view(&base, 48, 1, true),
            base.with_icon_size(Some(56))
        );
        assert_eq!(
            step_space_view(&base, 256, 2, true),
            base.with_icon_size(Some(256))
        );

        // Fixed icon views transition seamlessly into smooth `Icons` zoom.
        assert_eq!(
            step_space_view(&base.with_mode(ViewMode::LargeIcons), 96, 1, true),
            base.with_icon_size(Some(104))
        );
        assert_eq!(
            step_space_view(&base.with_mode(ViewMode::MediumIcons), 48, -1, true),
            base.with_icon_size(Some(40))
        );

        // Crossing out past 16 px walks SmallIcons -> List -> Details -> Tiles -> Content.
        let at_16 = base.with_icon_size(Some(16));
        assert_eq!(
            step_space_view(&base.with_icon_size(Some(24)), 24, -1, true),
            at_16
        );
        let mut current = at_16.clone();
        for expected in [
            ViewMode::SmallIcons,
            ViewMode::List,
            ViewMode::Details,
            ViewMode::Tiles,
            ViewMode::Content,
        ] {
            let px = current.icon_px().unwrap_or(16) as u16;
            current = step_space_view(&current, px, -1, true);
            assert_eq!(current, base.with_mode(expected));
        }
        assert_eq!(
            step_space_view(&current, 16, -1, true),
            base.with_mode(ViewMode::Content)
        );

        // Crossing back in from Content -> Tiles -> Details -> List -> SmallIcons -> 16 px -> 24 px.
        for expected in [
            ViewMode::Tiles,
            ViewMode::Details,
            ViewMode::List,
            ViewMode::SmallIcons,
        ] {
            current = step_space_view(&current, 16, 1, true);
            assert_eq!(current, base.with_mode(expected));
        }
        current = step_space_view(&current, 16, 1, true);
        assert_eq!(current, at_16);
        assert_eq!(
            step_space_view(&current, 16, 1, true),
            base.with_icon_size(Some(24))
        );
    }

    #[test]
    fn step_space_view_respects_zoom_switches_views_off() {
        let base = SpaceView::default();
        assert_eq!(
            step_space_view(&base.with_icon_size(Some(16)), 16, -1, false),
            base.with_icon_size(Some(16))
        );
        assert_eq!(
            step_space_view(&base.with_mode(ViewMode::SmallIcons), 16, 1, false),
            base.with_mode(ViewMode::SmallIcons)
        );
        assert_eq!(
            step_space_view(&base.with_mode(ViewMode::Details), 16, 1, false),
            base.with_mode(ViewMode::List)
        );
        assert_eq!(
            step_space_view(&base.with_mode(ViewMode::Details), 16, -1, false),
            base.with_mode(ViewMode::Tiles)
        );
    }

    #[test]
    fn per_space_zoom_reflows_only_target_space_without_undo_or_detaching_look() {
        let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, Some(48));
        let a = space_in_app(&mut app, "A", ViewMode::Icons);
        let b = space_in_app(&mut app, "B", ViewMode::Icons);

        let effects = app.wheel_zoom_effects_on(Surface::Space(a), WHEEL_DELTA);
        assert_eq!(
            effects,
            then_show_bar(vec![
                Effect::ReflowSpace(a),
                Effect::ScheduleSave,
                Effect::ResnapshotSettings(a),
            ])
        );
        assert_eq!(app.zoom_target, Some(Surface::Space(a)));
        assert_eq!(
            app.config.desktop.space(a).unwrap().view().icon_size,
            Some(56)
        );
        assert_eq!(app.config.desktop.space(b).unwrap().view().icon_size, None);
        assert!(!app.config.desktop.space(a).unwrap().custom());
        assert!(app.undo.undo_label().is_none(), "no per-notch undo spam");

        // Zoom-bar Reset acts on the tracked `zoom_target` and clears the override.
        assert_eq!(app.bar_zoom_target(), Some(Surface::Space(a)));
        let reset_effects = app.zoom_effects_on(Surface::Space(a), ZoomAction::Reset);
        assert_eq!(
            reset_effects,
            then_show_bar(vec![
                Effect::ReflowSpace(a),
                Effect::ScheduleSave,
                Effect::ResnapshotSettings(a),
            ])
        );
        assert_eq!(
            app.config.desktop.space(a).unwrap().view(),
            &SpaceView::default()
        );
        assert!(!app.config.desktop.space(a).unwrap().custom());

        // Resetting when already at default only refreshes the bar.
        assert_eq!(
            app.zoom_effects_on(Surface::Space(a), ZoomAction::Reset),
            then_show_bar(vec![])
        );
    }

    #[test]
    fn space_zoom_level_tracks_bounds_and_reset_availability() {
        let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, Some(48));
        let id = space_in_app(&mut app, "A", ViewMode::Icons);

        let inherited = app.space_zoom_level(id).unwrap();
        assert_eq!(inherited.percent(), 100);
        assert!(inherited.is_default());
        assert!(inherited.can_zoom_in());
        assert!(inherited.can_zoom_out());

        // At 16 px: can_zoom_out follows `zoom_switches_views`.
        app.zoom_effects_on(Surface::Space(id), ZoomAction::Reset);
        crate::fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView::default().with_icon_size(Some(16)),
            },
        );
        assert!(!app.space_zoom_level(id).unwrap().is_default());
        assert!(app.space_zoom_level(id).unwrap().can_zoom_out());
        app.config.window.zoom_switches_views = false;
        assert!(!app.space_zoom_level(id).unwrap().can_zoom_out());

        // At SmallIcons: can_zoom_in follows `zoom_switches_views`; Content cannot zoom out.
        crate::fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView::default().with_mode(ViewMode::SmallIcons),
            },
        );
        assert!(!app.space_zoom_level(id).unwrap().can_zoom_in());
        app.config.window.zoom_switches_views = true;
        assert!(app.space_zoom_level(id).unwrap().can_zoom_in());

        crate::fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView::default().with_mode(ViewMode::Content),
            },
        );
        assert!(!app.space_zoom_level(id).unwrap().can_zoom_out());
    }

    #[test]
    fn crossing_out_of_details_clears_horizontal_scroll() {
        let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, Some(48));
        let id = space_in_app(&mut app, "A", ViewMode::Details);
        app.view_cache.set_scroll_x(id, 42);
        app.zoom_effects_on(Surface::Space(id), ZoomAction::Out);
        assert_eq!(
            app.config.desktop.space(id).unwrap().view().mode,
            ViewMode::Tiles
        );
        assert_eq!(app.view_cache.scroll_x_of(id), 0);
    }

    #[test]
    fn build_zoom_bar_anchors_to_target_space_and_formats_view_readouts() {
        let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, Some(48));
        let id = space_in_app(&mut app, "Work", ViewMode::Icons);

        // Compact top-center desktop zoom bar when no space is targeted.
        let desktop_bar = app.build_zoom_bar();
        assert_eq!(desktop_bar.title, None);
        assert_eq!(desktop_bar.anchor, None);
        assert_eq!(desktop_bar.readout, "100 %");

        // Space-anchored bar carries title, visible_rect anchor, and percentage.
        app.zoom_effects_on(Surface::Space(id), ZoomAction::In);
        let space_bar = app.build_zoom_bar();
        assert_eq!(space_bar.title.as_deref(), Some("Work"));
        assert_eq!(
            space_bar.anchor,
            Some(app.config.desktop.space(id).unwrap().visible_rect())
        );
        assert_eq!(space_bar.readout, "117 %");
        assert!(space_bar.can_reset);

        // Non-icon views show their menu name and respect zoom_switches_views on buttons.
        crate::fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView::default().with_mode(ViewMode::SmallIcons),
            },
        );
        app.config.window.zoom_switches_views = true;
        let small_bar = app.build_zoom_bar();
        assert_eq!(small_bar.readout, "Small icons");
        assert!(small_bar.can_zoom_in);
        assert!(small_bar.can_zoom_out);

        app.config.window.zoom_switches_views = false;
        let locked_bar = app.build_zoom_bar();
        assert_eq!(locked_bar.readout, "Small icons");
        assert!(!locked_bar.can_zoom_in);
        assert!(locked_bar.can_zoom_out);
    }

    #[test]
    fn the_zoom_bar_hides_a_title_privacy_mode_hides() {
        let mut app = zoom_app(Preset::MatchExplorer, ICON_SIZE_DEFAULT, Some(48));
        let id = space_in_app(&mut app, "Payroll", ViewMode::Icons);
        crate::fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpacePrivacy { id, on: true },
        );
        app.zoom_effects_on(Surface::Space(id), ZoomAction::In);
        assert_eq!(
            app.build_zoom_bar().title.as_deref(),
            Some("Payroll"),
            "titles show by default"
        );
        app.config.window.privacy.hide_titles = true;
        let hidden = crate::scene::redacted("Payroll");
        assert_eq!(app.build_zoom_bar().title, Some(hidden));
    }
}
