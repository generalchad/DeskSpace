//! `App` filter tabs (F-102, D45): a lens's "New filter tab" makes a lens
//! on the same folder that shows only some files, joined to the lens's
//! group as its shown tab.

use deskspace_core::source::FolderView;
use deskspace_core::{Command, LensTitle, SpaceId};
use deskspace_platform::Ui;

use crate::settings::{Page, field};

use super::effect::Effect;
use super::{App, FILTER_PRESETS, MenuId};

/// The title of a filter tab "Custom…" makes, until the user names it.
const CUSTOM_FILTER_TITLE: &str = "Filter";

impl App {
    /// Carries out lens `lens`'s "New filter tab" `choice`. Returns false
    /// for any other choice. "Custom…" makes a tab with no patterns and
    /// opens its Folder page with "Show only" focused, ready for them.
    pub(super) fn filter_tab_chosen(&mut self, ui: &mut Ui, lens: SpaceId, choice: MenuId) -> bool {
        if choice == MenuId::FilterTabCustom {
            if let Some(id) = self.new_filter_tab(ui, lens, CUSTOM_FILTER_TITLE, &[]) {
                self.open_settings_at(ui, Some(id), Some(Page::Folder));
                ui.focus_settings_field(field::LENS_SHOW_ONLY);
            }
            return true;
        }
        let Some((_, title, patterns)) = FILTER_PRESETS.iter().find(|(id, ..)| *id == choice)
        else {
            return false;
        };
        self.new_filter_tab(ui, lens, title, patterns);
        true
    }

    /// Makes a filter tab of `lens` titled `title` that shows only
    /// `patterns`, gives it a window, and starts its listing. Returns its id.
    fn new_filter_tab(
        &mut self,
        ui: &mut Ui,
        lens: SpaceId,
        title: &str,
        patterns: &[&str],
    ) -> Option<SpaceId> {
        let (id, effects) = self.make_filter_tab(lens, title, patterns)?;
        self.pending_new_lenses.insert(id);
        self.sync_windows(ui);
        self.run(ui, effects);
        self.sync_watches(ui);
        Some(id)
    }

    /// The model half of `new_filter_tab`: a lens on `lens`'s folder with
    /// its view and folder settings, showing only `patterns`, titled
    /// `title`, joined to `lens`'s group right after it and shown, as one
    /// undo entry. Returns its id and the repaint and save still owed.
    fn make_filter_tab(
        &mut self,
        lens: SpaceId,
        title: &str,
        patterns: &[&str],
    ) -> Option<(SpaceId, Vec<Effect>)> {
        let space = self.config.desktop.space(lens)?;
        let folder = FolderView {
            include: patterns.iter().map(|&pattern| pattern.to_owned()).collect(),
            title: LensTitle::Custom,
            ..space.folder_view()?.clone()
        };
        let rect = space.rect();
        let view = space.view().clone();
        let after = space.tab().map_or(1, |tab| usize::from(tab.order) + 1);
        let id = self.config.desktop.next_space_id();
        let create = Command::CreateLens {
            title: title.to_owned(),
            at: rect.origin(),
            size: rect.size(),
            folder,
            locked: false,
            view,
        };
        let merge = Command::MergeSpaces {
            source: id,
            target: lens,
            index: after,
        };
        let at = rect.center();
        self.undo.begin("New filter tab");
        let created = self.dispatch(create, at).is_applied();
        let touched = self.config.desktop.touched_by(&merge);
        if created {
            self.dispatch(merge, at);
        }
        self.undo.finish(&self.config.desktop);
        created.then(|| (id, vec![Effect::Refresh(touched), Effect::ScheduleSave]))
    }
}

#[cfg(test)]
mod tests {
    use deskspace_config::{Config, ConfigStore};
    use deskspace_core::geometry::Rect;

    use crate::fixtures;

    use super::*;

    fn app_with_lens() -> (App, SpaceId) {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false, false);
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Downloads",
            Rect::new(100, 100, 400, 300),
            r"C:\Users\me\Downloads",
        );
        (app, lens)
    }

    #[test]
    fn a_filter_tab_is_a_lens_on_the_same_folder_shown_after_the_lens() {
        let (mut app, lens) = app_with_lens();
        let (id, effects) = app
            .make_filter_tab(lens, "Pictures", &["*.jpg", "*.png"])
            .unwrap();
        assert!(!effects.is_empty());
        let desktop = &app.config.desktop;
        let tab = desktop.space(id).unwrap();
        assert_eq!(tab.title(), "Pictures");
        let folder = tab.folder_view().unwrap();
        assert_eq!(
            folder.path,
            desktop.space(lens).unwrap().folder_view().unwrap().path
        );
        assert_eq!(folder.include, ["*.jpg", "*.png"]);
        assert_eq!(folder.title, LensTitle::Custom);
        let group = tab.tab().unwrap().group;
        assert_eq!(desktop.tab_members(group), [lens, id]);
        assert!(tab.tab().unwrap().active);
        assert_eq!(app.undo.undo_label(), Some("New filter tab"));
    }

    #[test]
    fn a_second_filter_tab_goes_right_after_the_lens() {
        let (mut app, lens) = app_with_lens();
        let (first, _) = app.make_filter_tab(lens, "Pictures", &["*.jpg"]).unwrap();
        let (second, _) = app.make_filter_tab(lens, "Music", &["*.mp3"]).unwrap();
        let group = app.config.desktop.space(lens).unwrap().tab().unwrap().group;
        assert_eq!(app.config.desktop.tab_members(group), [lens, second, first]);
    }

    #[test]
    fn every_preset_has_a_menu_choice() {
        for (id, ..) in FILTER_PRESETS {
            assert!(MenuId::ALL.contains(&id));
        }
        assert!(MenuId::ALL.contains(&MenuId::FilterTabCustom));
    }
}
