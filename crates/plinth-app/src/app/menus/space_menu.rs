//! The space menu: its entries and what each choice does.

use std::path::PathBuf;

use plinth_core::geometry::Point;
use plinth_core::{Command, Extensions, SpaceId, SpaceView, Thumbnails};
use plinth_platform::{MenuEntry, Ui};

use super::super::{
    ADD_TO_GROUP_MENU, App, ICON_SIZE_PRESETS, MenuId, OPACITY_PRESETS, SpaceColor, Surface,
    TAB_PAGE_MENU, delete_needs_confirmation,
};
use super::entries::{
    filter_tab_menu, group_after, keep_sorted_after, lens_folder_entries, lens_view_after,
    menu_item, new_entries, new_shortcut_choice, new_shortcut_menu, privacy_menu, sort_rule_after,
    space_appearance_menu, space_group_menu, space_sort_menu, space_tabs_menu, space_view_menu,
    tab_group_entries, view_after,
};

impl App {
    /// The space menu entries for `id`, or `None` when the space is gone.
    fn space_menu_entries(&self, id: SpaceId, can_paste_shortcut: bool) -> Option<Vec<MenuEntry>> {
        let space = self.config.desktop.space(id)?;
        let [undo, redo] = self.undo_entries();
        let temp_open = self.fold.is_temp_unfolded(id);
        let fold = if !temp_open && space.folded() {
            "Unfold"
        } else {
            "Fold"
        };
        let mut entries = vec![
            undo,
            redo,
            MenuEntry::Separator,
            menu_item(MenuId::Fold, fold),
        ];
        if temp_open {
            entries.push(menu_item(MenuId::PinUnfolded, "Unfold (keep open)"));
        }
        entries.extend([
            menu_item(MenuId::Rename, "Rename"),
            menu_item(MenuId::FilterItems, "Filter items\u{2026}")
                .enabled(!self.is_effectively_folded(id)),
            menu_item(MenuId::Lock, "Lock position").checked(space.locked()),
            menu_item(MenuId::NeverHide, "Never hide").checked(space.never_hide()),
            privacy_menu(space),
        ]);
        if space.is_lens() || space.can_fit() {
            entries.push(menu_item(MenuId::Fit, "Fit to contents").enabled(space.can_fit()));
        }
        entries.push(MenuEntry::Separator);
        if space.is_lens() {
            entries.extend(lens_folder_entries(self.is_browsed(id)));
            entries.push(filter_tab_menu(!space.locked()));
            entries.push(MenuEntry::Separator);
        }
        // Locking fixes a space's position, not its contents, so a locked
        // space still takes new shortcuts.
        entries.push(new_shortcut_menu(can_paste_shortcut));
        entries.push(menu_item(MenuId::AddFiles, "Add files\u{2026}"));
        entries.push(space_appearance_menu(
            space,
            space.theme(&self.config.theme),
        ));
        entries.push(space_view_menu(
            space,
            self.shows_extensions(Surface::Space(space.id)),
            self.shows_thumbnails(Surface::Space(space.id)),
        ));
        let (tab_labels, tab_page) = match self.space_page_info(id) {
            Some(info) => (info.labels, info.current_page),
            None => (Vec::new(), 0),
        };
        entries.push(space_tabs_menu(space, &tab_labels, tab_page));
        entries.extend(tab_group_entries(space, &self.group_targets(id)));
        let is_onedrive = self.is_onedrive_lens(id);
        entries.push(space_sort_menu(
            space.view(),
            space.folder_view(),
            is_onedrive,
        ));
        entries.push(space_group_menu(space.view(), is_onedrive));
        entries.push(MenuEntry::Separator);
        // The ellipsis promises a dialog, which only non-empty spaces show.
        let delete = if delete_needs_confirmation(space) {
            "Delete space\u{2026}"
        } else {
            "Delete space"
        };
        entries.extend([menu_item(MenuId::Delete, delete), MenuEntry::Separator]);
        entries.extend(new_entries());
        entries.extend([
            MenuEntry::Separator,
            menu_item(MenuId::Settings, "Settings\u{2026}"),
            self.visibility_entry(),
            menu_item(MenuId::Exit, "Exit Plinth"),
        ]);
        Some(entries)
    }

    /// The `(root, subfolder)` to show when a browsed lens chooses a browse
    /// navigation entry, or `None` when `choice` is not one or the lens is not
    /// browsed.
    fn browse_choice_target(&self, id: SpaceId, choice: MenuId) -> Option<(PathBuf, PathBuf)> {
        match choice {
            MenuId::GoToLensFolder => Some((self.browsed_root(id)?, PathBuf::new())),
            _ => None,
        }
    }

    fn toggled_thumbnails(&self, id: SpaceId) -> Thumbnails {
        if self.shows_thumbnails(Surface::Space(id)) {
            Thumbnails::Hide
        } else {
            Thumbnails::Show
        }
    }

    fn toggle_space_tabs_command(&self, id: SpaceId) -> Option<Command> {
        let mut tabs = self.config.desktop.space(id)?.tabs().clone();
        tabs.enabled = !tabs.enabled;
        Some(Command::SetSpaceTabs { id, tabs })
    }

    pub(super) fn show_space_menu(&mut self, ui: &mut Ui, id: SpaceId, at: Point) {
        self.ask_icon_consent(ui);
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let lens_view = space.folder_view().cloned();
        let view = space.view().clone();
        let rule = view.sort;
        let can_paste_shortcut = !ui.clipboard_shell_items().is_empty();
        let Some(entries) = self.space_menu_entries(id, can_paste_shortcut) else {
            return;
        };
        self.hold_for_menu(ui, true);
        let picked = ui.popup_menu(&entries, at);
        self.hold_for_menu(ui, false);
        let Some(raw) = picked else {
            return;
        };
        if let Some(page) = TAB_PAGE_MENU.index(raw) {
            self.set_space_page(ui, id, page);
            return;
        }
        if let Some(index) = ADD_TO_GROUP_MENU.index(raw) {
            let effects = self.join_group(id, index);
            self.run(ui, effects);
            return;
        }
        match MenuId::from_id(raw) {
            Some(MenuId::GoToLensFolder) => {
                if let Some((root, sub)) = self.browse_choice_target(id, MenuId::GoToLensFolder) {
                    self.show_subfolder(ui, id, root, sub);
                }
            }
            Some(MenuId::OpenFolder) => self.open_lens_folder(ui, id),
            Some(MenuId::ChangeFolder) => self.change_lens_folder(ui, id, at),
            Some(MenuId::Fold) => {
                if self.fold.is_temp_unfolded(id) {
                    self.set_temp_unfolded(ui, id, false);
                } else {
                    self.toggle_fold(ui, id);
                }
            }
            Some(MenuId::PinUnfolded) => self.set_folded_persisted(ui, id, false),
            Some(MenuId::Rename) => self.begin_rename(ui, id),
            Some(MenuId::FilterItems) => self.open_filter_bar(ui, id),
            Some(MenuId::Delete) => self.delete_space(ui, id),
            Some(MenuId::Fit) => self.fit_space_to_contents(ui, id),
            Some(MenuId::Lock) => {
                let effects = self.toggle_space_lock(id, at);
                self.run(ui, effects);
            }
            Some(MenuId::NeverHide) => self.toggle_space_never_hide(ui, id, at),
            Some(MenuId::PrivacyMode) => self.toggle_space_privacy(ui, id, at),
            Some(MenuId::HideFromCapture) => self.toggle_space_exclude_capture(ui, id, at),
            Some(MenuId::SpaceTint) => self.pick_space_color(ui, id, at, SpaceColor::Tint),
            Some(MenuId::SpaceText) => self.pick_space_color(ui, id, at, SpaceColor::Text),
            Some(MenuId::ResetAppearance) => self.follow_all_spaces(ui, id, at),
            Some(MenuId::SpaceSettings) => self.open_settings_with(ui, Some(id)),
            Some(MenuId::AddFiles) => self.add_files(ui, id, at),
            Some(MenuId::TabsToggle) => {
                if let Some(command) = self.toggle_space_tabs_command(id) {
                    let (applied, effects) =
                        self.record_outcome("Toggle tabs", command, at, Vec::new());
                    self.run(ui, effects);
                    if applied {
                        self.reflow_space(ui, id);
                        self.resnapshot_settings(ui, id);
                    }
                }
            }
            Some(MenuId::DetachTab) => {
                let effects = self.detach_tab(id);
                self.run(ui, effects);
            }
            Some(MenuId::TabsPrevPage) => {
                self.step_space_page(ui, id, -1);
            }
            Some(MenuId::TabsNextPage) => {
                self.step_space_page(ui, id, 1);
            }
            Some(choice) => {
                if choice == MenuId::StatusBar {
                    let next = SpaceView {
                        status_bar: !view.status_bar,
                        ..view
                    };
                    self.set_space_view(ui, id, next, at);
                } else if choice == MenuId::CompactView {
                    let next = SpaceView {
                        compact: !view.compact,
                        ..view
                    };
                    self.set_space_view(ui, id, next, at);
                } else if choice == MenuId::FileExtensions {
                    // The entry checks what the space shows now, so choosing
                    // it flips to the opposite; `Automatic` is the View
                    // page's to choose.
                    let extensions = if self.shows_extensions(Surface::Space(id)) {
                        Extensions::Hide
                    } else {
                        Extensions::Show
                    };
                    let next = SpaceView { extensions, ..view };
                    self.set_space_view(ui, id, next, at);
                } else if choice == MenuId::FileThumbnails {
                    let thumbnails = self.toggled_thumbnails(id);
                    let next = SpaceView { thumbnails, ..view };
                    self.set_space_view(ui, id, next, at);
                } else if let Some(next) = group_after(&view, choice) {
                    self.set_space_view(ui, id, next, at);
                } else if let Some(next) = view_after(&view, choice) {
                    self.set_space_view(ui, id, next, at);
                } else if let Some(view) = lens_view
                    .as_ref()
                    .and_then(|view| lens_view_after(view, choice))
                {
                    // A lens keeps its hidden-files choice in its folder view.
                    self.set_lens_view(ui, id, view, at);
                } else if let Some(next) = sort_rule_after(rule, choice) {
                    self.sort_space(ui, id, next, at);
                } else if let Some(next) = keep_sorted_after(&view, choice, lens_view.is_some()) {
                    self.set_space_view(ui, id, next, at);
                } else if let Some((_, _, percent)) = OPACITY_PRESETS
                    .iter()
                    .find(|(preset, ..)| *preset == choice)
                {
                    self.set_space_tint_opacity(ui, id, *percent, at);
                } else if let Some((_, _, icon_size)) = ICON_SIZE_PRESETS
                    .iter()
                    .find(|(preset, ..)| *preset == choice)
                {
                    self.set_space_icon_size(ui, id, *icon_size, at);
                } else if let Some(kind) = new_shortcut_choice(choice) {
                    self.new_shortcut(ui, id, kind, at);
                } else if !self.filter_tab_chosen(ui, id, choice) {
                    self.run_common_menu(ui, choice, at);
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    use plinth_config::{Config, ConfigStore};
    use plinth_core::{ItemId, Rect};

    #[test]
    fn a_lens_menu_enables_fit_only_in_details() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = fixtures::create_lens(
            &mut app.config.desktop,
            "Docs",
            Rect::new(0, 0, 240, 200),
            "C:/Docs",
        );
        for (mode, expected) in [
            (plinth_core::ViewMode::Icons, false),
            (plinth_core::ViewMode::Details, true),
        ] {
            let view = SpaceView::default().with_mode(mode);
            fixtures::apply(&mut app.config.desktop, Command::SetSpaceView { id, view });
            let entries = app.space_menu_entries(id, false).unwrap();
            assert!(entries.iter().any(|entry| matches!(
                entry, MenuEntry::Item { id, enabled, .. }
                if MenuId::from_id(*id) == Some(MenuId::Fit) && *enabled == expected
            )));
        }
    }

    #[test]
    fn go_to_lens_folder_is_listed_only_while_browsed() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let space =
            fixtures::create_space(&mut app.config.desktop, "Work", Rect::new(0, 0, 240, 200));
        let root = PathBuf::from(r"C:\Users\me\Downloads");
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Downloads",
            Rect::new(300, 0, 240, 200),
            root.to_string_lossy().as_ref(),
        );
        let has_entry = |entries: &[MenuEntry]| {
            entries.iter().any(|entry| {
                matches!(
                    entry,
                    MenuEntry::Item { id, label, .. }
                        if MenuId::from_id(*id) == Some(MenuId::GoToLensFolder)
                            && label == "Go to lens folder"
                )
            })
        };

        assert!(!has_entry(&app.space_menu_entries(space, false).unwrap()));
        assert!(!has_entry(&app.space_menu_entries(lens, false).unwrap()));

        app.set_subfolder_state(lens, root, PathBuf::from(r"A\B\C"));
        assert!(has_entry(&app.space_menu_entries(lens, false).unwrap()));
    }

    #[test]
    fn choosing_go_to_lens_folder_clears_the_browse() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let space =
            fixtures::create_space(&mut app.config.desktop, "Work", Rect::new(0, 0, 240, 200));
        let root = PathBuf::from(r"C:\Users\me\Downloads");
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Downloads",
            Rect::new(300, 0, 240, 200),
            root.to_string_lossy().as_ref(),
        );

        assert_eq!(
            app.browse_choice_target(space, MenuId::GoToLensFolder),
            None
        );
        assert_eq!(app.browse_choice_target(lens, MenuId::GoToLensFolder), None);

        app.set_subfolder_state(lens, root.clone(), PathBuf::from(r"A\B\C"));
        app.selection.surface = Some(Surface::Space(lens));
        app.selection.items = vec![ItemId(42)];
        app.view_cache.set_scroll(lens, 80);
        app.view_cache.set_scroll_x(lens, 40);
        app.unavailable_lenses
            .insert(lens, plinth_core::UnavailableReason::Missing);

        let (target_root, sub) = app
            .browse_choice_target(lens, MenuId::GoToLensFolder)
            .expect("browsed lens resolves target");
        assert_eq!(target_root, root);
        assert!(sub.as_os_str().is_empty());

        app.set_subfolder_state(lens, target_root, sub);

        assert!(!app.is_browsed(lens));
        assert!(app.subfolder_of(lens).as_os_str().is_empty());
        assert_eq!(app.lens_folder(lens), Some(root));
        assert_eq!(app.selection.surface, Some(Surface::Space(lens)));
        assert!(app.selection.items.is_empty());
        assert_eq!(app.view_cache.scroll_of(lens), 0);
        assert_eq!(app.view_cache.scroll_x_of(lens), 0);
        assert!(!app.unavailable_lenses.contains_key(&lens));
        assert!(!app.space_menu_entries(lens, false).unwrap().iter().any(|entry| {
            matches!(entry, MenuEntry::Item { id, .. } if MenuId::from_id(*id) == Some(MenuId::GoToLensFolder))
        }));
    }

    #[test]
    fn toggling_file_thumbnails_records_undo_and_flips_explicit_choice() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = fixtures::create_space(&mut app.config.desktop, "Work", Rect::new(0, 0, 240, 200));
        let at = Point::new(10, 10);

        let view = app.config.desktop.space(id).unwrap().view().clone();
        let next = SpaceView {
            thumbnails: app.toggled_thumbnails(id),
            ..view
        };
        assert_eq!(next.thumbnails, Thumbnails::Hide);
        let (applied, _) = app.change_view(id, next, at, "Change view");
        assert!(applied);
        assert_eq!(
            app.config.desktop.space(id).unwrap().view().thumbnails,
            Thumbnails::Hide
        );
        assert_eq!(app.toggled_thumbnails(id), Thumbnails::Show);

        app.apply_undo();
        assert_eq!(
            app.config.desktop.space(id).unwrap().view().thumbnails,
            Thumbnails::Automatic
        );
    }

    #[test]
    fn space_menu_tabs_toggle_records_undo_and_lists_pages() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = fixtures::create_space(&mut app.config.desktop, "Work", Rect::new(0, 0, 240, 200));
        fixtures::apply(&mut app.config.desktop, Command::KeepSize { id });
        for n in 0..8 {
            fixtures::add_item(&mut app.config.desktop, id, &format!("C:/missing/f{n}.txt"));
        }
        let cmd = app.toggle_space_tabs_command(id).unwrap();
        let (applied, _) = app.record_outcome("Toggle tabs", cmd, Point::new(10, 10), Vec::new());
        assert!(applied);
        assert!(app.config.desktop.space(id).unwrap().tabs().enabled);

        let entries = app.space_menu_entries(id, false).unwrap();
        let has_tabs = entries.iter().any(|entry| {
            matches!(entry, MenuEntry::Submenu { label, entries, .. } if label == "Tabs" && entries.len() >= 5)
        });
        assert!(has_tabs);

        app.apply_undo();
        assert!(!app.config.desktop.space(id).unwrap().tabs().enabled);
    }

    #[test]
    fn space_menu_never_hide_tracks_flag_and_records_undo() {
        let store = ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = fixtures::create_space(&mut app.config.desktop, "Work", Rect::new(0, 0, 240, 200));
        let is_checked = |app: &App| {
            app.space_menu_entries(id, false)
                .unwrap()
                .into_iter()
                .find_map(|entry| match entry {
                    MenuEntry::Item {
                        id: row, checked, ..
                    } if MenuId::from_id(row) == Some(MenuId::NeverHide) => Some(checked),
                    _ => None,
                })
        };

        assert_eq!(is_checked(&app), Some(false));
        let (applied, _) = app.record_outcome(
            "Keep visible during quick-hide",
            Command::SetSpaceNeverHide { id, on: true },
            Point::new(10, 10),
            Vec::new(),
        );
        assert!(applied);
        assert_eq!(is_checked(&app), Some(true));

        app.apply_undo();
        assert_eq!(is_checked(&app), Some(false));
    }
}
