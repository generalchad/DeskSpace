//! `App` clipboard: cut, copy, and paste through the shell.

use std::collections::HashSet;
use std::path::PathBuf;

use deskspace_core::{Desktop, ItemId, SpaceId};
use deskspace_platform::{ClipboardFiles, DropAction, Ui};

use super::undo::paste_items_label;
use super::{App, Surface};

impl App {
    /// Puts the selected items on the shell clipboard, cut (to be moved on
    /// paste) or copied. Cut items are drawn ghosted until the paste.
    pub(super) fn copy_selection(&mut self, ui: &mut Ui, cut: bool) {
        let active = self.active_items();
        let paths: Vec<PathBuf> = active
            .iter()
            .filter_map(|item| self.config.desktop.item(*item))
            .map(|item| item.path.clone())
            .filter(|path| path.exists())
            .collect();
        if paths.is_empty() {
            return;
        }
        if !ui.set_clipboard_files(&paths, cut) {
            return;
        }
        // Replacing the cut set un-ghosts the previous items, which may live in
        // other spaces, so repaint every space that showed one.
        let mut touched: HashSet<SpaceId> = self
            .selection
            .cut
            .iter()
            .filter_map(|item| self.config.desktop.space_containing(*item))
            .collect();
        self.selection.cut = if cut {
            active.iter().copied().collect()
        } else {
            HashSet::new()
        };
        touched.extend(
            self.selection
                .cut
                .iter()
                .filter_map(|item| self.config.desktop.space_containing(*item)),
        );
        if let Some(Surface::Space(space)) = self.selection.surface {
            touched.insert(space);
        }
        for id in touched {
            self.refresh_space(ui, id);
        }
        if self.selection.surface == Some(Surface::Desktop) {
            self.refresh_desktop_layer(ui);
        }
    }

    /// Clears cut ghosting when the clipboard no longer holds the cut, for
    /// example after another app (or the desktop) copies, cuts, or pastes it.
    /// A paste elsewhere has moved the files, so any item whose file is gone is
    /// dropped. A failed clipboard read keeps the ghost rather than clearing it
    /// wrongly, since another process can hold the clipboard for a moment.
    pub(super) fn sync_cut_with_clipboard(&mut self, ui: &mut Ui) {
        if self.selection.cut.is_empty() {
            return;
        }
        let cut_paths: Vec<PathBuf> = self
            .selection
            .cut
            .iter()
            .filter_map(|item| self.config.desktop.item(*item))
            .map(|item| item.path.clone())
            .collect();
        let Some(clipboard) = ui.clipboard_files() else {
            return;
        };
        if cut_matches_clipboard(&clipboard, &cut_paths) {
            return;
        }
        let touched: HashSet<SpaceId> = self
            .selection
            .cut
            .iter()
            .filter_map(|item| self.config.desktop.space_containing(*item))
            .collect();
        self.selection.cut.clear();
        for id in touched {
            self.prune_missing(ui, id);
            self.refresh_space(ui, id);
        }
        // A cut loose item drawn ghosted on the layer needs its ghost cleared.
        if self.layer_active() {
            self.refresh_desktop_layer(ui);
        }
    }

    /// Un-ghosts every cut item, including any not part of a paste, and
    /// returns the spaces that showed them so the caller can repaint them.
    fn release_cut(&mut self) -> HashSet<SpaceId> {
        std::mem::take(&mut self.selection.cut)
            .into_iter()
            .filter_map(|item| self.config.desktop.space_containing(item))
            .collect()
    }

    /// Adds the clipboard's files to the current space through the drop path
    /// (`App::add_to_space`), as one "Paste" undo entry, and selects them. On
    /// a normal space every original stays: each file gets a shortcut, and a
    /// cut moves only items already in a space to this one. On a lens the
    /// files go into its folder instead, moved or copied as a drop does
    /// (`drop_into_lens`).
    pub(super) fn paste_clipboard(&mut self, ui: &mut Ui) {
        // Pasting lands in a space, never on the loose desktop layer.
        let Some(Surface::Space(target)) = self.selection.surface else {
            return;
        };
        let Some(clipboard) = ui.clipboard_files() else {
            return;
        };
        if clipboard.paths.is_empty() {
            return;
        }
        if let Some(folder) = self.lens_folder(target) {
            let action = if clipboard.cut {
                DropAction::Move
            } else {
                DropAction::Copy
            };
            self.drop_into_lens(ui, folder, clipboard.paths, action);
            if clipboard.cut {
                ui.clear_clipboard();
                let ghosted = self.release_cut();
                for id in ghosted {
                    self.refresh_space(ui, id);
                }
            }
            return;
        }
        // A normal space holds shortcuts (ROADMAP D3), so a paste moves no
        // file: a cut moves only the items DeskSpace lists between spaces, and
        // a copy links to every file, a listed one too.
        let action = if clipboard.cut {
            DropAction::KeepInPlace
        } else {
            DropAction::Copy
        };
        let at = self.space_center(target);
        let before = item_ids(&self.config.desktop, target);
        self.undo.begin(paste_items_label(clipboard.paths.len()));
        let mut touched = self.add_to_space(target, at, clipboard.paths, action);
        // Select what was pasted, as Explorer does.
        let pasted: Vec<ItemId> = item_ids(&self.config.desktop, target)
            .into_iter()
            .filter(|item| !before.contains(item))
            .collect();
        if !pasted.is_empty() {
            self.undo.set_label(paste_items_label(pasted.len()));
            self.selection.select_items(Surface::Space(target), pasted);
        }
        self.undo.finish(&self.config.desktop);

        if clipboard.cut {
            touched.extend(self.release_cut());
            ui.clear_clipboard();
        }
        for id in &touched {
            self.refresh_space(ui, *id);
        }
        self.refresh_tray(ui);
        self.save(ui);
    }
}

/// Whether `clipboard` is the cut DeskSpace put there: the same paths in any
/// order, still marked as a cut.
fn cut_matches_clipboard(clipboard: &ClipboardFiles, cut: &[PathBuf]) -> bool {
    clipboard.cut
        && clipboard.paths.len() == cut.len()
        && cut.iter().all(|path| {
            clipboard
                .paths
                .iter()
                .any(|clip| crate::storage::same_path(clip, path))
        })
}

/// The items `space` lists, in order; none when it is gone.
fn item_ids(desktop: &Desktop, space: SpaceId) -> Vec<ItemId> {
    desktop
        .space(space)
        .map(|space| space.items().iter().map(|item| item.id).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_matches_only_the_same_cut_files() {
        let cut = vec![PathBuf::from("C:/A/B.txt")];
        let matching = ClipboardFiles {
            paths: vec![PathBuf::from("c:/a/b.TXT")],
            cut: true,
        };
        assert!(cut_matches_clipboard(&matching, &cut));
        assert!(!cut_matches_clipboard(
            &ClipboardFiles {
                cut: false,
                ..matching.clone()
            },
            &cut
        ));
        assert!(!cut_matches_clipboard(
            &ClipboardFiles {
                paths: vec![PathBuf::from("C:/A/other.txt")],
                cut: true,
            },
            &cut
        ));
    }
}
