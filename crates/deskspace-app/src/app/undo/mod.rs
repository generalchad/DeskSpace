//! Applying undo and redo steps to spaces and their files.

mod files;
mod stack;

use std::path::{Path, PathBuf};

use deskspace_core::geometry::Point;
use deskspace_core::{Command, Space, SpaceId};
use deskspace_platform::{IconUser, Ui};

use super::effect::Effect;
use super::{App, Surface};
use files::rollback_failed_text;
use stack::UndoEntry;

pub(super) use stack::{FileChange, UndoStack};

/// Maximum number of undo entries kept in the session history (`ROADMAP.md` D11).
pub(super) const UNDO_DEPTH: usize = 50;

/// Label for moving one or several items.
pub(super) fn move_items_label(count: usize) -> String {
    if count == 1 {
        "Move item".to_string()
    } else {
        format!("Move {count} items")
    }
}

/// Label for a drop that both moved items and made shortcuts.
pub(super) fn add_items_label(count: usize) -> String {
    if count == 1 {
        "Add item".to_string()
    } else {
        format!("Add {count} items")
    }
}

/// Label for pasting one or several items.
pub(super) fn paste_items_label(count: usize) -> String {
    if count == 1 {
        "Paste item".to_string()
    } else {
        format!("Paste {count} items")
    }
}

/// Label for deleting one or several items.
pub(super) fn delete_items_label(count: usize) -> String {
    if count == 1 {
        "Delete item".to_string()
    } else {
        format!("Delete {count} items")
    }
}

/// Label for creating one or several shortcuts.
pub(super) fn new_shortcuts_label(count: usize) -> String {
    if count == 1 {
        "New shortcut".to_string()
    } else {
        format!("New {count} shortcuts")
    }
}

/// Outcome of an undo or redo step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum StepOutcome {
    Empty,
    Stale(String),
    /// A file step failed and putting the earlier ones back failed too, so
    /// `paths` are not where they were.
    RollbackFailed {
        label: String,
        paths: Vec<PathBuf>,
    },
    Applied {
        touched: Vec<SpaceId>,
        windows_changed: bool,
        folded: Vec<SpaceId>,
        files_changed: bool,
    },
}

/// What reversing an entry's files did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Reversed {
    /// Every change was applied.
    Done,
    /// A change failed and the ones before it were put back; the entry is
    /// stale.
    Stale,
    /// A change failed and putting the earlier ones back failed too.
    Failed(Vec<PathBuf>),
}

fn stale_undo_text(label: &str) -> String {
    format!("DeskSpace can't undo \u{201C}{label}\u{201D}, because the space changed since.")
}

fn stale_redo_text(label: &str) -> String {
    format!("DeskSpace can't redo \u{201C}{label}\u{201D}, because the space changed since.")
}

impl App {
    pub(super) fn undo(&mut self, ui: &mut Ui) {
        match self.apply_undo_step(Some(ui)) {
            StepOutcome::Empty => {}
            StepOutcome::Stale(label) => {
                ui.alert("DeskSpace can't undo", &stale_undo_text(&label));
            }
            StepOutcome::RollbackFailed { label, paths } => {
                ui.alert(
                    "DeskSpace could not undo",
                    &rollback_failed_text("undoing", &label, &paths),
                );
            }
            StepOutcome::Applied {
                touched,
                windows_changed,
                folded,
                files_changed,
            } => self.finish_restore(ui, touched, windows_changed, folded, files_changed),
        }
    }

    pub(super) fn redo(&mut self, ui: &mut Ui) {
        match self.apply_redo_step(Some(ui)) {
            StepOutcome::Empty => {}
            StepOutcome::Stale(label) => {
                ui.alert("DeskSpace can't redo", &stale_redo_text(&label));
            }
            StepOutcome::RollbackFailed { label, paths } => {
                ui.alert(
                    "DeskSpace could not redo",
                    &rollback_failed_text("redoing", &label, &paths),
                );
            }
            StepOutcome::Applied {
                touched,
                windows_changed,
                folded,
                files_changed,
            } => self.finish_restore(ui, touched, windows_changed, folded, files_changed),
        }
    }

    #[cfg(test)]
    pub(super) fn apply_undo(&mut self) -> StepOutcome {
        self.apply_undo_step(None)
    }

    #[cfg(test)]
    pub(super) fn apply_redo(&mut self) -> StepOutcome {
        self.apply_redo_step(None)
    }

    fn apply_undo_step(&mut self, mut ui: Option<&mut Ui>) -> StepOutcome {
        let Some(mut entry) = self.undo.undo.pop() else {
            return StepOutcome::Empty;
        };
        if !entry.can_undo(&self.config.desktop, Path::exists) {
            return StepOutcome::Stale(entry.label);
        }
        match self.reverse_files(&mut ui, &mut entry.files, true) {
            Reversed::Done => {}
            Reversed::Stale => return StepOutcome::Stale(entry.label),
            Reversed::Failed(paths) => {
                return StepOutcome::RollbackFailed {
                    label: entry.label,
                    paths,
                };
            }
        }
        let restore: Vec<(SpaceId, Option<(usize, Space)>)> = entry
            .spaces
            .iter()
            .map(|change| (change.id, change.before.clone()))
            .collect();
        let Some(outcome) = self.apply_restore_step(&entry, restore) else {
            return StepOutcome::Stale(entry.label);
        };
        self.undo.redo.push(entry);
        outcome
    }

    fn apply_redo_step(&mut self, mut ui: Option<&mut Ui>) -> StepOutcome {
        let Some(mut entry) = self.undo.redo.pop() else {
            return StepOutcome::Empty;
        };
        if !entry.can_redo(&self.config.desktop, Path::exists) {
            return StepOutcome::Stale(entry.label);
        }
        match self.reverse_files(&mut ui, &mut entry.files, false) {
            Reversed::Done => {}
            Reversed::Stale => return StepOutcome::Stale(entry.label),
            Reversed::Failed(paths) => {
                return StepOutcome::RollbackFailed {
                    label: entry.label,
                    paths,
                };
            }
        }
        let restore: Vec<(SpaceId, Option<(usize, Space)>)> = entry
            .spaces
            .iter()
            .map(|change| (change.id, change.after.clone()))
            .collect();
        let Some(outcome) = self.apply_restore_step(&entry, restore) else {
            return StepOutcome::Stale(entry.label);
        };
        self.undo.undo.push(entry);
        outcome
    }

    fn apply_restore_step(
        &mut self,
        entry: &UndoEntry,
        spaces: Vec<(SpaceId, Option<(usize, Space)>)>,
    ) -> Option<StepOutcome> {
        let windows_changed = entry
            .spaces
            .iter()
            .any(|change| change.before.is_none() != change.after.is_none());
        let folded: Vec<SpaceId> = entry
            .spaces
            .iter()
            .filter_map(|change| {
                let (_, before) = change.before.as_ref()?;
                let (_, after) = change.after.as_ref()?;
                (before.folded() != after.folded()).then_some(change.id)
            })
            .collect();
        let touched: Vec<SpaceId> = entry.spaces.iter().map(|change| change.id).collect();
        if !self
            .dispatch(Command::RestoreSpaces { spaces }, Point::default())
            .is_applied()
        {
            return None;
        }
        for &id in &touched {
            match self.config.desktop.space(id) {
                None => {
                    if self.selection.surface == Some(Surface::Space(id)) {
                        self.selection.clear();
                    }
                    self.pointer.clear_hover_on(Surface::Space(id));
                    self.view_cache.forget(id);
                    self.filter.remove(id);
                    self.icons.forget_user(IconUser::Space(id.0));
                    if let Some(session) = self.settings_ui.session_mut() {
                        session.forget_space(id);
                    }
                }
                Some(space) => {
                    if self.selection.surface == Some(Surface::Space(id)) {
                        if space.folded() {
                            self.selection.clear();
                        } else {
                            self.selection
                                .items
                                .retain(|item| space.item(*item).is_some());
                        }
                    }
                    if let (Some(session), Some(space)) = (
                        self.settings_ui.session_mut(),
                        self.config.desktop.space(id),
                    ) {
                        session.resnapshot(space);
                    }
                }
            }
        }
        Some(StepOutcome::Applied {
            touched,
            windows_changed,
            folded,
            files_changed: !entry.files.is_empty(),
        })
    }

    /// Puts back what the open undo entry changed so far and drops the
    /// entry, as if the action had never started: Esc on a drag half way.
    pub(super) fn revert_open_entry(&mut self, ui: &mut Ui) {
        let spaces = self.undo.abort();
        if spaces.is_empty() {
            return;
        }
        let touched = spaces.iter().map(|(id, _)| *id).collect();
        let restore = Command::RestoreSpaces { spaces };
        if self.dispatch(restore, Point::default()).is_applied() {
            self.finish_restore(ui, touched, false, Vec::new(), false);
        }
    }

    fn finish_restore(
        &mut self,
        ui: &mut Ui,
        touched: Vec<SpaceId>,
        windows_changed: bool,
        folded: Vec<SpaceId>,
        files_changed: bool,
    ) {
        if windows_changed {
            self.sync_windows(ui);
        }
        self.sync_groups(ui);
        for id in folded {
            self.run(ui, vec![Effect::FoldSpace(id)]);
        }
        self.sync_quick_hide_visibility(ui);
        for id in touched {
            if self.config.desktop.space(id).is_some() {
                self.restyle_space(ui, id);
            }
        }
        if files_changed && self.layer_active() {
            self.resync_desktop_layer(ui);
        }
        if self.settings_ui.is_open() {
            self.refresh_settings(ui);
        }
        // A restored lens lists its folder again; a removed one stops being
        // watched.
        self.sync_watches(ui);
        self.refresh_tray(ui);
        self.save(ui);
    }

    /// Arranges `id`'s items onto the grid, recording an undo entry.
    #[cfg(test)]
    pub(super) fn arrange_space(&mut self, id: SpaceId, at: Point) -> Vec<Effect> {
        self.record_effects("Arrange space", Command::AutoArrange { id }, at, Vec::new())
    }

    /// Snaps every unlocked space to the grid, recording an undo entry.
    #[cfg(test)]
    pub(super) fn snap_all_spaces(&mut self, at: Point) -> Vec<Effect> {
        self.record_effects("Snap all", Command::SnapAll, at, Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use deskspace_config::{Config, ConfigStore};
    use deskspace_core::geometry::Size;
    use deskspace_core::{Command, Item, ItemId, Rect, ResizeEdges, SortKey, SpaceView, ViewMode};
    use deskspace_platform::{DropAction, FieldValue};

    use crate::fixtures::{add_item, apply, create_lens, create_space};
    use crate::settings::{Session, field};

    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("deskspace-undo-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn sample_rect(x: i32) -> Rect {
        Rect::new(x, 32, 320, 208)
    }

    fn test_app() -> App {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        App::new(Config::new(), store, false)
    }

    fn test_app_in(root: &Path) -> App {
        let store = ConfigStore::with_path(root.join("deskspace.toml"));
        App::new(Config::new(), store, false)
    }

    #[test]
    fn move_and_resize_drags_record_once_on_release_and_round_trip() {
        let mut app = test_app();
        let id = create_space(&mut app.config.desktop, "Work", sample_rect(16));
        let initial_rect = app.config.desktop.space(id).unwrap().rect();

        // Multi-step space drag records one entry on release.
        app.drag_space_to(id, Point::new(0, 0), Point::new(160, 32));
        app.drag_space_to(id, Point::new(0, 0), Point::new(320, 32));
        assert!(app.undo.undo.is_empty());
        app.undo.finish(&app.config.desktop);
        assert_eq!(app.undo.undo.len(), 1);
        let moved_rect = app.config.desktop.space(id).unwrap().rect();
        assert_ne!(moved_rect, initial_rect);

        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(id).unwrap().rect(), initial_rect);
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(id).unwrap().rect(), moved_rect);

        // Multi-step resize drag records one entry on release, and FitToContents undoes it.
        let right_edge = ResizeEdges {
            right: true,
            ..ResizeEdges::NONE
        };
        app.resize_space_to(
            id,
            right_edge,
            Point::new(moved_rect.right(), 100),
            (true, false),
            Point::new(moved_rect.right() + 200, 100),
        );
        app.resize_space_to(
            id,
            right_edge,
            Point::new(moved_rect.right(), 100),
            (true, false),
            Point::new(moved_rect.right() + 300, 100),
        );
        app.undo.finish(&app.config.desktop);
        assert_eq!(app.undo.undo.len(), 2);
        let resized_rect = app.config.desktop.space(id).unwrap().rect();
        assert!(resized_rect.width > moved_rect.width);

        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(id).unwrap().rect(), moved_rect);
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(id).unwrap().rect(), resized_rect);

        // Fit to contents records one entry and undoes/redoes.
        app.fit_space_to_contents(id, resized_rect.center());
        assert_eq!(app.undo.undo_label(), Some("Fit to contents"));
        let fitted_rect = app.config.desktop.space(id).unwrap().rect();
        assert!(!app.config.desktop.space(id).unwrap().user_sized());
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(id).unwrap().rect(), resized_rect);
        assert!(app.config.desktop.space(id).unwrap().user_sized());
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(id).unwrap().rect(), fitted_rect);
    }

    #[test]
    fn reorder_sort_arrange_and_snap_all_round_trip() {
        let mut app = test_app();
        let id = create_space(&mut app.config.desktop, "Work", Rect::new(23, 37, 480, 320));
        let first = add_item(&mut app.config.desktop, id, "C:/missing/b.txt");
        let second = add_item(&mut app.config.desktop, id, "C:/missing/a.txt");

        let order = |app: &App| -> Vec<ItemId> {
            app.config
                .desktop
                .space(id)
                .unwrap()
                .items()
                .iter()
                .map(|i| i.id)
                .collect()
        };
        assert_eq!(order(&app), vec![first, second]);

        // Reorder by dragging `first` onto `second`'s slot.
        let second_pos = {
            let space = app.config.desktop.space(id).unwrap();
            let content = space.content_rect();
            let pos = space.item(second).unwrap().position;
            Point::new(content.x + pos.x + 10, content.y + pos.y + 10)
        };
        assert!(app.reorder_item_step(id, first, second_pos));
        app.undo.finish(&app.config.desktop);
        assert_eq!(app.undo.undo_label(), Some("Move item"));
        assert_eq!(order(&app), vec![second, first]);
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(order(&app), vec![first, second]);
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(order(&app), vec![second, first]);

        // Sort space descending by name (`b.txt` before `a.txt`).
        app.sort_space_items(
            id,
            deskspace_core::SortRule {
                key: SortKey::Name,
                descending: true,
                folders_first: false,
            },
            Point::new(100, 100),
        );
        assert_eq!(app.undo.undo_label(), Some("Sort space"));
        assert_eq!(order(&app), vec![first, second]);
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(order(&app), vec![second, first]);
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(order(&app), vec![first, second]);

        // Arrange space (`AutoArrange`) after displacing an item off-grid.
        let mut displaced = Space::new(id, "Work", Rect::new(23, 37, 480, 320));
        let mut off_grid = Item::new(first, "C:/missing/b.txt", Default::default());
        off_grid.position = Point::new(333, 444);
        displaced.push_item(off_grid);
        apply(
            &mut app.config.desktop,
            Command::RestoreSpaces {
                spaces: vec![(id, Some((0, displaced)))],
            },
        );
        app.arrange_space(id, Point::new(100, 100));
        assert_eq!(app.undo.undo_label(), Some("Arrange space"));
        let arranged_pos = app
            .config
            .desktop
            .space(id)
            .unwrap()
            .item(first)
            .unwrap()
            .position;
        assert_ne!(arranged_pos, Point::new(333, 444));
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(
            app.config
                .desktop
                .space(id)
                .unwrap()
                .item(first)
                .unwrap()
                .position,
            Point::new(333, 444)
        );
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(
            app.config
                .desktop
                .space(id)
                .unwrap()
                .item(first)
                .unwrap()
                .position,
            arranged_pos
        );

        // Snap all (`SnapAll`) after placing a space off the 16 px grid.
        let unsnapped = app.config.desktop.space(id).unwrap().rect();
        assert_eq!(unsnapped.origin(), Point::new(23, 37));
        app.snap_all_spaces(Point::new(100, 100));
        assert_eq!(app.undo.undo_label(), Some("Snap all"));
        let snapped = app.config.desktop.space(id).unwrap().rect();
        assert_ne!(snapped.origin(), unsnapped.origin());
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(id).unwrap().rect(), unsnapped);
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(id).unwrap().rect(), snapped);
    }

    #[test]
    fn lock_fold_rename_create_delete_and_move_between_spaces_round_trip() {
        let mut app = test_app();
        let a = app
            .create_new_space(Point::new(32, 32), Size::new(320, 208))
            .unwrap();
        assert_eq!(app.undo.undo_label(), Some("New space"));
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(app.config.desktop.space(a).is_none());
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(app.config.desktop.space(a).is_some());

        // Lock space.
        app.toggle_space_lock(a, Point::new(50, 50));
        assert!(app.config.desktop.space(a).unwrap().locked());
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(!app.config.desktop.space(a).unwrap().locked());
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(app.config.desktop.space(a).unwrap().locked());
        app.toggle_space_lock(a, Point::new(50, 50));

        // Fold space.
        app.toggle_space_fold(a);
        assert!(app.config.desktop.space(a).unwrap().folded());
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(!app.config.desktop.space(a).unwrap().folded());
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(app.config.desktop.space(a).unwrap().folded());
        app.toggle_space_fold(a);

        // Rename space.
        app.commit_title(
            a,
            Command::RenameSpace {
                id: a,
                title: "Docs".to_string(),
            },
        );
        assert_eq!(app.config.desktop.space(a).unwrap().title(), "Docs");
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(a).unwrap().title(), "New space");
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(a).unwrap().title(), "Docs");

        // Move items between spaces.
        let b = app
            .create_new_space(Point::new(400, 32), Size::new(320, 208))
            .unwrap();
        let item1 = add_item(&mut app.config.desktop, a, "C:/missing/1.txt");
        let item2 = add_item(&mut app.config.desktop, a, "C:/missing/2.txt");
        app.undo.begin(move_items_label(2));
        for id in [item1, item2] {
            let command = Command::MoveItem { id, target: b };
            assert!(app.dispatch(command, Point::new(450, 50)).is_applied());
        }
        app.undo.finish(&app.config.desktop);
        assert_eq!(app.undo.undo_label(), Some("Move 2 items"));
        assert!(app.config.desktop.space(a).unwrap().items().is_empty());
        assert_eq!(app.config.desktop.space(b).unwrap().items().len(), 2);
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(a).unwrap().items().len(), 2);
        assert!(app.config.desktop.space(b).unwrap().items().is_empty());
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(app.config.desktop.space(a).unwrap().items().is_empty());
        assert_eq!(app.config.desktop.space(b).unwrap().items().len(), 2);

        // Delete space with in-place items.
        app.delete_space_with(b, crate::app::files::StoredFiles::ToDesktop, None, |_| {})
            .unwrap();
        assert_eq!(app.undo.undo_label(), Some("Delete space"));
        assert!(app.config.desktop.space(b).is_none());
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(b).unwrap().items().len(), 2);
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(app.config.desktop.space(b).is_none());
    }

    #[test]
    fn drop_delete_space_with_stored_files_and_rename_item_round_trip() {
        let scratch = Scratch::new("file-moves");
        let desktop_dir = scratch.0.join("Desktop");
        std::fs::create_dir_all(&desktop_dir).unwrap();
        let mut app = test_app_in(&scratch.0);
        let space = create_space(&mut app.config.desktop, "Work", sample_rect(16));

        let original_a = desktop_dir.join("alpha.lnk");
        let original_b = desktop_dir.join("beta.lnk");
        std::fs::write(&original_a, "alpha").unwrap();
        std::fs::write(&original_b, "beta").unwrap();

        // Drop two shortcut files into the space: they move into the store
        // under one entry.
        app.add_to_space(
            space,
            Point::new(50, 50),
            vec![original_a.clone(), original_b.clone()],
            DropAction::Move,
        );
        assert_eq!(app.undo.undo_label(), Some("Move 2 items"));
        let stored_a = app.storage.root().join("alpha.lnk");
        let stored_b = app.storage.root().join("beta.lnk");
        assert!(stored_a.exists() && stored_b.exists());
        assert!(!original_a.exists() && !original_b.exists());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 2);

        // Undo the drop: both files return to `desktop_dir` and the space is empty again.
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(original_a.exists() && original_b.exists());
        assert!(!stored_a.exists() && !stored_b.exists());
        assert!(app.config.desktop.space(space).unwrap().items().is_empty());

        // Redo the drop: both files move back into the store and the items return.
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(stored_a.exists() && stored_b.exists());
        assert!(!original_a.exists() && !original_b.exists());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 2);

        // Rename the first item in place: records `Renamed` and updates path + label.
        let item_a = app.config.desktop.space(space).unwrap().items()[0].id;
        assert!(
            app.rename_space_item(item_a, false, "gamma", |from, new_name| {
                std::fs::rename(from, from.with_file_name(new_name)).is_ok()
            })
        );
        assert_eq!(app.undo.undo_label(), Some("Rename item"));
        let stored_gamma = app.storage.root().join("gamma.lnk");
        assert!(stored_gamma.exists() && !stored_a.exists());
        assert_eq!(app.config.desktop.item(item_a).unwrap().label, "gamma");

        // Undo and redo the item rename.
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(stored_a.exists() && !stored_gamma.exists());
        assert_eq!(app.config.desktop.item(item_a).unwrap().label, "alpha");
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(stored_gamma.exists() && !stored_a.exists());
        assert_eq!(app.config.desktop.item(item_a).unwrap().label, "gamma");

        // Delete the space with stored files: files release to `desktop_dir`.
        app.delete_space_with(
            space,
            crate::app::files::StoredFiles::ToDesktop,
            Some(&desktop_dir),
            |_| {},
        )
        .unwrap();
        assert_eq!(app.undo.undo_label(), Some("Delete space"));
        let released_gamma = desktop_dir.join("gamma.lnk");
        assert!(app.config.desktop.space(space).is_none());
        assert!(released_gamma.exists() && original_b.exists());
        assert!(!stored_gamma.exists() && !stored_b.exists());

        // Undo the space delete: files return to the store and the space comes back.
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(app.config.desktop.space(space).is_some());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 2);
        assert!(stored_gamma.exists() && stored_b.exists());
        assert!(!released_gamma.exists() && !original_b.exists());

        // Redo the space delete: files release to `desktop_dir` and the space is gone again.
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(app.config.desktop.space(space).is_none());
        assert!(released_gamma.exists() && original_b.exists());
        assert!(!stored_gamma.exists() && !stored_b.exists());
    }

    #[test]
    fn stale_file_entry_touches_no_file() {
        let scratch = Scratch::new("stale-files");
        let desktop_dir = scratch.0.join("Desktop");
        std::fs::create_dir_all(&desktop_dir).unwrap();
        let mut app = test_app_in(&scratch.0);
        let space = create_space(&mut app.config.desktop, "Work", sample_rect(16));

        let original_a = desktop_dir.join("alpha.lnk");
        let original_b = desktop_dir.join("beta.lnk");
        std::fs::write(&original_a, "alpha").unwrap();
        std::fs::write(&original_b, "beta").unwrap();

        app.add_to_space(
            space,
            Point::new(50, 50),
            vec![original_a.clone(), original_b.clone()],
            DropAction::Move,
        );
        let stored_a = app.storage.root().join("alpha.lnk");
        let stored_b = app.storage.root().join("beta.lnk");

        // Put a new file at `original_a` so reversing the first move would clobber it.
        std::fs::write(&original_a, "new file").unwrap();

        // Undo checks every file first, so `stored_b` is NOT moved back either.
        assert_eq!(
            app.apply_undo(),
            StepOutcome::Stale("Move 2 items".to_string())
        );
        assert!(stored_a.exists() && stored_b.exists());
        assert!(!original_b.exists());
        assert_eq!(std::fs::read_to_string(&original_a).unwrap(), "new file");
    }

    #[test]
    fn a_part_done_undo_puts_the_applied_files_back() {
        let scratch = Scratch::new("part-done-undo");
        let desktop_dir = scratch.0.join("Desktop");
        std::fs::create_dir_all(&desktop_dir).unwrap();
        let mut app = test_app_in(&scratch.0);
        std::fs::create_dir_all(app.storage.root()).unwrap();

        // The first undo step moves this one back into the store.
        let stored = app.storage.root().join("stored.txt");
        let released = desktop_dir.join("released.txt");
        std::fs::write(&released, "released").unwrap();
        // The second undo step has neither end in the store, so it fails.
        let outer_a = desktop_dir.join("outer-a.txt");
        let outer_b = desktop_dir.join("outer-b.txt");
        std::fs::write(&outer_b, "outer").unwrap();

        app.undo.begin("Move 2 items");
        app.undo.note_file(FileChange::Moved {
            from: outer_a.clone(),
            to: outer_b.clone(),
        });
        app.undo.note_file(FileChange::Moved {
            from: stored.clone(),
            to: released.clone(),
        });
        app.undo.finish(&app.config.desktop);

        assert_eq!(
            app.apply_undo(),
            StepOutcome::Stale("Move 2 items".to_string())
        );
        assert_eq!(std::fs::read_to_string(&released).unwrap(), "released");
        assert!(!stored.exists());
        assert_eq!(std::fs::read_to_string(&outer_b).unwrap(), "outer");
        assert!(!outer_a.exists());
        assert!(app.undo.undo.is_empty(), "the stale entry is dropped");
    }

    #[test]
    fn a_part_done_redo_puts_the_applied_files_back() {
        let scratch = Scratch::new("part-done-redo");
        let desktop_dir = scratch.0.join("Desktop");
        std::fs::create_dir_all(&desktop_dir).unwrap();
        let mut app = test_app_in(&scratch.0);
        std::fs::create_dir_all(app.storage.root()).unwrap();

        // Redo walks forward: this one goes back into the store.
        let stored = app.storage.root().join("stored.txt");
        let released = desktop_dir.join("released.txt");
        std::fs::write(&stored, "stored").unwrap();
        // This one has neither end in the store, so it fails.
        let outer_a = desktop_dir.join("outer-a.txt");
        let outer_b = desktop_dir.join("outer-b.txt");
        std::fs::write(&outer_a, "outer").unwrap();

        app.undo.begin("Move 2 items");
        app.undo.note_file(FileChange::Moved {
            from: stored.clone(),
            to: released.clone(),
        });
        app.undo.note_file(FileChange::Moved {
            from: outer_a.clone(),
            to: outer_b.clone(),
        });
        app.undo.finish(&app.config.desktop);
        let entry = app.undo.undo.pop().unwrap();
        app.undo.redo.push(entry);

        assert_eq!(
            app.apply_redo(),
            StepOutcome::Stale("Move 2 items".to_string())
        );
        assert_eq!(std::fs::read_to_string(&stored).unwrap(), "stored");
        assert!(!released.exists());
        assert_eq!(std::fs::read_to_string(&outer_a).unwrap(), "outer");
        assert!(!outer_b.exists());
        assert!(app.undo.redo.is_empty(), "the stale entry is dropped");
    }

    #[test]
    fn a_failed_rollback_names_the_files_out_of_place() {
        let scratch = Scratch::new("rollback-failed");
        let desktop_dir = scratch.0.join("Desktop");
        std::fs::create_dir_all(&desktop_dir).unwrap();
        let mut app = test_app_in(&scratch.0);
        std::fs::create_dir_all(app.storage.root()).unwrap();

        let stored = app.storage.root().join("stored.txt");
        let released = desktop_dir.join("released.txt");
        let mut files = vec![FileChange::Moved {
            from: stored,
            to: released.clone(),
        }];
        let before = files.clone();
        // The undo step ran, but its file is now gone, so putting it back
        // cannot work.
        let mut ui: Option<&mut Ui> = None;
        let reversed = app.roll_back(&mut ui, &mut files, &before, 1, true);
        assert_eq!(reversed, Reversed::Failed(vec![released.clone()]));

        let text = rollback_failed_text("undoing", "Move item", std::slice::from_ref(&released));
        assert!(text.contains("Move item"));
        assert!(text.contains(&released.display().to_string()));
    }

    #[test]
    fn a_failed_redo_rollback_names_where_the_file_was() {
        let scratch = Scratch::new("rollback-failed-redo");
        let desktop_dir = scratch.0.join("Desktop");
        std::fs::create_dir_all(&desktop_dir).unwrap();
        let mut app = test_app_in(&scratch.0);
        std::fs::create_dir_all(app.storage.root()).unwrap();

        let stored = app.storage.root().join("stored.txt");
        let released = desktop_dir.join("released.txt");
        let mut files = vec![FileChange::Moved {
            from: stored.clone(),
            to: released,
        }];
        let before = files.clone();
        // The redo step ran, so the file is at `to`; putting it back at
        // `from` fails because that copy is gone.
        let mut ui: Option<&mut Ui> = None;
        let reversed = app.roll_back(&mut ui, &mut files, &before, 1, false);
        assert_eq!(reversed, Reversed::Failed(vec![stored]));
    }

    #[test]
    fn settings_edit_records_no_entry_and_makes_prior_space_entry_stale() {
        let mut app = test_app();
        let id = create_space(&mut app.config.desktop, "Work", sample_rect(16));
        app.commit_title(
            id,
            Command::RenameSpace {
                id,
                title: "Renamed".to_string(),
            },
        );
        assert_eq!(app.undo.undo.len(), 1);

        // A settings-window edit on the space dispatches without an open undo
        // entry, so it records nothing and makes the earlier entry stale.
        let mut session = Session::new(&app.config);
        session.select_scope(
            crate::settings::Scope::Space(id),
            crate::settings::ScopeKind::Space,
        );
        let customize = crate::settings::customize_space(&app.config, &mut session, true).unwrap();
        assert!(app.dispatch(customize, Point::new(50, 50)).is_applied());
        let (_, command, _) = crate::settings::space_edit(
            &app.config,
            &mut session,
            field::TINT_OPACITY,
            FieldValue::Slider(60),
            false,
            &app.profile,
        )
        .unwrap();
        assert!(app.dispatch(command, Point::new(50, 50)).is_applied());
        assert_eq!(app.undo.undo.len(), 1);

        assert_eq!(
            app.apply_undo(),
            StepOutcome::Stale("Rename space".to_string())
        );
        assert!(app.undo.undo.is_empty());
        assert_eq!(
            stale_undo_text("Move 3 items"),
            "DeskSpace can't undo \u{201C}Move 3 items\u{201D}, because the space changed since."
        );
    }

    #[test]
    fn deletes_copies_and_shortcuts_round_trip_and_shift_delete_records_nothing() {
        use crate::app::files::ShortcutSource;
        use deskspace_platform::{CustomShortcut, ShortcutTarget, item_facts};

        let scratch = Scratch::new("deletes-copies-shortcuts");
        let desktop_dir = scratch.0.join("Desktop");
        std::fs::create_dir_all(&desktop_dir).unwrap();
        let mut app = test_app_in(&scratch.0);
        let space = create_space(&mut app.config.desktop, "Work", sample_rect(16));

        // 1. Create a custom URL shortcut through `create_shortcuts`.
        assert_eq!(
            app.create_shortcuts(
                space,
                Point::new(50, 50),
                vec![ShortcutSource::Custom(CustomShortcut {
                    name: "Docs".to_string(),
                    target: ShortcutTarget::Url("https://example.com".to_string()),
                    arguments: String::new(),
                })],
            ),
            Some(1)
        );
        assert_eq!(app.undo.undo_label(), Some("New shortcut"));
        let shortcut_path = app.storage.root().join("Docs.url");
        assert!(shortcut_path.exists());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 1);

        // Undo recycles the shortcut and turns the record into `Recycled`; redo restores it.
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(!shortcut_path.exists());
        assert!(app.config.desktop.space(space).unwrap().items().is_empty());
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(shortcut_path.exists());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 1);

        // 2. Record a pasted copy (`FileChange::Created`) and undo/redo it.
        let copy_path = app.storage.root().join("copied.txt");
        std::fs::write(&copy_path, "copy").unwrap();
        app.undo.begin(paste_items_label(1));
        app.undo.note_file(FileChange::Created {
            path: copy_path.clone(),
        });
        assert!(
            app.dispatch(
                Command::AddItem {
                    space,
                    path: copy_path.clone(),
                    facts: item_facts(&copy_path),
                },
                Point::new(50, 50),
            )
            .is_applied()
        );
        app.undo.finish(&app.config.desktop);
        assert_eq!(app.undo.undo_label(), Some("Paste item"));
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(!copy_path.exists());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 1);
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(copy_path.exists());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 2);

        // 3. Delete two items to the Recycle Bin, undo, and redo.
        let items: Vec<_> = app
            .config
            .desktop
            .space(space)
            .unwrap()
            .items()
            .iter()
            .map(|item| item.id)
            .collect();
        let bin = app.storage.root().join(".test-recycle");
        std::fs::create_dir_all(&bin).unwrap();
        app.remove_space_items(space, items, false, |paths, _| {
            for path in paths {
                std::fs::rename(path, bin.join(path.file_name().unwrap())).unwrap();
            }
        });
        assert_eq!(app.undo.undo_label(), Some("Delete 2 items"));
        assert!(!shortcut_path.exists() && !copy_path.exists());
        assert!(app.config.desktop.space(space).unwrap().items().is_empty());

        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(shortcut_path.exists() && copy_path.exists());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 2);

        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(!shortcut_path.exists() && !copy_path.exists());
        assert!(app.config.desktop.space(space).unwrap().items().is_empty());

        // Restore them again so we can test `remove_space_item_at` and Shift+Delete.
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));

        // 4. `remove_space_item_at` on an item listed in place (which only an
        // older version's Shift-drop made) records only a model change.
        let in_place = desktop_dir.join("keep.txt");
        std::fs::write(&in_place, "keep").unwrap();
        add_item(&mut app.config.desktop, space, &in_place.to_string_lossy());
        assert!(app.remove_space_item_at(space, 2, false, |_| unreachable!("not stored")));
        assert_eq!(app.undo.undo_label(), Some("Delete item"));
        assert!(in_place.exists());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 2);
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 3);

        // 5. Shift+Delete (`permanent = true`) records nothing.
        let undo_count = app.undo.undo.len();
        let first_id = app.config.desktop.space(space).unwrap().items()[0].id;
        app.remove_space_items(space, vec![first_id], true, |paths, _| {
            for path in paths {
                std::fs::remove_file(path).unwrap();
            }
        });
        assert_eq!(app.undo.undo.len(), undo_count);
    }

    #[test]
    fn a_space_deleted_with_its_files_recycled_comes_back_with_them() {
        let scratch = Scratch::new("delete-space-recycled");
        let mut app = test_app_in(&scratch.0);
        let space = create_space(&mut app.config.desktop, "Work", sample_rect(16));
        std::fs::create_dir_all(app.storage.root()).unwrap();
        let first = app.storage.root().join("first.lnk");
        let second = app.storage.root().join("second.lnk");
        let in_place = scratch.0.join("kept.txt");
        for path in [&first, &second, &in_place] {
            std::fs::write(path, "x").unwrap();
            add_item(&mut app.config.desktop, space, &path.to_string_lossy());
        }

        let bin = app.storage.root().join(".test-recycle");
        std::fs::create_dir_all(&bin).unwrap();
        let deleted = app.delete_space_with(
            space,
            crate::app::files::StoredFiles::ToRecycleBin,
            None,
            |paths| {
                assert_eq!(
                    paths,
                    [first.clone(), second.clone()],
                    "never the in-place file"
                );
                for path in paths {
                    std::fs::rename(path, bin.join(path.file_name().unwrap())).unwrap();
                }
            },
        );
        deleted.unwrap();
        assert_eq!(app.undo.undo_label(), Some("Delete space"));
        assert!(app.config.desktop.space(space).is_none());
        assert!(!first.exists() && !second.exists());
        assert!(in_place.exists());

        // Undo restores the space and both recycled shortcuts.
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 3);
        assert!(first.exists() && second.exists() && in_place.exists());

        // Redo recycles them again and deletes the space.
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert!(app.config.desktop.space(space).is_none());
        assert!(!first.exists() && !second.exists());
        assert!(in_place.exists());
    }

    #[test]
    fn a_space_whose_files_could_not_be_recycled_stays_with_no_entry() {
        let scratch = Scratch::new("delete-space-kept");
        let mut app = test_app_in(&scratch.0);
        let space = create_space(&mut app.config.desktop, "Work", sample_rect(16));
        std::fs::create_dir_all(app.storage.root()).unwrap();
        let stored = app.storage.root().join("busy.lnk");
        std::fs::write(&stored, "x").unwrap();
        add_item(&mut app.config.desktop, space, &stored.to_string_lossy());

        let deleted = app.delete_space_with(
            space,
            crate::app::files::StoredFiles::ToRecycleBin,
            None,
            |_| {},
        );
        assert!(deleted.is_err());
        assert!(app.config.desktop.space(space).is_some());
        assert!(stored.exists());
        assert_eq!(app.undo.undo_label(), None);
        assert!(!app.undo.is_recording());
    }

    #[test]
    fn emptying_recycle_bin_before_undo_is_stale_and_changes_nothing() {
        let scratch = Scratch::new("empty-recycle-bin");
        let mut app = test_app_in(&scratch.0);
        let space = create_space(&mut app.config.desktop, "Work", sample_rect(16));

        let stored = app.storage.root().join("gone.txt");
        std::fs::create_dir_all(app.storage.root()).unwrap();
        std::fs::write(&stored, "gone").unwrap();
        let item = add_item(&mut app.config.desktop, space, &stored.to_string_lossy());

        let bin = app.storage.root().join(".test-recycle");
        std::fs::create_dir_all(&bin).unwrap();
        app.remove_space_items(space, vec![item], false, |paths, _| {
            for path in paths {
                std::fs::rename(path, bin.join(path.file_name().unwrap())).unwrap();
            }
        });
        assert_eq!(app.undo.undo_label(), Some("Delete item"));

        // Empty the Recycle Bin before undoing.
        std::fs::remove_dir_all(&bin).unwrap();

        assert_eq!(
            app.apply_undo(),
            StepOutcome::Stale("Delete item".to_string())
        );
        assert!(app.config.desktop.space(space).unwrap().items().is_empty());
        assert!(!stored.exists());
    }

    #[test]
    fn view_and_lens_changes_each_record_one_entry() {
        let mut app = test_app();
        let space = create_space(&mut app.config.desktop, "Work", sample_rect(16));

        // A view change: one entry, undone and redone.
        let (applied, _) = app.change_view(
            space,
            SpaceView::default().with_mode(ViewMode::LargeIcons),
            Point::new(40, 40),
            "Change view",
        );
        assert!(applied);
        assert_eq!(app.undo.undo_label(), Some("Change view"));
        assert_eq!(
            app.config.desktop.space(space).unwrap().view().mode,
            ViewMode::LargeIcons
        );
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(
            app.config.desktop.space(space).unwrap().view().mode,
            ViewMode::Icons
        );
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(
            app.config.desktop.space(space).unwrap().view().mode,
            ViewMode::LargeIcons
        );

        // A lens's folder-view edit: one entry that restores show_hidden.
        let lens = create_lens(&mut app.config.desktop, "Docs", sample_rect(20), "C:/docs");
        let mut folder_view = app
            .config
            .desktop
            .space(lens)
            .unwrap()
            .folder_view()
            .unwrap()
            .clone();
        folder_view.show_hidden = true;
        let (applied, _) = app.change_lens_view(lens, folder_view, Point::new(60, 40));
        assert!(applied);
        assert_eq!(app.undo.undo_label(), Some("Change lens view"));
        assert!(
            app.config
                .desktop
                .space(lens)
                .unwrap()
                .folder_view()
                .unwrap()
                .show_hidden
        );
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert!(
            !app.config
                .desktop
                .space(lens)
                .unwrap()
                .folder_view()
                .unwrap()
                .show_hidden
        );

        // Change folder…: one entry that restores the old folder and title.
        let (applied, _) = app.set_lens_folder(
            lens,
            PathBuf::from("C:/other"),
            "Other".to_string(),
            Point::new(60, 40),
        );
        assert!(applied);
        assert_eq!(app.undo.undo_label(), Some("Change folder"));
        assert_eq!(
            app.config
                .desktop
                .space(lens)
                .unwrap()
                .folder_view()
                .unwrap()
                .path,
            PathBuf::from("C:/other")
        );
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        let lens_space = app.config.desktop.space(lens).unwrap();
        assert_eq!(
            lens_space.folder_view().unwrap().path,
            PathBuf::from("C:/docs")
        );
        assert_eq!(lens_space.title(), "Docs");
    }

    fn lens_with_two_files(app: &mut App) -> (SpaceId, Vec<deskspace_core::source::FolderEntry>) {
        let lens = create_lens(&mut app.config.desktop, "L", sample_rect(16), "C:/L");
        let entry = |name: &str, size| deskspace_core::source::FolderEntry {
            path: PathBuf::from(format!("C:/L/{name}")),
            label: name.into(),
            kind: deskspace_core::item::ItemKind::File,
            size: Some(size),
            modified: None,
            created: None,
            hidden: false,
            cloud_status: Default::default(),
        };
        let listing = vec![entry("a", 1), entry("b", 2)];
        crate::fixtures::sync_lens(&mut app.config.desktop, lens, listing.clone());
        (lens, listing)
    }

    fn sorted_by_size(app: &App, lens: SpaceId) -> SpaceView {
        let mut view = app.config.desktop.space(lens).unwrap().view().clone();
        view.sort.key = SortKey::Size;
        view.sort.descending = true;
        view
    }

    /// A lens's items are replaced by the list its worker builds after a sort,
    /// which used to make the entry stale, so a lens's sort could never undo.
    #[test]
    fn a_lens_sort_undoes_and_redoes_after_its_new_list_arrives() {
        let mut app = test_app();
        let (lens, listing) = lens_with_two_files(&mut app);
        let view = sorted_by_size(&app, lens);
        app.change_view(lens, view, Point::default(), "Sort lens");
        crate::fixtures::sync_lens(&mut app.config.desktop, lens, listing.clone());
        assert_eq!(
            app.config.desktop.space(lens).unwrap().items()[0].label,
            "b",
            "the new list is in the new order"
        );

        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        let space = app.config.desktop.space(lens).unwrap();
        assert_eq!(space.view().sort.key, SortKey::Name);
        assert_eq!(space.items().len(), 2, "the lens keeps showing its files");

        crate::fixtures::sync_lens(&mut app.config.desktop, lens, listing);
        assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
        assert_eq!(
            app.config.desktop.space(lens).unwrap().view().sort.key,
            SortKey::Size
        );
    }

    #[test]
    fn a_file_changing_in_a_lens_leaves_its_undo_entries_good() {
        let mut app = test_app();
        let (lens, mut listing) = lens_with_two_files(&mut app);
        let view = sorted_by_size(&app, lens);
        app.change_view(lens, view, Point::default(), "Sort lens");
        listing.pop();
        crate::fixtures::sync_lens(&mut app.config.desktop, lens, listing);
        assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
        assert_eq!(app.config.desktop.space(lens).unwrap().items().len(), 1);
    }

    #[test]
    fn an_undo_entry_stores_no_lens_items() {
        let mut app = test_app();
        let (lens, _) = lens_with_two_files(&mut app);
        let view = sorted_by_size(&app, lens);
        app.change_view(lens, view, Point::default(), "Sort lens");
        let change = &app.undo.undo.last().unwrap().spaces[0];
        assert!(change.before.as_ref().unwrap().1.items().is_empty());
        assert!(change.after.as_ref().unwrap().1.items().is_empty());
    }
}
