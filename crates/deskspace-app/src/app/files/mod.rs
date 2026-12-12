//! `App` files: drops, storage, deletion, and desktop reconciliation.

mod delete;
mod shortcuts;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use deskspace_core::geometry::Point;
use deskspace_core::{Command, ItemId, Space, SpaceId, is_shortcut_file};
use deskspace_platform::{
    DropAction, OnCollision, ShellItem, Ui, desktop_directory, is_inside, item_facts, notify_moved,
};

use super::undo::{FileChange, add_items_label, move_items_label, new_shortcuts_label};
use super::{App, Surface};
use crate::storage::{path_key, same_path};

#[cfg(test)]
pub(super) use delete::delete_consequence;
pub(super) use delete::{delete_needs_confirmation, stored_paths};
pub(super) use shortcuts::ShortcutSource;

/// The dropped `paths` worth handing to the shell for `folder`, in order. A
/// path already directly in `folder`, `folder` itself, and any folder that
/// contains `folder` are left out: the first would not change, and the others
/// cannot move into themselves.
fn paths_to_transfer(paths: &[PathBuf], folder: &Path) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|path| {
            let already_there = path
                .parent()
                .is_some_and(|parent| same_path(parent, folder));
            !already_there && !same_path(path, folder) && !is_inside(folder, path)
        })
        .cloned()
        .collect()
}

/// What a drop on a normal space does with each of its paths (ROADMAP D3), in
/// the order they came.
#[derive(Debug, Default, PartialEq, Eq)]
struct SpaceDrop {
    /// Items DeskSpace already lists, which change space.
    listed: Vec<ItemId>,
    /// Shortcut files that move into the store.
    stored: Vec<PathBuf>,
    /// Files and folders that stay where they are and get a shortcut in the
    /// store (a shortcut file is copied).
    linked: Vec<PathBuf>,
}

/// Sorts dropped `paths` for a normal space. `known` finds the item
/// DeskSpace lists for a path, and `in_a_lens` says whether a path belongs to
/// a lens's folder, whose files stay there. Only `DropAction::Move` (a plain
/// drop) moves a shortcut file, and only `DropAction::Copy` (a pasted copy)
/// leaves a listed item in its space and links to its file instead.
fn plan_space_drop(
    paths: &[PathBuf],
    action: DropAction,
    known: impl Fn(&Path) -> Option<ItemId>,
    in_a_lens: impl Fn(&Path) -> bool,
) -> SpaceDrop {
    let mut plan = SpaceDrop::default();
    let mut seen = HashSet::new();
    for path in paths {
        // A drop can name a file that no longer exists (for example a stale
        // desktop icon). Listing it would show a label without an icon, so it
        // is skipped.
        if !path.exists() {
            tracing::warn!(path = %path.display(), "dropped file does not exist; ignored");
            continue;
        }
        // The same file can arrive twice, in two spellings.
        if !seen.insert(path_key(path)) {
            continue;
        }
        let listed = match action {
            DropAction::Move | DropAction::KeepInPlace => known(path),
            DropAction::Copy => None,
        };
        if let Some(item) = listed {
            plan.listed.push(item);
        } else if action == DropAction::Move && is_shortcut_file(path) && !in_a_lens(path) {
            plan.stored.push(path.clone());
        } else {
            plan.linked.push(path.clone());
        }
    }
    plan
}

/// Where a deleted space's stored files go. Items listed in place are only
/// unlisted either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum StoredFiles {
    /// Back to the desktop, Delete space's default (ROADMAP D3).
    ToDesktop,
    /// To the Recycle Bin: Delete space's "Delete them", and the debug
    /// window's Delete all spaces (ROADMAP D14), so test files never pile up
    /// on the desktop.
    ToRecycleBin,
}

impl App {
    /// A file drop on `surface`: moves, keeps, or copies the files into the
    /// space, or opens a space at the desktop layer.
    pub(super) fn on_files_dropped(
        &mut self,
        ui: &mut Ui,
        surface: Surface,
        at: Point,
        paths: Vec<PathBuf>,
        action: DropAction,
    ) {
        self.drop_onto(ui, surface, at, |app, ui, space| {
            app.add_dropped(ui, space, at, paths, action);
        });
    }

    /// A dropped shell item (a Start-menu or taskbar app) becomes a shortcut
    /// in the space, or in a new space at the desktop layer.
    pub(super) fn on_shell_items_dropped(
        &mut self,
        ui: &mut Ui,
        surface: Surface,
        at: Point,
        items: Vec<ShellItem>,
    ) {
        let sources = items.into_iter().map(ShortcutSource::Shell).collect();
        self.drop_onto(ui, surface, at, |app, ui, space| {
            app.add_shortcuts(ui, space, at, sources);
        });
    }

    /// Runs `add` on the space a drop on `surface` at `at` goes into: that
    /// space, or, for the desktop layer, a new space opened at the drop point
    /// (ROADMAP D7). A new space the drop left empty, because nothing could
    /// be added, closes again.
    pub(super) fn drop_onto(
        &mut self,
        ui: &mut Ui,
        surface: Surface,
        at: Point,
        add: impl FnOnce(&mut Self, &mut Ui, SpaceId),
    ) {
        if surface == Surface::Desktop {
            self.undo.begin("New space");
        }
        let target = match surface {
            Surface::Space(id) => id,
            Surface::Desktop => match self.create_space_for_drop(ui, at) {
                Some(id) => id,
                None => {
                    self.undo.cancel();
                    return;
                }
            },
        };
        add(self, ui, target);
        let left_empty = surface == Surface::Desktop
            && self
                .config
                .desktop
                .space(target)
                .is_some_and(|space| space.items().is_empty());
        if left_empty {
            self.delete_space(ui, target);
            self.undo.cancel();
            return;
        }
        if surface == Surface::Desktop {
            self.undo.finish(&self.config.desktop);
        }
    }

    pub(super) fn add_dropped(
        &mut self,
        ui: &mut Ui,
        target: SpaceId,
        at: Point,
        paths: Vec<PathBuf>,
        action: DropAction,
    ) {
        // A lens shows a real folder (ROADMAP D3): the files go there through
        // the shell, never into the store or the lens's item list.
        if let Some(folder) = self.lens_folder(target) {
            self.drop_into_lens(ui, folder, paths, action);
            return;
        }
        let touched = self.add_to_space(target, at, paths, action);
        for id in &touched {
            self.refresh_space(ui, *id);
        }
        // A loose desktop item that was dropped in has moved off the desktop,
        // so reconcile the layer now instead of at the next shell refresh.
        if self.layer_active() {
            self.resync_desktop_layer(ui);
        }
        self.refresh_tray(ui);
        self.save(ui);
    }

    /// Adds dropped or pasted `paths` to the normal space `target` as ROADMAP
    /// D3 says, recording one undo entry, and returns the spaces that changed.
    /// An item DeskSpace already lists changes space, except on a pasted copy
    /// (`DropAction::Copy`), which links to its file. On a plain drop
    /// (`DropAction::Move`), a shortcut file moves into the store, or is
    /// copied there when it cannot move (on another drive). Anything else, and
    /// a lens's file of any kind, stays where it is and gets a shortcut in the
    /// store.
    pub(super) fn add_to_space(
        &mut self,
        target: SpaceId,
        at: Point,
        paths: Vec<PathBuf>,
        action: DropAction,
    ) -> HashSet<SpaceId> {
        let index = self.item_index();
        let plan = plan_space_drop(
            &paths,
            action,
            |path| index.get(&path_key(path)).copied(),
            |path| self.in_a_lens(path),
        );
        self.undo.begin(add_items_label(paths.len()));
        let mut touched = HashSet::from([target]);
        let mut moved = self.move_items_into(&plan.listed, target, at, &mut touched);
        let mut linked = plan.linked;
        for path in plan.stored {
            match self.place_dropped(&path) {
                // Not `commit`: one of several commands, refreshed by the caller.
                Some(stored) => {
                    let command = Command::AddItem {
                        space: target,
                        facts: item_facts(&stored),
                        path: stored,
                    };
                    if self.dispatch(command, at).is_applied() {
                        moved += 1;
                    }
                }
                None if path.exists() => linked.push(path),
                None => {}
            }
        }
        let sources: Vec<ShortcutSource> = linked.into_iter().map(ShortcutSource::File).collect();
        let made = if sources.is_empty() {
            0
        } else {
            self.create_shortcuts(target, at, sources).unwrap_or(0)
        };
        let label = match (moved, made) {
            (0, 0) => None,
            (moved, 0) => Some(move_items_label(moved)),
            (0, made) => Some(new_shortcuts_label(made)),
            (moved, made) => Some(add_items_label(moved + made)),
        };
        if let Some(label) = label {
            self.undo.set_label(label);
        }
        self.undo.finish(&self.config.desktop);
        touched
    }

    /// Whether `path` is in a lens's folder, where it belongs to that lens: a
    /// drop on a normal space leaves it there and links to it (ROADMAP D3).
    fn in_a_lens(&self, path: &Path) -> bool {
        self.config
            .desktop
            .spaces()
            .iter()
            .filter_map(Space::folder_view)
            .any(|view| is_inside(path, &view.path))
    }

    /// Moves `items` from their current spaces into `target` inside the open
    /// undo entry, adds the spaces they left to `touched`, and returns how
    /// many moved. An item already in `target` stays as it is.
    fn move_items_into(
        &mut self,
        items: &[ItemId],
        target: SpaceId,
        at: Point,
        touched: &mut HashSet<SpaceId>,
    ) -> usize {
        let mut moved = 0usize;
        for &item in items {
            match self.config.desktop.space_containing(item) {
                Some(source) if source == target => continue,
                Some(source) => {
                    touched.insert(source);
                }
                None => {}
            }
            // Not `commit`: one of several commands, refreshed by the caller.
            if self
                .dispatch(Command::MoveItem { id: item, target }, at)
                .is_applied()
            {
                moved += 1;
            }
        }
        moved
    }

    /// Moves or copies dropped `paths` into a lens's `folder` with the shell's
    /// file operation, which asks before replacing a file. The lens's watch
    /// lists the new files; the normal spaces that listed the moved ones are
    /// pruned.
    pub(super) fn drop_into_lens(
        &mut self,
        ui: &mut Ui,
        folder: PathBuf,
        paths: Vec<PathBuf>,
        action: DropAction,
    ) {
        if !folder.is_dir() {
            tracing::warn!(folder = %folder.display(), "lens folder is missing; drop ignored");
            return;
        }
        if !self.storage.allows_lens(&folder) {
            return;
        }
        let index = self.item_index();
        let listing_spaces: HashSet<SpaceId> = paths
            .iter()
            .filter_map(|path| index.get(&path_key(path)))
            .filter_map(|item| self.config.desktop.space_containing(*item))
            .collect();
        let paths = paths_to_transfer(&paths, &folder);
        if paths.is_empty() {
            return;
        }
        let move_items = match action {
            DropAction::Move => true,
            DropAction::Copy => false,
            // Keeping a file in place means nothing for a folder. The platform
            // never offers it over a lens; the arm keeps the match total.
            DropAction::KeepInPlace => {
                tracing::debug!("keep-in-place drop on a lens ignored");
                return;
            }
        };
        ui.transfer_files(&paths, &folder, move_items, OnCollision::Ask);
        for id in listing_spaces {
            self.prune_missing(ui, id);
        }
    }

    /// Re-reads the shell's loose desktop items and reconciles the layer. Used
    /// after an operation that moved or renamed a loose file, so the layer
    /// follows without waiting for the next shell change.
    pub(super) fn resync_desktop_layer(&mut self, ui: &mut Ui) {
        if !self.layer_active() {
            return;
        }
        self.refresh_desktop_entries();
        self.sync_desktop_layer(ui);
    }

    /// Moves a dropped shortcut file into the store and returns where it went.
    /// `None` when it could not move: it vanished, or it is on another drive,
    /// where a move would be a copy.
    fn place_dropped(&mut self, path: &Path) -> Option<PathBuf> {
        match self.storage.adopt(path) {
            Ok(stored) => {
                if stored != path {
                    tracing::info!(from = %path.display(), to = %stored.display(), "moved into space storage");
                    notify_moved(path, &stored);
                    self.undo.note_file(FileChange::Moved {
                        from: path.to_path_buf(),
                        to: stored.clone(),
                    });
                }
                Some(stored)
            }
            Err(error) => {
                tracing::info!(%error, "the dropped shortcut stays where it is");
                None
            }
        }
    }

    /// Takes an item out of its space when the space is deleted. A file that
    /// was moved into the space storage goes back to the desktop first, so
    /// nothing is left behind in a folder the user never sees. Returns false
    /// if that move failed; the item then stays.
    pub(super) fn release_item(&mut self, id: ItemId, desktop_override: Option<&Path>) -> bool {
        let Some(path) = self.config.desktop.item(id).map(|item| item.path.clone()) else {
            return false;
        };
        let in_lens = self
            .config
            .desktop
            .space_containing(id)
            .and_then(|space| self.config.desktop.space(space))
            .is_some_and(Space::is_lens);
        if !in_lens && self.storage.contains(&path) && path.exists() {
            let resolved;
            let desktop = match desktop_override {
                Some(dir) => dir,
                None => match desktop_directory() {
                    Ok(dir) => {
                        resolved = dir;
                        &resolved
                    }
                    Err(error) => {
                        tracing::error!(%error, "cannot find the desktop folder");
                        return false;
                    }
                },
            };
            match self.storage.release(&path, desktop) {
                Ok(back) => {
                    tracing::info!(to = %back.display(), "moved back to the desktop");
                    self.icons.invalidate(&back);
                    notify_moved(&path, &back);
                    self.undo.note_file(FileChange::Moved {
                        from: path,
                        to: back,
                    });
                }
                Err(error) => {
                    tracing::error!(%error, "could not move the item back to the desktop");
                    return false;
                }
            }
        }
        let near = self
            .config
            .desktop
            .space_containing(id)
            .map_or(Point::ZERO, |space| self.space_center(space));
        // Not `commit`: the caller loops over items and refreshes once.
        self.dispatch(Command::RemoveItem { id }, near).is_applied()
    }
}

#[cfg(test)]
mod tests {
    use deskspace_config::{Config, ConfigStore};
    use deskspace_core::Rect;

    use super::*;
    use crate::fixtures::{add_item, create_lens, create_space};

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    /// A scratch folder holding `names` as files (a name without an
    /// extension is a folder), removed when dropped. A drop skips a path that
    /// does not exist, so its tests need real ones.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str, names: &[&str]) -> Self {
            let root = std::env::temp_dir()
                .join(format!("deskspace-drop-test-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for name in names {
                let path = root.join(name);
                if path.extension().is_some() {
                    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                    std::fs::write(&path, name).unwrap();
                } else {
                    std::fs::create_dir_all(&path).unwrap();
                }
            }
            Self(root)
        }

        fn paths(&self, names: &[&str]) -> Vec<PathBuf> {
            names.iter().map(|name| self.0.join(name)).collect()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_plain_drop_moves_shortcut_files_and_links_everything_else() {
        let names = [
            "App.lnk",
            "notes.txt",
            "Site.URL",
            "Lens/Tool.lnk",
            "Folder",
        ];
        let scratch = Scratch::new("plan", &names);
        let dropped = scratch.paths(&names);
        let lens = scratch.0.join("Lens");
        let in_lens = |path: &Path| is_inside(path, &lens);

        let plain = plan_space_drop(&dropped, DropAction::Move, |_| None, in_lens);
        assert_eq!(plain.stored, scratch.paths(&["App.lnk", "Site.URL"]));
        assert_eq!(
            plain.linked,
            scratch.paths(&["notes.txt", "Lens/Tool.lnk", "Folder"])
        );
        assert!(plain.listed.is_empty());

        let kept = plan_space_drop(&dropped, DropAction::KeepInPlace, |_| None, in_lens);
        assert!(kept.stored.is_empty());
        assert_eq!(kept.linked, dropped);
    }

    #[test]
    fn an_item_deskspace_lists_changes_space_whatever_the_modifier() {
        let scratch = Scratch::new("listed", &["App.lnk", "notes.txt"]);
        let dropped = scratch.paths(&["App.lnk", "notes.txt"]);
        let known = |path: &Path| same_path(path, &dropped[1]).then_some(ItemId(7));
        for action in [DropAction::Move, DropAction::KeepInPlace] {
            let plan = plan_space_drop(&dropped, action, known, |_| false);
            assert_eq!(plan.listed, [ItemId(7)]);
            assert!(!plan.linked.contains(&dropped[1]));
        }
    }

    #[test]
    fn a_pasted_copy_links_every_path_and_moves_nothing() {
        let scratch = Scratch::new("copied", &["App.lnk", "notes.txt", "Folder"]);
        let pasted = scratch.paths(&["App.lnk", "notes.txt", "Folder"]);
        let known = |path: &Path| same_path(path, &pasted[1]).then_some(ItemId(7));
        let plan = plan_space_drop(&pasted, DropAction::Copy, known, |_| false);
        assert!(plan.listed.is_empty() && plan.stored.is_empty());
        assert_eq!(plan.linked, pasted);
    }

    #[test]
    fn a_missing_path_is_skipped_and_a_repeated_one_counted_once() {
        let scratch = Scratch::new("repeat", &["notes.txt"]);
        let notes = scratch.0.join("notes.txt");
        let shouted = scratch.0.join("NOTES.TXT");
        let missing = scratch.0.join("gone.txt");
        let plan = plan_space_drop(
            &[notes.clone(), shouted, missing],
            DropAction::Move,
            |_| None,
            |_| false,
        );
        assert_eq!(plan.linked, [notes]);
    }

    #[test]
    fn a_drop_moves_or_copies_shortcut_files_and_moves_listed_items() {
        let scratch = Scratch::new(
            "add",
            &[
                "Desktop/App.lnk",
                "Desktop/Kept.lnk",
                "Lens/Tool.lnk",
                "Old.lnk",
            ],
        );
        let store = ConfigStore::with_path(scratch.0.join("deskspace.toml"));
        let mut app = App::new(Config::new(), store, false);
        let desktop = &mut app.config.desktop;
        let space = create_space(desktop, "Work", Rect::new(0, 0, 300, 200));
        let other = create_space(desktop, "Other", Rect::new(400, 0, 300, 200));
        let lens_folder = scratch.0.join("Lens");
        create_lens(
            desktop,
            "Lens",
            Rect::new(800, 0, 300, 200),
            &lens_folder.to_string_lossy(),
        );
        let old = scratch.0.join("Old.lnk");
        let listed = add_item(desktop, other, &old.to_string_lossy());
        let [app_lnk, kept, tool] = [
            scratch.0.join("Desktop/App.lnk"),
            scratch.0.join("Desktop/Kept.lnk"),
            lens_folder.join("Tool.lnk"),
        ];
        let at = Point::new(10, 10);

        // A plain drop moves a shortcut file into the store and an item from
        // another space into this one, but copies a lens's shortcut.
        let touched = app.add_to_space(
            space,
            at,
            vec![app_lnk.clone(), old.clone(), tool.clone()],
            DropAction::Move,
        );
        assert_eq!(touched, HashSet::from([space, other]));
        assert_eq!(app.undo.undo_label(), Some("Add 3 items"));
        assert!(!app_lnk.exists() && app.storage.root().join("App.lnk").exists());
        assert!(tool.exists() && app.storage.root().join("Tool.lnk").exists());
        assert_eq!(app.config.desktop.space_containing(listed), Some(space));
        assert!(app.config.desktop.space(other).unwrap().items().is_empty());

        // Shift keeps the original and copies the shortcut.
        app.add_to_space(space, at, vec![kept.clone()], DropAction::KeepInPlace);
        assert_eq!(app.undo.undo_label(), Some("New shortcut"));
        assert!(kept.exists() && app.storage.root().join("Kept.lnk").exists());
        assert_eq!(app.config.desktop.space(space).unwrap().items().len(), 4);

        // A pasted copy leaves a listed item where it is and copies its
        // shortcut file, which stays too.
        app.add_to_space(other, at, vec![old.clone()], DropAction::Copy);
        assert_eq!(app.undo.undo_label(), Some("New shortcut"));
        assert_eq!(app.config.desktop.space_containing(listed), Some(space));
        assert!(old.exists() && app.storage.root().join("Old.lnk").exists());
        assert_eq!(app.config.desktop.space(other).unwrap().items().len(), 1);
    }

    #[test]
    fn a_shortcut_file_that_cannot_move_is_copied_into_the_store() {
        let scratch = Scratch::new("unmovable", &["Desktop/App.lnk"]);
        let store = ConfigStore::with_path(scratch.0.join("deskspace.toml"));
        let mut app = App::new(Config::new(), store, false);
        let space = create_space(&mut app.config.desktop, "Work", Rect::new(0, 0, 300, 200));
        let app_lnk = scratch.0.join("Desktop/App.lnk");
        // Held open without sharing delete, as a file on another drive
        // cannot be renamed into the store.
        let held = std::os::windows::fs::OpenOptionsExt::share_mode(
            std::fs::OpenOptions::new().read(true),
            0x1,
        )
        .open(&app_lnk)
        .unwrap();

        app.add_to_space(
            space,
            Point::new(10, 10),
            vec![app_lnk.clone()],
            DropAction::Move,
        );
        drop(held);
        assert!(app_lnk.exists() && app.storage.root().join("App.lnk").exists());
        assert_eq!(app.undo.undo_label(), Some("New shortcut"));
    }

    #[test]
    fn a_file_already_in_the_folder_is_not_transferred() {
        let kept = paths_to_transfer(
            &paths(&["C:/Lens/a.txt", "c:/lens/b.txt"]),
            Path::new("C:/Lens"),
        );
        assert!(kept.is_empty());
    }

    #[test]
    fn the_folder_itself_is_not_transferred() {
        let kept = paths_to_transfer(&paths(&["C:/Lens"]), Path::new("C:/lens"));
        assert!(kept.is_empty());
    }

    #[test]
    fn a_folder_containing_the_target_is_not_transferred() {
        let kept = paths_to_transfer(
            &paths(&["C:/Users", "C:/Users/me"]),
            Path::new("C:/Users/me/Lens"),
        );
        assert!(kept.is_empty());
    }

    #[test]
    fn a_mixed_drop_keeps_only_the_valid_paths_in_order() {
        let kept = paths_to_transfer(
            &paths(&[
                "C:/Other/z.txt",
                "C:/Lens/a.txt",
                "C:/Users",
                "C:/Other/b.txt",
                "C:/Users/me/Lens",
            ]),
            Path::new("C:/Users/me/Lens"),
        );
        assert_eq!(
            kept,
            paths(&["C:/Other/z.txt", "C:/Lens/a.txt", "C:/Other/b.txt"])
        );
    }
}
