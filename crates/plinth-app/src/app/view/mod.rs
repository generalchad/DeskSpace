//! `App` view: space windows, scenes, layout, and the desktop layer.

mod cache;
mod layer;
mod look;
mod system_look;

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use plinth_core::animation::Kind;
use plinth_core::geometry::{Point, Rect};
use plinth_core::grouping::Grouping;
use plinth_core::{
    Command, Extensions, Item, ItemId, ItemKind, Paginate, Space, SpaceId, SpaceView, Thumbnails,
    ViewMode,
};
use plinth_platform::{
    CheckBoxMode, ITEM_ICON_SIZE, Play, SpaceScene, TitleEdit, Ui, Way, local_today, space_dpi,
    type_name, work_area_at,
};

use crate::scene::{SurfaceLook, ViewState, space_scene_with_details, view_cells};
use crate::settings::view_for_digit;

use super::animation::Arrival;
use super::rename::EditTarget;
use super::{App, IconUser, Surface};
use cache::{CachedGrouping, GroupingKey};

pub(crate) use cache::ViewCache;
pub(crate) use layer::LayerState;
pub(crate) use system_look::SystemLook;

impl App {
    /// Creates windows for new spaces and destroys windows of removed ones.
    pub(super) fn sync_windows(&mut self, ui: &mut Ui) {
        let delete = self.play(Kind::Delete, Way::Out);
        self.sync_windows_as(ui, Arrival::New, delete);
    }

    /// Like `sync_windows`, with an explicit delete play (e.g. instant
    /// removal when a tab of a group is deleted).
    pub(super) fn sync_windows_with_delete(&mut self, ui: &mut Ui, delete: Play) {
        self.sync_windows_as(ui, Arrival::New, delete);
    }

    /// `sync_windows` at startup, when every space appears in the startup
    /// order (ROADMAP D12).
    pub(super) fn sync_windows_at_startup(&mut self, ui: &mut Ui) {
        const ICON_GRACE_MS: u32 = 150;
        if self.spaces_visible() {
            self.startup = Some(super::animation::StartupReveal::default());
            Self::set_timer(ui, super::Timer::StartupIcons, ICON_GRACE_MS);
        }
        let delete = self.play(Kind::Delete, Way::Out);
        self.sync_windows_as(ui, Arrival::Startup, delete);
    }

    /// Creates a window for every space that has none, brings each in with
    /// the Startup animation once its scene is pushed, and destroys the
    /// windows of spaces that are gone.
    fn sync_windows_as(&mut self, ui: &mut Ui, arrival: Arrival, delete: Play) {
        let existing: HashSet<u64> = ui.space_ids().into_iter().collect();
        let ids: Vec<SpaceId> = self.config.desktop.spaces().iter().map(|f| f.id).collect();
        let mut arrived = Vec::new();
        for id in &ids {
            if existing.contains(&id.0) {
                continue;
            }
            let Some(space) = self.config.desktop.space(*id) else {
                continue;
            };
            let (rect, hidden_tab) = (self.effective_visible_rect(space), space.is_hidden_tab());
            if let Err(error) = ui.create_space(id.0, rect, self.style_for(*id)) {
                tracing::error!(%error, space = id.0, "could not create space window");
                continue;
            }
            self.refresh_space(ui, *id);
            if !hidden_tab {
                let final_rect = self
                    .config
                    .desktop
                    .space(*id)
                    .map_or(rect, |space| self.effective_visible_rect(space));
                arrived.push((*id, final_rect));
            }
        }
        for (id, play) in self.arrival_plays(&arrived, arrival) {
            // A new tab of a group takes the shown tab's place at once, as a
            // switch does; the tab it replaces hides below.
            let joins_group = arrival == Arrival::New
                && self
                    .config
                    .desktop
                    .space(id)
                    .is_some_and(|space| space.tab().is_some());
            let play = if joins_group {
                Play::instant(Way::In)
            } else {
                play
            };
            if arrival == Arrival::Startup
                && let Some(startup) = &mut self.startup
            {
                startup.plays.push((id, play));
                if self.config.desktop.space(id).is_some_and(Space::is_lens) {
                    startup.lenses.insert(id);
                }
            } else {
                ui.show_space(id.0, play);
            }
        }
        // After the new windows show, so a group is never left empty; a
        // hidden tab's window was never shown (`arrived` leaves it out).
        self.sync_groups(ui);
        for stale in existing.difference(&ids.iter().map(|id| id.0).collect()) {
            let stale_id = SpaceId(*stale);
            self.fold.clear_space(stale_id);
            self.fold.invalidate_title(stale_id);
            self.privacy.forget(stale_id);
            ui.destroy_space(*stale, delete);
        }
        self.refresh_tray(ui);
    }

    pub(super) fn view_for(&self, surface: Surface) -> ViewState {
        let check_boxes = self.surface_check_box_mode(surface);
        let page_info = match surface {
            Surface::Space(id) => self.space_page_info(id),
            Surface::Desktop => None,
        };
        let (grouping, filter) = match (surface, &page_info) {
            (Surface::Space(_), Some(info)) => {
                (info.grouping.clone(), Some(Arc::clone(&info.projection)))
            }
            (Surface::Space(id), None) => (
                self.config
                    .desktop
                    .space(id)
                    .and_then(|space| self.shown_grouping(space)),
                self.filter.projection(id),
            ),
            (Surface::Desktop, _) => (None, None),
        };
        ViewState {
            grouping,
            column_drop: self.column_drop_on(surface),
            hovered: self.pointer.hovered_item_on(surface),
            selected: if self.selection.surface == Some(surface) {
                self.selection.items.clone()
            } else {
                Vec::new()
            },
            dragged: self.pointer.dragged_on(surface),
            scroll: self.surface_scroll(surface),
            scroll_x: match surface {
                Surface::Space(id) => self.view_cache.scroll_x_of(id),
                Surface::Desktop => 0,
            },
            show_check_boxes: check_boxes != CheckBoxMode::Hidden,
            check_boxes_persistent: check_boxes == CheckBoxMode::Independent,
            checked: self.selection.checked.clone(),
            show_extensions: self.shows_extensions(surface),
            show_thumbnails: self.shows_thumbnails(surface),
            show_compressed_color: self.surface_match_explorer(surface)
                && self.system.shell().show_compressed_color,
            is_onedrive: matches!(surface, Surface::Space(id) if self.is_onedrive_lens(id)),
            cut: self.selection.cut.iter().copied().collect(),
            marquee: self.pointer.marquee_on(surface).and_then(|rect| {
                let origin = self.surface_window_rect(surface)?.origin();
                Some(Rect::new(
                    rect.x - origin.x,
                    rect.y - origin.y,
                    rect.width,
                    rect.height,
                ))
            }),
            highlight: self
                .settings_ui
                .highlighted()
                .is_some_and(|id| surface == Surface::Space(id)),
            highlight_fades: self.animations_play(),
            masked: self.masking(surface),
            focused: (self.selection.surface == Some(surface))
                .then_some(self.selection.focused)
                .flatten(),
            folder_unavailable: match surface {
                Surface::Space(id) => self.unavailable_lenses.get(&id).copied(),
                Surface::Desktop => None,
            },
            filtered_out: match surface {
                Surface::Space(id) => self.filtered_out(id),
                Surface::Desktop => false,
            },
            subfolder: match surface {
                Surface::Space(id) => self.subfolder_of(id),
                Surface::Desktop => PathBuf::new(),
            },
            hovered_status: self
                .pointer
                .status_hover
                .filter(|(owner, _)| *owner == surface)
                .map(|(_, index)| index),
            notice: match surface {
                Surface::Space(id) => self.notices.get(&id).cloned(),
                Surface::Desktop => None,
            },
            filter,
            filter_query: match surface {
                Surface::Space(id) => self.filter.active_query(id).map(str::to_owned),
                Surface::Desktop => None,
            },
            filter_bar: match surface {
                Surface::Space(id) => self.filter_bar_visual_for(id),
                Surface::Desktop => None,
            },
            temp_unfolded: matches!(surface, Surface::Space(id) if self.fold.is_temp_unfolded(id)),
            bar_width: match surface {
                Surface::Space(id) if self.is_effectively_folded(id) => self
                    .config
                    .desktop
                    .space(id)
                    .map(|space| self.effective_visible_rect(space).width),
                _ => None,
            },
            title_hovered: matches!(surface, Surface::Space(id) if self.fold.title_hovered == Some(id)),
            fold_button_hovered: matches!(surface, Surface::Space(id) if self.fold.fold_button_hovered == Some(id)),
            tab_strip: match surface {
                Surface::Space(id) => self.tab_strip_for(id),
                Surface::Desktop => None,
            },
            title_drop: self
                .pointer
                .title_drop
                .filter(|drop| Surface::Space(drop.target) == surface)
                .map(|drop| drop.mark),
            hovered_or_focused: self.selection.surface == Some(surface)
                || matches!(surface, Surface::Space(id) if self.pointer.over == Some(id)),
        }
    }

    /// The display order `space` is drawn in, if it groups its items.
    pub(in crate::app) fn shown_grouping(&self, space: &Space) -> Option<Arc<Grouping>> {
        space.view().group?;
        self.view_cache.grouping(space.id)
    }

    /// Brings a grouped space's display order up to date, and drops from the
    /// selection any item that is now folded, so a delete never acts on files
    /// the user cannot see (D18). A repaint reaches here after every change to
    /// a space, so date groups move on at the next one after midnight.
    pub(super) fn sync_grouping(&mut self, id: SpaceId) {
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let Some(group) = space.view().group else {
            self.view_cache.groupings.remove(&id);
            return;
        };
        let items_revision = space.items_revision();
        let today = local_today();
        let no_folds = HashSet::new();
        let folded = if space.tabs().enabled && space.tabs().paginate == Paginate::ByGroup {
            &no_folds
        } else {
            self.view_cache.folded_groups.get(&id).unwrap_or(&no_folds)
        };
        let filter = self.filter.projection(id);
        if self.view_cache.groupings.get(&id).is_some_and(|cached| {
            cached
                .key
                .matches(items_revision, group, today, folded, filter.as_ref())
        }) {
            return;
        }
        // One shell lookup per extension: this walks every item of a lens on the
        // UI thread, and `type_name` builds its cache key for each call.
        let mut by_extension: HashMap<OsString, String> = HashMap::new();
        let mut type_of = |item: &Item| {
            if item.kind == ItemKind::Folder {
                return type_name(&item.path, true).unwrap_or_default();
            }
            let extension = item.path.extension().unwrap_or_default();
            if let Some(name) = by_extension.get(extension) {
                return name.clone();
            }
            let name = type_name(&item.path, false).unwrap_or_default();
            by_extension.insert(extension.to_owned(), name.clone());
            name
        };
        let groups = crate::grouping::groups(
            space.items(),
            group,
            &mut crate::grouping::GroupFacts {
                today,
                type_name: &mut type_of,
            },
        );
        let grouping = Arc::new(Grouping::new_filtered(
            groups,
            space.items().len(),
            |name| folded.contains(name),
            |index| filter.as_ref().is_none_or(|proj| proj.contains(index)),
        ));
        let hidden: Vec<ItemId> = space
            .items()
            .iter()
            .enumerate()
            .filter(|(index, _)| grouping.position_of(*index).is_none())
            .map(|(_, item)| item.id)
            .collect();
        let key = GroupingKey::new(items_revision, group, today, folded, filter);
        self.view_cache
            .groupings
            .insert(id, CachedGrouping { key, grouping });
        if self.selection.surface == Some(Surface::Space(id)) {
            self.selection.drop_items(&hidden);
        }
    }

    /// Folds or opens the group whose header holds `point`, if any.
    pub(super) fn group_header_clicked(&mut self, ui: &mut Ui, id: SpaceId, point: Point) -> bool {
        let Some(name) = self.group_name_at(id, point) else {
            return false;
        };
        self.view_cache.toggle_group(id, &name);
        if let Some(previous) = self.selection.enter(Surface::Space(id)) {
            self.refresh_surface(ui, previous);
        }
        self.refresh_space(ui, id);
        true
    }

    /// The name of the group whose header holds `point`, if any.
    fn group_name_at(&self, id: SpaceId, point: Point) -> Option<String> {
        let space = self.config.desktop.space(id)?;
        let content = self.space_content_rect(space);
        if !content.contains(point) {
            return None;
        }
        let grouping = self.shown_grouping(space)?;
        let layout = self.view_layout(id)?;
        let local = layout.layout_point(
            Point::new(point.x - content.x, point.y - content.y),
            self.scroll_of(id),
        );
        let group = layout.group_at(local)?;
        Some(grouping.groups().get(group)?.name.clone())
    }

    /// Repaints a surface; the layer repaints through its own window.
    pub(super) fn refresh_surface(&mut self, ui: &mut Ui, surface: Surface) {
        match surface {
            Surface::Space(id) => self.refresh_space(ui, id),
            Surface::Desktop => self.refresh_desktop_layer(ui),
        }
    }

    /// Whether a surface's labels show filename extensions: the space's own
    /// choice, or under `Automatic` Explorer's own option on a surface
    /// that mirrors Explorer's display.
    pub(super) fn shows_extensions(&self, surface: Surface) -> bool {
        if let Surface::Space(id) = surface
            && let Some(space) = self.config.desktop.space(id)
        {
            match space.view().extensions {
                Extensions::Show => return true,
                Extensions::Hide => return false,
                Extensions::Automatic => {}
            }
        }
        self.surface_match_explorer(surface) && self.system.shell().show_extensions
    }

    /// Whether a surface shows file and folder thumbnails: the space's own
    /// choice, or under `Automatic` Explorer's "Always show icons, never
    /// thumbnails" option across every surface (D51).
    pub(in crate::app) fn shows_thumbnails(&self, surface: Surface) -> bool {
        if let Surface::Space(id) = surface
            && let Some(space) = self.config.desktop.space(id)
        {
            match space.view().thumbnails {
                Thumbnails::Show => return true,
                Thumbnails::Hide => return false,
                Thumbnails::Automatic => {}
            }
        }
        !self.system.shell().icons_only
    }

    /// Pushes the space's current geometry and draw list to its window.
    pub(super) fn refresh_space(&mut self, ui: &mut Ui, id: SpaceId) {
        let started = Instant::now();
        self.sync_filter(id);
        self.sync_grouping(id);
        self.ensure_measured_title(ui, id);
        self.clamp_space_page_to_fit(ui, id);
        let view = self.view_for(Surface::Space(id));
        let palette = self.palette_for(id);
        self.icons.begin_scene(IconUser::Space(id.0));
        let title_tabs = self.title_tabs_for(id, &palette);
        let Some(space) = self.config.desktop.space(id) else {
            self.icons.end_scene();
            return;
        };
        let look = SurfaceLook {
            theme: space.theme(&self.config.theme),
            palette: &palette,
            layout: self.layout_for(id),
            metrics: self.metrics_for(id),
            scale: space_dpi(id.0),
        };
        let is_onedrive = self.is_onedrive_lens(id);
        let mut details = |item: &Item| view_cells(space.view(), item, is_onedrive);
        let row_cells = (matches!(
            space.view().mode,
            ViewMode::Details | ViewMode::Tiles | ViewMode::Content
        ))
        .then_some(&mut details as &mut dyn FnMut(&Item) -> Vec<String>);
        let title_icon = self
            .space_icons
            .space_icon(space, palette.title_text, space.title_height);
        let (mut scene, bars) =
            space_scene_with_details(space, look, view, row_cells, &mut self.icons, title_icon);
        self.view_cache.scroll_bars.insert(id, bars);
        if let Some(startup) = &mut self.startup {
            if self.icons.wanted_len() == 0 {
                startup.icons.remove(&id);
            } else {
                startup.icons.insert(id);
            }
        }
        self.icons.end_scene();
        if let Some(tabs) = title_tabs {
            crate::scene::with_title_tabs(&mut scene, tabs);
        }
        let rect = self.effective_visible_rect(space);
        self.show_edit(&mut scene, Surface::Space(id));
        let elapsed = started.elapsed();
        let items = scene.items.len();
        let view = space.view().mode;
        if elapsed > plinth_platform::SCENE_STEP_BUDGET {
            tracing::debug!(
                space = id.0,
                items,
                view = ?view,
                elapsed_us = elapsed.as_micros(),
                "scene: built"
            );
        } else {
            tracing::trace!(
                space = id.0,
                items,
                view = ?view,
                elapsed_us = elapsed.as_micros(),
                "scene: built"
            );
        }
        ui.set_space_rect(id.0, rect);
        ui.set_space_scene(id.0, scene);
    }

    /// Draws the rename in progress on `surface`, if any, into its scene.
    fn show_edit(&self, scene: &mut SpaceScene, surface: Surface) {
        if let Some(session) = self
            .edit
            .session()
            .filter(|session| session.surface == surface)
        {
            match session.target {
                EditTarget::Title => {
                    scene.fold_button = None;
                    self.show_title_icon_button(scene, surface);
                    if let Surface::Space(id) = surface
                        && let Some(rect) = self.title_edit_rect(id)
                    {
                        scene.editing = Some(TitleEdit {
                            rect,
                            text: session.text.clone(),
                        });
                    }
                }
                EditTarget::Item { id: item, .. } => {
                    scene.editing_item = Some((item.0, session.text.clone()));
                }
            }
        }
        scene.caret_visible = if let Surface::Space(id) = surface
            && self.filter.focused_space() == Some(id)
        {
            self.filter.caret_visible()
        } else {
            self.edit.caret_visible()
        };
    }

    /// Makes the space's title icon a button while its title is renamed: the
    /// picture it has, or the placeholder, with the hover fill when the
    /// pointer is over it (D16, D26).
    fn show_title_icon_button(&self, scene: &mut SpaceScene, surface: Surface) {
        let Surface::Space(id) = surface else {
            return;
        };
        let Some(rect) = self.title_icon_rect(id) else {
            return;
        };
        let picture = scene.title_icon.take().and_then(|icon| icon.picture);
        scene.title_icon = Some(crate::scene::title_icon_button(
            rect,
            picture,
            self.pointer.title_icon_hover == Some(id),
        ));
    }

    /// The work behind `Event::SystemThemeChanged`: re-read Windows' look and
    /// repaint what it changes.
    pub(super) fn on_system_theme_changed(&mut self, ui: &mut Ui) {
        self.system.refresh();
        ui.set_ui_dark(self.ui_dark());
        // The desktop view can change its icon size with the theme;
        // refresh its display options, then restyle for dark mode.
        self.refresh_shell_display(ui);
        self.restyle_all(ui);
        self.refresh_settings(ui);
    }

    /// Repaints spaces using `Backdrop::Wallpaper` (Mica) after a desktop
    /// wallpaper or display change.
    pub(super) fn on_wallpaper_changed(&mut self, ui: &mut Ui) {
        let ids: Vec<SpaceId> = self
            .config
            .desktop
            .spaces()
            .iter()
            .filter(|space| self.theme_for(space.id).backdrop == plinth_core::Backdrop::Wallpaper)
            .map(|space| space.id)
            .collect();
        for id in ids {
            self.refresh_space(ui, id);
        }
    }

    /// Re-applies every space's style and repaints them and the desktop
    /// layer.
    pub(super) fn restyle_all(&mut self, ui: &mut Ui) {
        let ids: Vec<SpaceId> = self.config.desktop.spaces().iter().map(|f| f.id).collect();
        for id in ids {
            self.restyle_space(ui, id);
        }
        self.refresh_desktop_layer(ui);
    }

    /// Re-applies one space's window style and repaints it.
    pub(super) fn restyle_space(&mut self, ui: &mut Ui, id: SpaceId) {
        ui.set_space_style(id.0, self.style_for(id));
        self.refresh_space(ui, id);
    }

    /// Re-flows every space for a changed grid (growing spaces resize to fit,
    /// the others keep their size and reflow) and repaints the desktop
    /// layer, whose icons share the global scale.
    pub(super) fn relayout_all(&mut self, ui: &mut Ui) {
        let ids: Vec<SpaceId> = self
            .config
            .desktop
            .spaces()
            .iter()
            .map(|space| space.id)
            .collect();
        for id in ids {
            self.reflow_space(ui, id);
        }
        self.refresh_desktop_layer(ui);
    }

    /// Re-flows one space for its current grid (icon size and monitor DPI) and
    /// repaints it.
    pub(super) fn reflow_space(&mut self, ui: &mut Ui, id: SpaceId) {
        self.keep_size_on_zoom(id);
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let bounds = work_area_at(space.rect().center());
        let layout = self.layout_for(id);
        self.config
            .desktop
            .apply_with_layout(Command::Reflow { id }, layout, bounds);
        self.refresh_space(ui, id);
    }

    /// The command that fits space `id` to its contents, with the cells it is
    /// drawn with.
    pub(super) fn fit_command(&self, id: SpaceId) -> Command {
        let space = self.config.desktop.space(id);
        let grouping = space.and_then(|space| self.shown_grouping(space));
        Command::FitToContents {
            id,
            metrics: self.metrics_of(id),
            grouping,
        }
    }

    /// Applies a view choice to space `id` as one undo entry named `label`,
    /// reflows that space alone, and keeps an open settings window's
    /// snapshot. Shared by the View menu, the Ctrl+Shift keys, and the status
    /// bar's buttons.
    pub(super) fn set_space_view_labelled(
        &mut self,
        ui: &mut Ui,
        id: SpaceId,
        view: SpaceView,
        at: Point,
        label: &str,
    ) -> bool {
        let (applied, effects) = self.change_view(id, view, at, label);
        self.run(ui, effects);
        if applied {
            self.view_cache.set_scroll_x(id, 0);
            self.reflow_space(ui, id);
            self.resnapshot_settings(ui, id);
        }
        applied
    }

    /// `set_space_view_labelled` under the name the menus show.
    pub(super) fn set_space_view(&mut self, ui: &mut Ui, id: SpaceId, view: SpaceView, at: Point) {
        self.set_space_view_labelled(ui, id, view, at, "Change view");
    }

    /// The undo-recording half of a view change, without a `Ui`, so tests can
    /// check what an entry captures.
    pub(super) fn change_view(
        &mut self,
        id: SpaceId,
        view: SpaceView,
        at: Point,
        label: &str,
    ) -> (bool, Vec<super::effect::Effect>) {
        self.record_outcome(label, Command::SetSpaceView { id, view }, at, Vec::new())
    }

    /// Ctrl+Shift+1 through 8: switches the current space to the view
    /// its `VIEW_MODES` digit names. A digit with no view yet, or no space
    /// current, does nothing.
    pub(super) fn set_view_by_digit(&mut self, ui: &mut Ui, digit: u8) {
        let Some((id, view)) = self.view_by_digit(digit) else {
            return;
        };
        let at = self.space_center(id);
        self.set_space_view(ui, id, view, at);
    }

    /// The current space and the view Ctrl+Shift+`digit` gives it, without a
    /// `Ui`, so tests can check it.
    fn view_by_digit(&self, digit: u8) -> Option<(SpaceId, SpaceView)> {
        let Some(Surface::Space(id)) = self.selection.surface else {
            return None;
        };
        let mode = view_for_digit(digit)?;
        Some((id, self.config.desktop.space(id)?.view().with_mode(mode)))
    }

    /// When `id`'s icon factor changed since its last re-flow (a zoom, a view
    /// change, the icon-size setting, a preset, or Explorer's own size; never
    /// a DPI move, which the factor leaves out), pins a space that sizes
    /// itself to its current size first. It then re-flows into fewer or more
    /// columns, as an Explorer window does when its icon size changes.
    /// An order-placed view draws a fixed icon size, so it is
    /// never pinned.
    fn keep_size_on_zoom(&mut self, id: SpaceId) {
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let mode = space.view().mode;
        let factor = space.view().icon_px().map_or_else(
            || self.icon_scale(self.theme_for(id)),
            |px| px as f32 / ITEM_ICON_SIZE as f32,
        );
        let previous = self.view_cache.record_icon_scale(id, factor);
        if mode.places_by_order() {
            return;
        }
        if space.keeps_size() || previous.is_none_or(|previous| previous == factor) {
            return;
        }
        let rect = space.rect();
        self.config.desktop.apply_with_layout(
            Command::KeepSize { id },
            self.layout_for(id),
            work_area_at(rect.center()),
        );
        if let Some(session) = self.settings_ui.session_mut() {
            session.pinned.push((id, rect));
        }
    }

    /// A space moved to a monitor with a different DPI: reflow it so icons and
    /// spacing match that display.
    pub(super) fn on_dpi_changed(&mut self, ui: &mut Ui, id: SpaceId) {
        self.reflow_space(ui, id);
        self.refresh_desktop_layer(ui);
        self.schedule_save(ui);
    }

    /// `on_dpi_changed` for a space event, which may name the desktop layer.
    pub(super) fn on_surface_dpi_changed(&mut self, ui: &mut Ui, surface: Surface) {
        match surface {
            Surface::Space(id) => self.on_dpi_changed(ui, id),
            // Explorer places the layer's items; only their text follows.
            Surface::Desktop => self.refresh_desktop_layer(ui),
        }
    }

    pub(super) fn refresh_tray(&self, ui: &mut Ui) {
        ui.set_tray_tooltip(&self.tray_text());
    }

    /// Re-reads Explorer's display options and re-flows every space, as F5
    /// refreshes the desktop.
    pub(super) fn refresh_spaces(&mut self, ui: &mut Ui) {
        self.refresh_shell_display(ui);
        self.relayout_all(ui);
    }

    /// Repaints every space without re-reading the shell (for example after a
    /// title icon's set finished loading).
    pub(super) fn repaint_spaces(&mut self, ui: &mut Ui) {
        let ids: Vec<SpaceId> = self
            .config
            .desktop
            .spaces()
            .iter()
            .map(|space| space.id)
            .collect();
        for id in ids {
            self.refresh_space(ui, id);
        }
    }
}

/// The paths of `fresh` items whose file was modified since `known` read it:
/// same path, another modification time.
pub(super) fn changed_in_place<'a>(known: &[Item], fresh: &'a [Item]) -> Vec<&'a Path> {
    let modified: HashMap<&Path, Option<u64>> = known
        .iter()
        .map(|item| (item.path.as_path(), item.modified))
        .collect();
    fresh
        .iter()
        .filter(|item| {
            modified
                .get(item.path.as_path())
                .is_some_and(|&before| before != item.modified)
        })
        .map(|item| item.path.as_path())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{apply, create_space};
    use plinth_config::{Config, ConfigStore};
    use plinth_core::{Extensions, GroupBy, ItemFacts, Preset, SpaceView, ViewMode};
    use plinth_platform::ShellDisplay;

    /// An app with one space grouped by Name, holding `apple` and `avocado` in
    /// one group and `zebra`, stored between them, in another.
    fn grouped_app() -> (App, SpaceId, [ItemId; 3]) {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let desktop = &mut app.config.desktop;
        let id = create_space(desktop, "Grouped", Rect::new(0, 0, 600, 400));
        let items = [
            crate::fixtures::add_item(desktop, id, "C:/missing/apple.txt"),
            crate::fixtures::add_item(desktop, id, "C:/missing/zebra.txt"),
            crate::fixtures::add_item(desktop, id, "C:/missing/avocado.txt"),
        ];
        apply(
            desktop,
            Command::PlaceSpace {
                id,
                rect: Rect::new(0, 0, 600, 400),
                resized: true,
            },
        );
        apply(
            desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView {
                    group: Some(GroupBy {
                        key: plinth_core::SortKey::Name,
                        descending: false,
                    }),
                    ..SpaceView::default().with_mode(ViewMode::SmallIcons)
                },
            },
        );
        app.sync_grouping(id);
        (app, id, items)
    }

    fn shown_ids(app: &App, id: SpaceId) -> Vec<ItemId> {
        app.surface_shown_items(Surface::Space(id))
            .iter()
            .map(|item| item.id)
            .collect()
    }

    #[test]
    fn a_grouped_space_shows_its_groups_and_keeps_its_stored_order() {
        let (app, id, [apple, zebra, avocado]) = grouped_app();
        assert_eq!(shown_ids(&app, id), [apple, avocado, zebra]);
        let stored: Vec<ItemId> = app
            .config
            .desktop
            .space(id)
            .unwrap()
            .items()
            .iter()
            .map(|item| item.id)
            .collect();
        assert_eq!(stored, [apple, zebra, avocado], "the stored order stands");
    }

    #[test]
    fn hit_tests_find_the_item_a_grouped_cell_shows() {
        let (app, id, [_, zebra, _]) = grouped_app();
        let surface = Surface::Space(id);
        let cell = app
            .surface_cells(surface)
            .into_iter()
            .find(|(item, _)| *item == zebra)
            .map(|(_, rect)| rect)
            .unwrap();
        assert_eq!(app.surface_item_at(surface, cell.center()), Some(zebra));
    }

    #[test]
    fn a_space_is_hovered_or_focused_while_the_pointer_is_over_it_or_it_has_focus() {
        let (mut app, id, _) = grouped_app();
        let surface = Surface::Space(id);
        assert!(!app.view_for(surface).hovered_or_focused);

        app.pointer.over = Some(id);
        assert!(app.view_for(surface).hovered_or_focused, "pointed at");
        app.pointer.over = Some(SpaceId(id.0 + 1));
        assert!(!app.view_for(surface).hovered_or_focused, "another space");

        app.selection.enter(surface);
        assert!(app.view_for(surface).hovered_or_focused, "clicked");
        assert!(
            !app.view_for(Surface::Desktop).hovered_or_focused,
            "the desktop is neither"
        );
    }

    #[test]
    fn folding_a_group_drops_its_items_from_the_selection_and_the_cells() {
        let (mut app, id, [apple, zebra, avocado]) = grouped_app();
        let surface = Surface::Space(id);
        app.selection.select_items(surface, vec![apple, zebra]);
        app.selection.checked = vec![avocado];
        app.selection.focused = Some(apple);

        app.view_cache.toggle_group(id, "A - H");
        app.sync_grouping(id);

        assert_eq!(app.selection.items, [zebra]);
        assert!(app.selection.checked.is_empty());
        assert_eq!(app.selection.focused, None);
        assert_eq!(shown_ids(&app, id), [zebra], "Ctrl+A reads this list");
        let cells = app.surface_cells(surface);
        assert_eq!(cells.len(), 1, "the marquee and the arrows read these");
        assert_eq!(cells[0].0, zebra);

        app.view_cache.toggle_group(id, "A - H");
        app.sync_grouping(id);
        assert_eq!(shown_ids(&app, id), [apple, avocado, zebra]);
        assert_eq!(app.selection.items, [zebra], "opening selects nothing back");
    }

    #[test]
    fn a_group_header_click_finds_its_group_under_the_scroll() {
        let (app, id, _) = grouped_app();
        let space = app.config.desktop.space(id).unwrap();
        let content = space.content_rect();
        let layout = app.view_layout(id).unwrap();
        let header = layout.group_rect(1).unwrap().center();
        let point = Point::new(content.x + header.x, content.y + header.y);
        assert_eq!(app.group_name_at(id, point).as_deref(), Some("Q - Z"));
        let row = Point::new(content.x + 20, content.y + layout.rect(0).center().y);
        assert_eq!(app.group_name_at(id, row), None);
    }

    #[test]
    fn a_grouping_is_rebuilt_only_when_what_it_reads_changes() {
        let (mut app, id, [apple, zebra, avocado]) = grouped_app();
        let first = app.view_cache.grouping(id).unwrap();
        app.sync_grouping(id);
        assert!(
            Arc::ptr_eq(&first, &app.view_cache.grouping(id).unwrap()),
            "nothing changed, so nothing is rebuilt"
        );
        apply(
            &mut app.config.desktop,
            Command::RenameItem {
                id: apple,
                path: "C:/missing/yak.txt".into(),
                label: "yak".into(),
            },
        );
        app.sync_grouping(id);
        assert!(!Arc::ptr_eq(&first, &app.view_cache.grouping(id).unwrap()));
        assert_eq!(
            shown_ids(&app, id),
            [avocado, apple, zebra],
            "the renamed item moved to its new group"
        );
    }

    #[test]
    fn ungrouping_forgets_the_display_order() {
        let (mut app, id, [apple, zebra, avocado]) = grouped_app();
        apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView::default().with_mode(ViewMode::SmallIcons),
            },
        );
        app.sync_grouping(id);
        assert!(app.view_cache.grouping(id).is_none());
        assert_eq!(shown_ids(&app, id), [apple, zebra, avocado]);
    }

    #[test]
    fn a_stale_display_order_is_never_read_once_ungrouped() {
        let (mut app, id, [apple, zebra, avocado]) = grouped_app();
        apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView::default().with_mode(ViewMode::SmallIcons),
            },
        );
        // Before the next repaint brings the cache up to date.
        assert_eq!(shown_ids(&app, id), [apple, zebra, avocado]);
    }

    #[test]
    fn only_items_modified_at_the_same_path_changed_in_place() {
        let item = |path: &str, modified| {
            let facts = ItemFacts {
                modified,
                ..ItemFacts::default()
            };
            Item::new(ItemId(0), path, facts)
        };
        let known = [
            item("C:/d/same.txt", Some(1)),
            item("C:/d/edited.txt", Some(1)),
            item("C:/d/gone.txt", Some(1)),
        ];
        let fresh = [
            item("C:/d/same.txt", Some(1)),
            item("C:/d/edited.txt", Some(2)),
            item("C:/d/new.txt", Some(5)),
        ];
        assert_eq!(
            changed_in_place(&known, &fresh),
            [Path::new("C:/d/edited.txt")]
        );
    }

    #[test]
    fn each_extension_choice_decides_its_space_and_automatic_follows_explorer() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = create_space(&mut app.config.desktop, "A", Rect::new(0, 0, 100, 100));
        let surface = Surface::Space(id);
        app.system.set_shell(ShellDisplay {
            show_extensions: true,
            ..ShellDisplay::default()
        });
        // Automatic is today's rule, so Explorer's option counts only while
        // the space mirrors Explorer's display.
        assert!(app.config.theme.match_explorer(), "the default preset");
        assert!(app.shows_extensions(surface));
        app.config.theme.preset = Preset::Custom;
        assert!(!app.shows_extensions(surface), "hidden under Custom");
        app.system.set_shell(ShellDisplay::default());
        assert!(!app.shows_extensions(surface), "Explorer hides them too");
        // Show and Hide decide for the space, whatever Explorer does.
        for (extensions, shown) in [(Extensions::Show, true), (Extensions::Hide, false)] {
            apply(
                &mut app.config.desktop,
                Command::SetSpaceView {
                    id,
                    view: SpaceView {
                        extensions,
                        ..SpaceView::default()
                    },
                },
            );
            assert_eq!(
                app.shows_extensions(surface),
                shown,
                "{extensions:?} decides over both presets"
            );
        }
    }

    #[test]
    fn each_thumbnail_choice_decides_its_surface_and_automatic_follows_explorer() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = create_space(&mut app.config.desktop, "A", Rect::new(0, 0, 100, 100));
        let surface = Surface::Space(id);

        assert!(app.shows_thumbnails(surface));
        assert!(app.shows_thumbnails(Surface::Desktop));

        app.system.set_shell(ShellDisplay {
            icons_only: true,
            ..ShellDisplay::default()
        });
        assert!(!app.shows_thumbnails(surface));
        assert!(!app.shows_thumbnails(Surface::Desktop));

        // Automatic follows Explorer even when Preset::Custom is selected.
        app.config.theme.preset = Preset::Custom;
        assert!(!app.shows_thumbnails(surface));

        for (thumbnails, shown) in [(Thumbnails::Show, true), (Thumbnails::Hide, false)] {
            apply(
                &mut app.config.desktop,
                Command::SetSpaceView {
                    id,
                    view: SpaceView {
                        thumbnails,
                        ..SpaceView::default()
                    },
                },
            );
            assert_eq!(app.shows_thumbnails(surface), shown, "{thumbnails:?}");
        }
    }

    #[test]
    fn a_view_key_keeps_the_sort_rule() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = create_space(&mut app.config.desktop, "A", Rect::new(0, 0, 100, 100));
        let sorted = SpaceView {
            sort: plinth_core::SortRule {
                key: plinth_core::SortKey::Modified,
                descending: true,
                folders_first: false,
            },
            keep_sorted: false,
            status_bar: true,
            ..SpaceView::default()
        };
        apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: sorted.clone(),
            },
        );
        assert_eq!(app.view_by_digit(6), None, "no space is current");

        app.selection.surface = Some(Surface::Space(id));
        let (target, view) = app.view_by_digit(6).unwrap();
        assert_eq!(target, id);
        assert_eq!(view, sorted.with_mode(ViewMode::Details));
        assert_eq!(view.sort, sorted.sort);
        assert!(!view.keep_sorted);
        assert!(view.status_bar);
    }

    #[test]
    fn sync_grouping_reuses_cache_across_non_item_changes_and_invalidates_on_item_or_fold_changes()
    {
        let (mut app, id, [apple, ..]) = grouped_app();
        let first = app
            .shown_grouping(app.config.desktop.space(id).unwrap())
            .unwrap();

        // Repeated calls and non-item commands reuse the exact cached Arc.
        app.sync_grouping(id);
        apply(
            &mut app.config.desktop,
            Command::MoveSpace {
                id,
                delta: Point::new(10, 10),
            },
        );
        app.sync_grouping(id);
        apply(&mut app.config.desktop, Command::ToggleLock { id });
        app.sync_grouping(id);
        let after_non_item = app
            .shown_grouping(app.config.desktop.space(id).unwrap())
            .unwrap();
        assert!(Arc::ptr_eq(&first, &after_non_item));

        // Item mutations bump `items_revision` and rebuild.
        apply(
            &mut app.config.desktop,
            Command::RenameItem {
                id: apple,
                path: "C:/missing/zzz.txt".into(),
                label: "zzz".into(),
            },
        );
        app.sync_grouping(id);
        let after_rename = app
            .shown_grouping(app.config.desktop.space(id).unwrap())
            .unwrap();
        assert!(!Arc::ptr_eq(&after_non_item, &after_rename));

        // Folding a group rebuilds.
        app.view_cache.toggle_group(id, "Q - Z");
        app.sync_grouping(id);
        let after_fold = app
            .shown_grouping(app.config.desktop.space(id).unwrap())
            .unwrap();
        assert!(!Arc::ptr_eq(&after_rename, &after_fold));
    }

    #[test]
    fn per_space_zoom_pins_a_self_sizing_space_to_its_current_size() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = create_space(&mut app.config.desktop, "Work", Rect::new(0, 0, 240, 200));

        // First reflow records the baseline scale without pinning.
        app.keep_size_on_zoom(id);
        assert!(!app.config.desktop.space(id).unwrap().keeps_size());

        apply(
            &mut app.config.desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView::default().with_icon_size(Some(72)),
            },
        );
        app.keep_size_on_zoom(id);
        assert!(app.config.desktop.space(id).unwrap().keeps_size());
    }
}
