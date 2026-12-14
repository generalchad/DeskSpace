//! Deleting spaces and items, pruning missing files, and returning stored files.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use deskspace_core::{Command, ItemId, Space, SpaceId};
use deskspace_platform::{IconUser, Play, Ui, Way, file_is_gone};

use super::super::undo::{FileChange, delete_items_label};
use super::super::{App, Surface};
use super::{StoredFiles, desktop_directory};
use crate::storage::ItemStore;

/// Deleting an empty space loses nothing, so it happens without asking. A lens
/// always asks, because it points at a folder the user may not expect to
/// stay.
pub(in crate::app) fn delete_needs_confirmation(space: &Space) -> bool {
    space.is_lens() || !space.items().is_empty()
}

/// What deleting `space`, with `stored` of its items in the space storage,
/// does to the files. With stored files, the prompt's buttons choose where
/// they go (`STORED_FILES_CHOICES` in `app/files/delete.rs`), so this names both.
pub(in crate::app) fn delete_consequence(space: &Space, stored: usize) -> String {
    if let Some(view) = space.folder_view() {
        return format!(
            "It shows the folder \u{201C}{}\u{201D}. The folder and its files stay where they are.",
            view.path.display()
        );
    }
    let count = space.items().len();
    let plural = |n: usize| if n == 1 { "item" } else { "items" };
    match (count, stored) {
        (0, _) => "It is empty.".to_string(),
        (_, 0) => format!(
            "Its {count} {} will be removed from DeskSpace. The files themselves are not deleted.",
            plural(count)
        ),
        _ => {
            let in_place = if count > stored {
                " Items shown in place keep their files where they are."
            } else {
                ""
            };
            format!(
                "Its {count} {} will be removed from DeskSpace. The {stored} {} stored in the \
                 space can move back to the desktop, or be deleted to the Recycle Bin.{in_place}",
                plural(count),
                if stored == 1 { "file" } else { "files" }
            )
        }
    }
}

/// The answers to deleting a space that holds stored files, in button order,
/// with where each sends them; `None` is Cancel. The first is the default, so
/// Enter moves them to the desktop as Delete space always has. Cancel stays
/// last: `Ui::choose` reports Esc as `IDCANCEL`, which is 2.
const STORED_FILES_CHOICES: [(&str, Option<StoredFiles>); 3] = [
    ("Move to the desktop", Some(StoredFiles::ToDesktop)),
    ("Delete them", Some(StoredFiles::ToRecycleBin)),
    ("Cancel", None),
];

/// Where the button at `answer` of `STORED_FILES_CHOICES` sends the stored
/// files, or `None` to keep the space (Cancel, Esc, or a closed dialog).
fn stored_files_for(answer: Option<usize>) -> Option<StoredFiles> {
    answer
        .and_then(|index| STORED_FILES_CHOICES.get(index))
        .and_then(|(_, stored)| *stored)
}

/// File operations can finish only part of a batch, even when history is off.
#[derive(Debug, Default)]
struct FileSteps {
    completed: Vec<(ItemId, FileChange)>,
    failed: Vec<PathBuf>,
}

impl App {
    /// Deletes every selected item's file with the shell, then drops the items
    /// whose files are gone. Unless `permanent` is set they go to the Recycle
    /// Bin, as Explorer's Delete key does; `permanent` is Shift+Delete. A file
    /// the shell could not delete (for example one in use) stays listed. An item
    /// whose file is already missing is dropped without a shell operation. This
    /// is distinct from deleting a space, which returns its stored files to
    /// the desktop unless the user chooses to delete them.
    pub(in crate::app) fn delete_selected_items(&mut self, ui: &mut Ui, permanent: bool) {
        let Some(surface) = self.selection.surface else {
            return;
        };
        let items = self.active_items();
        if items.is_empty() {
            return;
        }
        self.selection.clear_items();
        self.pointer.clear_hover();
        match surface {
            Surface::Space(space) => {
                self.remove_space_items(space, items, permanent, |paths, permanent| {
                    ui.delete_files(paths, permanent);
                });
                self.refresh_space(ui, space);
                self.refresh_tray(ui);
                self.save(ui);
            }
            // The layer mirrors the Desktop folder, so re-reading it drops
            // whatever the shell removed.
            Surface::Desktop => {
                let paths: Vec<PathBuf> = items
                    .iter()
                    .filter_map(|item| self.config.desktop.item(*item))
                    .filter(|item| item.path.exists())
                    .map(|item| item.path.clone())
                    .collect();
                if !paths.is_empty() {
                    ui.delete_files(&paths, permanent);
                }
                self.resync_desktop_layer(ui);
            }
        }
    }

    /// Deletes `items` from `space` using `delete_files`, recording an undo
    /// entry unless `permanent` is set.
    pub(in crate::app) fn remove_space_items(
        &mut self,
        space: SpaceId,
        items: Vec<ItemId>,
        permanent: bool,
        delete_files: impl FnOnce(&[PathBuf], bool),
    ) {
        if !permanent {
            self.undo.begin(delete_items_label(items.len()));
        }
        let paths: Vec<PathBuf> = items
            .iter()
            .filter_map(|item| self.config.desktop.item(*item))
            .filter(|item| item.path.exists())
            .map(|item| item.path.clone())
            .collect();
        if !paths.is_empty() {
            let at = SystemTime::now();
            delete_files(&paths, permanent);
            if !permanent {
                for path in paths {
                    if !path.exists() {
                        self.undo
                            .note_file(FileChange::Recycled { original: path, at });
                    }
                }
            }
        }
        let near = self.space_center(space);
        let mut removed = 0usize;
        for item in items {
            let gone = self
                .config
                .desktop
                .item(item)
                .is_none_or(|item| !item.path.exists());
            if gone {
                self.forget_item(item);
                // Not `commit`: the file already moved, so the caller saves once.
                if self
                    .dispatch(Command::RemoveItem { id: item }, near)
                    .is_applied()
                {
                    removed += 1;
                }
            }
        }
        if !permanent {
            if removed > 0 {
                self.undo.set_label(delete_items_label(removed));
            }
            self.undo.finish(&self.config.desktop);
        }
    }

    /// Deletes the `index`-th item of space `space` after asking, from the X
    /// on the settings window's Items page (ROADMAP D3): a file in the
    /// space storage goes to the Recycle Bin, and an item listed in place is
    /// only removed from the space, so the user's original is never deleted.
    /// If the shell cannot delete the file (for example it is in use), the
    /// item stays.
    pub(in crate::app) fn delete_space_item(&mut self, ui: &mut Ui, space: SpaceId, index: usize) {
        let Some((path, label)) = self
            .config
            .desktop
            .space(space)
            .and_then(|space| space.items().get(index))
            .map(|item| (item.path.clone(), item.label.clone()))
        else {
            return;
        };
        let recycles = self
            .config
            .desktop
            .space(space)
            .is_some_and(|space| recycles_on_delete(space, &self.storage, &path));
        if !ui.confirm("Delete item", &delete_item_question(&label, recycles)) {
            return;
        }
        if !self.remove_space_item_at(space, index, recycles, |file| {
            ui.delete_files(std::slice::from_ref(&file.to_path_buf()), false);
        }) {
            return;
        }
        self.refresh_space(ui, space);
        self.refresh_tray(ui);
        self.save(ui);
        self.refresh_settings(ui);
    }

    pub(in crate::app) fn remove_space_item_at(
        &mut self,
        space: SpaceId,
        index: usize,
        recycles: bool,
        delete_file: impl FnOnce(&Path),
    ) -> bool {
        let Some((item, path)) = self
            .config
            .desktop
            .space(space)
            .and_then(|space| space.items().get(index))
            .map(|item| (item.id, item.path.clone()))
        else {
            return false;
        };
        self.undo.begin(delete_items_label(1));
        if recycles && path.exists() {
            let at = SystemTime::now();
            delete_file(&path);
            if path.exists() {
                tracing::warn!(path = %path.display(), "the item's file could not be deleted; it stays");
                self.undo.cancel();
                return false;
            }
            self.undo
                .note_file(FileChange::Recycled { original: path, at });
        }
        self.forget_item(item);
        let near = self.space_center(space);
        // Not `commit`: the file already moved, so the caller saves once.
        self.dispatch(Command::RemoveItem { id: item }, near);
        self.undo.finish(&self.config.desktop);
        true
    }

    /// Forgets an item's transient per-item state (the selection, cut
    /// ghosting, any independent check, and the hover) after it is removed or
    /// its file is gone.
    pub(in crate::app) fn forget_item(&mut self, item: ItemId) {
        self.selection.forget(item);
        self.pointer.clear_hover_for_item(item);
    }

    /// Drops items whose files are gone in every space, after a drag that
    /// may have moved files out of any of them. Startup's check runs on the
    /// icon worker instead (`app/facts.rs`).
    pub(in crate::app) fn prune_all_missing(&mut self, ui: &mut Ui) {
        let ids: Vec<SpaceId> = self
            .config
            .desktop
            .spaces()
            .iter()
            .map(|space| space.id)
            .collect();
        for id in ids {
            self.prune_missing(ui, id);
        }
    }

    /// Removes items whose files are gone, for example after a shell command
    /// deleted one or a drag moved it elsewhere.
    pub(in crate::app) fn prune_missing(&mut self, ui: &mut Ui, id: SpaceId) {
        let items: Vec<ItemId> = self
            .config
            .desktop
            .space(id)
            .map(|space| space.items().iter().map(|item| item.id).collect())
            .unwrap_or_default();
        if self.remove_gone(id, &items) == 0 {
            return;
        }
        self.refresh_space(ui, id);
        self.refresh_tray(ui);
        self.save(ui);
    }

    /// Removes those of `items` in space `id` whose files are gone, and
    /// returns how many went. The one place an item is dropped for its file:
    /// each file is read here, at the path the item has now, so an item
    /// renamed since someone found its file missing is kept, and so is one
    /// whose drive or share does not answer (`file_is_gone`).
    pub(in crate::app) fn remove_gone(&mut self, id: SpaceId, items: &[ItemId]) -> usize {
        let gone: Vec<ItemId> = self
            .config
            .desktop
            .space(id)
            .map(|space| {
                items
                    .iter()
                    .filter_map(|item| space.item(*item))
                    .filter(|item| file_is_gone(&item.path))
                    .map(|item| item.id)
                    .collect()
            })
            .unwrap_or_default();
        let near = self.space_center(id);
        for item in &gone {
            // Not `commit`: one of several commands, which the caller
            // repaints and saves once.
            self.dispatch(Command::RemoveItem { id: *item }, near);
            self.forget_item(*item);
        }
        gone.len()
    }

    pub(in crate::app) fn delete_space(&mut self, ui: &mut Ui, id: SpaceId) {
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let stored = space
            .items()
            .iter()
            .filter(|item| self.storage.contains(&item.path))
            .count();
        let stored_files = if !delete_needs_confirmation(space) {
            StoredFiles::ToDesktop
        } else {
            let question = format!(
                "Delete the space \"{}\"?\n\n{}",
                space.title(),
                delete_consequence(space, stored)
            );
            if stored > 0 && !space.is_lens() {
                let buttons = STORED_FILES_CHOICES.map(|(label, _)| label);
                match stored_files_for(ui.choose("Delete space", &question, &buttons, 0)) {
                    Some(stored_files) => stored_files,
                    None => return,
                }
            } else if ui.confirm("Delete space", &question) {
                StoredFiles::ToDesktop
            } else {
                return;
            }
        };
        self.delete_space_now(ui, id, stored_files);
    }

    /// Keep the space until all stored files reach their destination.
    pub(in crate::app) fn delete_space_now(
        &mut self,
        ui: &mut Ui,
        id: SpaceId,
        stored: StoredFiles,
    ) {
        if self.config.desktop.space(id).is_none() {
            return;
        }
        let group_peers = self.tab_group_peers(id);
        let steps = self.release_files(id, stored, None, |paths| {
            ui.delete_files(paths, false);
        });
        let desktop_changed = stored == StoredFiles::ToDesktop && !steps.completed.is_empty();
        let result = self.finish_deletion(id, steps, Some(ui));
        if desktop_changed {
            self.resync_desktop_layer(ui);
        }
        if let Err(message) = result {
            self.refresh_space(ui, id);
            self.refresh_tray(ui);
            self.refresh_settings(ui);
            self.save(ui);
            ui.alert("DeskSpace kept the space", &message);
            return;
        }
        for &peer in &group_peers {
            self.refresh_space(ui, peer);
        }
        self.sync_watches(ui);
        if group_peers.is_empty() {
            self.sync_windows(ui);
        } else {
            // Another tab of the group already holds this frame, so destroy the
            // deleted tab's window at once instead of animating over it.
            self.sync_windows_with_delete(ui, Play::instant(Way::Out));
        }
        self.save(ui);
    }

    /// Other members of `id`'s tab group, if any.
    fn tab_group_peers(&self, id: SpaceId) -> Vec<SpaceId> {
        self.config
            .desktop
            .space(id)
            .and_then(Space::tab)
            .map(|tab| {
                self.config
                    .desktop
                    .tab_members(tab.group)
                    .into_iter()
                    .filter(|&member| member != id)
                    .collect()
            })
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(in crate::app) fn delete_space_with(
        &mut self,
        id: SpaceId,
        stored: StoredFiles,
        desktop: Option<&Path>,
        recycle: impl FnOnce(&[PathBuf]),
    ) -> Result<(), String> {
        let steps = self.release_files(id, stored, desktop, recycle);
        self.finish_deletion(id, steps, None)
    }

    fn release_files(
        &mut self,
        id: SpaceId,
        stored: StoredFiles,
        desktop_override: Option<&Path>,
        recycle: impl FnOnce(&[PathBuf]),
    ) -> FileSteps {
        let mut steps = FileSteps::default();
        let space = self.config.desktop.space(id).expect("space being deleted");
        if space.is_lens() {
            return steps;
        }
        let mut paths = Vec::new();
        let mut items = Vec::new();
        for item in space
            .items()
            .iter()
            .filter(|item| self.storage.contains(&item.path))
        {
            if item.path.exists() {
                paths.push(item.path.clone());
                items.push(item.id);
            } else if !file_is_gone(&item.path) {
                steps.failed.push(item.path.clone());
            }
        }
        if paths.is_empty() || !steps.failed.is_empty() {
            return steps;
        }
        match stored {
            StoredFiles::ToDesktop => {
                let desktop = match desktop_override
                    .map(Path::to_owned)
                    .map_or_else(desktop_directory, Ok)
                {
                    Ok(dir) => dir,
                    Err(error) => {
                        tracing::error!(%error, "cannot find the desktop folder");
                        steps.failed = paths;
                        return steps;
                    }
                };
                for (item, path) in items.into_iter().zip(paths) {
                    match self.release_item(path.clone(), &desktop) {
                        Some(change) => steps.completed.push((item, change)),
                        None => steps.failed.push(path),
                    }
                }
            }
            StoredFiles::ToRecycleBin => {
                let at = SystemTime::now();
                recycle(&paths);
                for (item, original) in items.into_iter().zip(paths) {
                    if file_is_gone(&original) {
                        steps
                            .completed
                            .push((item, FileChange::Recycled { original, at }));
                    } else {
                        steps.failed.push(original);
                    }
                }
            }
        }
        steps
    }

    fn finish_deletion(
        &mut self,
        id: SpaceId,
        steps: FileSteps,
        ui: Option<&mut Ui>,
    ) -> Result<(), String> {
        if !steps.failed.is_empty() {
            return Err(self.recover_deletion(id, steps, ui));
        }
        self.undo.begin("Delete space");
        if !self
            .dispatch(Command::DeleteSpace { id }, self.space_center(id))
            .is_applied()
        {
            self.undo.cancel();
            return Err(self.recover_deletion(id, steps, ui));
        }
        for (_, change) in steps.completed {
            self.undo.note_file(change);
        }
        self.undo.finish(&self.config.desktop);
        if self.selection.surface == Some(Surface::Space(id)) {
            self.selection.clear();
        }
        self.pointer.clear_hover_on(Surface::Space(id));
        self.view_cache.forget(id);
        self.filter.remove(id);
        self.icons.forget_user(IconUser::Space(id.0));
        // A deleted lens's folder stops being watched; its files stay.
        self.unavailable_lenses.remove(&id);
        Ok(())
    }

    fn recover_deletion(
        &mut self,
        id: SpaceId,
        steps: FileSteps,
        mut ui: Option<&mut Ui>,
    ) -> String {
        let mut message = String::from("DeskSpace could not finish deleting the space.");
        for path in steps.failed {
            message.push_str(&format!("\n{}", path.display()));
        }
        let near = self.space_center(id);
        let mut unrestored = Vec::new();
        for (item, mut change) in steps.completed.into_iter().rev() {
            let original = match &change {
                FileChange::Moved { from, .. } => from.clone(),
                FileChange::Recycled { original, .. } => original.clone(),
                _ => unreachable!("only moves and recycles release stored files"),
            };
            // A replacement at the old name belongs to somebody else. The
            // shell's undelete verb must never be asked to replace it.
            if file_is_gone(&original) && self.reverse_step(&mut ui, &mut change, true) {
                continue;
            }
            let location = if let FileChange::Moved { to, .. } = change {
                to.display().to_string()
            } else {
                "Recycle Bin".to_owned()
            };
            unrestored.push(format!("{} (check {location})", original.display()));
            // Keep an unreachable drive's entries until its contents are known.
            if original.exists() || file_is_gone(&original) {
                self.dispatch(Command::RemoveItem { id: item }, near);
                self.forget_item(item);
            }
        }
        if !unrestored.is_empty() {
            message.push_str("\n\nDeskSpace could not put these files back:\n");
            message.push_str(&unrestored.join("\n"));
        }
        tracing::warn!(%message, "space deletion failed");
        message
    }
}

/// The stored files of `space` that still exist: what Delete all spaces
/// sends to the Recycle Bin. A lens has none: its files are its folder's.
pub(in crate::app) fn stored_paths(space: &Space, storage: &ItemStore) -> Vec<PathBuf> {
    if space.is_lens() {
        return Vec::new();
    }
    space
        .items()
        .iter()
        .map(|item| item.path.clone())
        .filter(|path| storage.contains(path) && path.exists())
        .collect()
}

/// Whether deleting the item at `path` from `space` recycles its file: a lens
/// item (its folder is the real thing, so the next sync would bring it back)
/// and a stored file do; an item listed in place is only unlisted.
fn recycles_on_delete(space: &Space, store: &ItemStore, path: &Path) -> bool {
    space.is_lens() || store.contains(path)
}

/// The confirmation for deleting one item, saying what happens to its file:
/// a file that `recycles` goes to the Recycle Bin, an item shown in place
/// keeps its file where it is.
fn delete_item_question(label: &str, recycles: bool) -> String {
    let consequence = if recycles {
        "It will be moved to the Recycle Bin."
    } else {
        "It will be removed from this space. The file itself stays where it is."
    };
    format!("Delete \u{201C}{label}\u{201D}?\n\n{consequence}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_records_only_finished_steps_for_either_destination() {
        use std::os::windows::fs::OpenOptionsExt;
        for stored in [StoredFiles::ToDesktop, StoredFiles::ToRecycleBin] {
            for count in 0..=2 {
                let (scratch, mut app, id, paths) = stored_pair("steps");
                let desktop = scratch.0.join("Desktop");
                let held: Vec<_> = paths[count..]
                    .iter()
                    .map(|path| {
                        std::fs::OpenOptions::new()
                            .read(true)
                            .share_mode(0)
                            .open(path)
                            .unwrap()
                    })
                    .collect();
                let before = SystemTime::now();
                let steps = app.release_files(id, stored, Some(&desktop), |batch| {
                    assert_eq!(stored, StoredFiles::ToRecycleBin);
                    assert_eq!(batch, paths);
                    for path in &batch[..count] {
                        std::fs::rename(path, scratch.0.join(path.file_name().unwrap())).unwrap();
                    }
                });
                drop(held);
                assert_eq!(steps.failed, paths[count..]);
                assert_eq!(steps.completed.len(), count);
                let space = app.config.desktop.space(id).unwrap();
                assert_eq!(space.items().len(), 2);
                for (index, (item, change)) in steps.completed.iter().enumerate() {
                    assert_eq!(*item, space.items()[index].id);
                    match change {
                        FileChange::Moved { from, to } => {
                            assert_eq!(stored, StoredFiles::ToDesktop);
                            assert_eq!(from, &paths[index]);
                            assert_eq!(*to, desktop.join(["first (2).lnk", "second.lnk"][index]));
                            assert!(to.exists());
                        }
                        FileChange::Recycled { original, at } => {
                            assert_eq!(stored, StoredFiles::ToRecycleBin);
                            assert_eq!(original, &paths[index]);
                            assert!(*at >= before && *at <= SystemTime::now());
                        }
                        _ => panic!("unexpected file step {change:?}"),
                    }
                }
                assert_eq!(
                    std::fs::read_to_string(desktop.join("first.lnk")).unwrap(),
                    "Desktop/first.lnk"
                );
            }
        }
    }

    fn stored_pair(name: &str) -> (super::super::tests::Scratch, App, SpaceId, [PathBuf; 2]) {
        let scratch = super::super::tests::Scratch::new(
            name,
            &[
                "storage/first.lnk",
                "storage/second.lnk",
                "Desktop/first.lnk",
            ],
        );
        let store = deskspace_config::ConfigStore::with_path(scratch.0.join("deskspace.toml"));
        let mut app = App::new(deskspace_config::Config::new(), store, false);
        let id = crate::fixtures::create_space(
            &mut app.config.desktop,
            "Work",
            deskspace_core::Rect::new(0, 0, 300, 200),
        );
        let paths = ["first.lnk", "second.lnk"].map(|file| app.storage.root().join(file));
        for path in &paths {
            crate::fixtures::add_item(&mut app.config.desktop, id, &path.to_string_lossy());
        }
        (scratch, app, id, paths)
    }

    #[test]
    fn partial_deletion_restores_files_and_preserves_history_even_when_suppressed() {
        use crate::app::undo::StepOutcome;
        use std::os::windows::fs::OpenOptionsExt;
        for stored in [StoredFiles::ToDesktop, StoredFiles::ToRecycleBin] {
            for suppressed in [false, true] {
                let (scratch, mut app, id, paths) = stored_pair("partial");
                let desktop = scratch.0.join("Desktop");
                let bin = app.storage.root().join(".test-recycle");
                std::fs::create_dir(&bin).unwrap();
                for title in ["First", "Second"] {
                    app.record_effects(
                        title,
                        Command::RenameSpace {
                            id,
                            title: title.into(),
                        },
                        app.space_center(id),
                        vec![],
                    );
                }
                assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
                let before = app.config.desktop.clone();
                app.undo.set_suppressed(suppressed);
                let held = std::fs::OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(&paths[1])
                    .unwrap();
                let message = app
                    .delete_space_with(id, stored, Some(&desktop), |batch| {
                        std::fs::rename(&batch[0], bin.join("first.lnk")).unwrap();
                    })
                    .unwrap_err();
                drop(held);
                app.undo.set_suppressed(false);
                assert!(message.contains("second.lnk"));
                assert!(!message.contains("first.lnk"));
                assert_eq!(
                    std::fs::read_to_string(&paths[0]).unwrap(),
                    "storage/first.lnk"
                );
                assert!(paths[1].exists());
                assert!(!desktop.join("first (2).lnk").exists());
                assert_eq!(app.config.desktop, before);
                assert!(!app.undo.is_recording());
                assert_eq!(app.undo.undo_label(), Some("First"));
                assert_eq!(app.undo.redo_label(), Some("Second"));
                assert!(matches!(app.apply_redo(), StepOutcome::Applied { .. }));
                assert_eq!(app.config.desktop.space(id).unwrap().title(), "Second");
                assert!(matches!(app.apply_undo(), StepOutcome::Applied { .. }));
                assert_eq!(app.config.desktop, before);
            }
        }
    }

    #[test]
    fn rollback_skips_an_occupied_name_but_restores_other_files_and_reloads() {
        for stored in [StoredFiles::ToDesktop, StoredFiles::ToRecycleBin] {
            let (scratch, mut app, id, paths) = stored_pair("occupied");
            let desktop = scratch.0.join("Desktop");
            let bin = app.storage.root().join(".test-recycle");
            std::fs::create_dir(&bin).unwrap();
            let third = app.storage.root().join("third.lnk");
            std::fs::write(&third, "third").unwrap();
            crate::fixtures::add_item(&mut app.config.desktop, id, &third.to_string_lossy());
            use std::os::windows::fs::OpenOptionsExt;
            let held = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&third)
                .unwrap();
            let steps = app.release_files(id, stored, Some(&desktop), |batch| {
                for path in &batch[..2] {
                    std::fs::rename(path, bin.join(path.file_name().unwrap())).unwrap();
                }
            });
            drop(held);
            assert_eq!(steps.completed.len(), 2);
            std::fs::write(&paths[1], "replacement").unwrap();
            let message = app.finish_deletion(id, steps, None).unwrap_err();
            assert!(message.contains(&*paths[1].to_string_lossy()));
            assert!(!message.contains("first.lnk"));
            assert_eq!(std::fs::read_to_string(&paths[1]).unwrap(), "replacement");
            let out_of_place = match stored {
                StoredFiles::ToDesktop => desktop.join("second.lnk"),
                StoredFiles::ToRecycleBin => bin.join("second.lnk"),
            };
            assert_eq!(
                std::fs::read_to_string(out_of_place).unwrap(),
                "storage/second.lnk"
            );
            assert!(paths[0].exists() && third.exists());
            assert_eq!(app.undo.undo_label(), None);
            assert_eq!(app.undo.redo_label(), None);
            app.store.save(&app.config).unwrap();
            let reloaded = app.store.load().unwrap();
            let items = reloaded.desktop.space(id).unwrap().items();
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].path, paths[0]);
            assert_eq!(items[1].path, third);
        }
    }

    #[test]
    fn a_disconnected_store_keeps_its_space_without_attempting_a_recycle() {
        let Some(root) = ('D'..='Z')
            .map(|letter| PathBuf::from(format!(r"{letter}:\")))
            .find(|root| !root.exists())
        else {
            return;
        };
        let store = deskspace_config::ConfigStore::with_path(root.join("scratch.toml"));
        let mut app = App::new(deskspace_config::Config::new(), store, false);
        let id = crate::fixtures::create_space(
            &mut app.config.desktop,
            "Work",
            deskspace_core::Rect::new(0, 0, 300, 200),
        );
        let path = app.storage.root().join("offline.lnk");
        crate::fixtures::add_item(&mut app.config.desktop, id, &path.to_string_lossy());
        for stored in [StoredFiles::ToDesktop, StoredFiles::ToRecycleBin] {
            let message = app
                .delete_space_with(id, stored, None, |_| panic!("offline"))
                .unwrap_err();
            assert!(message.contains("offline.lnk"));
            assert_eq!(app.config.desktop.space(id).unwrap().items()[0].path, path);
            assert_eq!(app.undo.undo_label(), None);
        }
    }

    #[test]
    fn each_delete_space_answer_sends_the_stored_files_where_it_says() {
        assert_eq!(
            STORED_FILES_CHOICES[0].1,
            Some(StoredFiles::ToDesktop),
            "the default, so Enter keeps them on the desktop"
        );
        assert_eq!(stored_files_for(Some(0)), Some(StoredFiles::ToDesktop));
        assert_eq!(stored_files_for(Some(1)), Some(StoredFiles::ToRecycleBin));
        assert_eq!(
            stored_files_for(Some(2)),
            None,
            "Cancel, and Esc's IDCANCEL"
        );
        assert_eq!(stored_files_for(Some(3)), None);
        assert_eq!(stored_files_for(None), None, "a closed dialog");
    }

    #[test]
    fn deleting_an_item_says_where_its_file_goes() {
        let stored = delete_item_question("Notes", true);
        assert!(stored.starts_with("Delete \u{201C}Notes\u{201D}?"));
        assert!(stored.contains("Recycle Bin"));
        let in_place = delete_item_question("Notes", false);
        assert!(in_place.contains("stays where it is"));
        assert!(!in_place.contains("Recycle Bin"));
    }

    #[test]
    fn a_lens_item_and_a_stored_file_are_recycled_but_an_item_in_place_is_not() {
        let root = std::env::temp_dir().join("deskspace-recycles-test-storage");
        let store = ItemStore::new(&root);
        let mut desktop = deskspace_core::Desktop::default();
        let bounds = deskspace_core::Rect::new(0, 0, 300, 200);
        let normal = crate::fixtures::create_space(&mut desktop, "S", bounds);
        let lens = crate::fixtures::create_lens(&mut desktop, "L", bounds, "C:/elsewhere");
        let stored = root.join("a.txt");
        let in_place = Path::new("C:/elsewhere/b.txt");
        let normal = desktop.space(normal).unwrap();
        let lens = desktop.space(lens).unwrap();
        assert!(recycles_on_delete(normal, &store, &stored));
        assert!(!recycles_on_delete(normal, &store, in_place));
        assert!(recycles_on_delete(lens, &store, in_place));
    }

    #[test]
    fn a_lens_on_the_store_has_no_stored_paths() {
        let root = std::env::temp_dir().join(format!(
            "deskspace-lens-stored-paths-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("a.txt");
        std::fs::write(&file, "x").unwrap();
        let mut desktop = deskspace_core::Desktop::default();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "L",
            deskspace_core::Rect::new(0, 0, 300, 200),
            &root.to_string_lossy(),
        );
        crate::fixtures::sync_lens(
            &mut desktop,
            lens,
            vec![deskspace_core::source::FolderEntry {
                path: file,
                label: String::new(),
                kind: deskspace_core::item::ItemKind::Other,
                size: None,
                modified: None,
                created: None,
                hidden: false,
                cloud_status: Default::default(),
            }],
        );
        let space = desktop.space(lens).unwrap();
        assert_eq!(space.items().len(), 1);
        let paths = stored_paths(space, &ItemStore::new(&root));
        let _ = std::fs::remove_dir_all(&root);
        assert!(paths.is_empty());
    }

    #[test]
    fn stored_paths_lists_stored_files_and_skips_items_in_place() {
        let root = std::env::temp_dir().join(format!(
            "deskspace-stored-paths-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let stored = root.join("dropped.txt");
        std::fs::write(&stored, "x").unwrap();
        let in_place = std::env::current_exe().unwrap();
        let mut desktop = deskspace_core::Desktop::default();
        let space = crate::fixtures::create_space(
            &mut desktop,
            "S",
            deskspace_core::Rect::new(0, 0, 300, 200),
        );
        crate::fixtures::add_item(&mut desktop, space, &stored.to_string_lossy());
        crate::fixtures::add_item(&mut desktop, space, &in_place.to_string_lossy());
        crate::fixtures::add_item(
            &mut desktop,
            space,
            &root.join("gone.txt").to_string_lossy(),
        );
        let paths = stored_paths(desktop.space(space).unwrap(), &ItemStore::new(&root));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(paths, vec![stored]);
    }

    #[test]
    fn deleting_a_tab_reports_its_group_peers_and_updates_survivors() {
        let store = deskspace_config::ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(deskspace_config::Config::new(), store, false);
        let a = crate::fixtures::create_space(
            &mut app.config.desktop,
            "A",
            deskspace_core::Rect::new(0, 0, 300, 200),
        );
        let b = crate::fixtures::create_space(
            &mut app.config.desktop,
            "B",
            deskspace_core::Rect::new(400, 0, 300, 200),
        );
        let c = crate::fixtures::create_space(
            &mut app.config.desktop,
            "C",
            deskspace_core::Rect::new(800, 0, 300, 200),
        );
        crate::fixtures::apply(
            &mut app.config.desktop,
            Command::MergeSpaces {
                source: b,
                target: a,
                index: 1,
            },
        );
        crate::fixtures::apply(
            &mut app.config.desktop,
            Command::MergeSpaces {
                source: c,
                target: a,
                index: 2,
            },
        );
        assert_eq!(app.tab_group_peers(c), vec![a, b]);
        app.delete_space_with(c, StoredFiles::ToDesktop, None, |_| {})
            .unwrap();
        let group = app.config.desktop.space(a).unwrap().tab().unwrap().group;
        assert_eq!(app.config.desktop.tab_members(group), vec![a, b]);
        assert_eq!(app.config.desktop.active_tab(group), Some(b));

        // Deleting a hidden tab from a pair dissolves the remaining tab to lone.
        assert_eq!(app.tab_group_peers(a), vec![b]);
        app.delete_space_with(a, StoredFiles::ToDesktop, None, |_| {})
            .unwrap();
        assert_eq!(app.config.desktop.space(b).unwrap().tab(), None);
    }
}
