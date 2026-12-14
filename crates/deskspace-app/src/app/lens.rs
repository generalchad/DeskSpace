//! `App` lens behavior: keeping folder watches in line with the model,
//! turning a watched folder's listing into the lens's items (M4 phase 2), and
//! browsing into subfolders.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use deskspace_core::{
    Column, Command, Item, ItemId, ItemKind, LensBuilder, LensList, MODIFIED_WINDOW_STEP_SECS,
    Space, SpaceId, UnavailableReason, lens_title,
};
use deskspace_platform::{FolderListing, Ui, WatchKey, desktop_directory, is_inside};

use super::update::now_unix;
use super::{App, Surface, Timer};
use crate::scene::subfolder_path;

/// How long a space's notice bar shows.
const NOTICE_MS: u32 = 3_000;

/// How long after a "Modified" window's step begins the lenses are built
/// again, so the clock has surely passed it when the timer fires.
const WINDOW_TIMER_SLACK_MS: u64 = 1_000;

/// The first line of the notice a lens shows after following its folder;
/// the new path follows on the second.
const FOLDER_MOVED_NOTICE: &str = "Folder moved:";

/// Below this many items, freeing a list costs less than starting a thread.
const FREE_OFF_THREAD_FROM: usize = 1_000;

/// What lens `follow_moved_folder` decided about a moved folder.
#[derive(Debug)]
enum Moved {
    /// The lens now shows the new path; run these effects.
    Followed(Vec<super::effect::Effect>),
    /// The space is gone, or the change did not apply.
    Ignored,
}

/// The subfolder a lens shows below its own folder, and the lens folder it
/// was browsed under. Once the lens's folder changes, `root` no longer
/// matches, so the browse is ignored and then dropped (D18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Browsed {
    root: PathBuf,
    sub: PathBuf,
}

impl App {
    /// The subfolder lens `id` shows, relative to its own folder: empty at
    /// its own folder, and for a normal space.
    pub(super) fn subfolder_of(&self, id: SpaceId) -> PathBuf {
        self.browsed_entry(id)
            .map(|browsed| browsed.sub.clone())
            .unwrap_or_default()
    }

    /// The browse record that still belongs to lens `id`, if any: a lens whose
    /// own folder changed no longer has one.
    fn browsed_entry(&self, id: SpaceId) -> Option<&Browsed> {
        let view = self
            .config
            .desktop
            .space(id)
            .and_then(|space| space.folder_view())?;
        self.browsed
            .get(&id)
            .filter(|browsed| browsed.root == view.path)
    }

    /// The lens's own folder while it shows a subfolder below it, so its watch
    /// holds the handle there and renaming the folder stays possible.
    pub(super) fn browsed_root(&self, id: SpaceId) -> Option<PathBuf> {
        self.browsed_entry(id).map(|browsed| browsed.root.clone())
    }

    /// The lens's own folder to show when `listing` says the subfolder it
    /// browsed into is gone, or `None` when the lens has none to leave. A
    /// store junction is refused instead, so the lens says it is unavailable
    /// rather than quietly going up a level.
    fn home_for_missing_subfolder(&self, id: SpaceId, listing: &FolderListing) -> Option<PathBuf> {
        match listing {
            FolderListing::Unavailable(_) => {
                self.browsed_entry(id).map(|browsed| browsed.root.clone())
            }
            _ => None,
        }
    }

    /// The folder lens `id` shows, or `None` for a normal space. Every file
    /// operation on a lens (drop, paste, New shortcut, Open folder) and its
    /// watch go here, so they act on the subfolder it is browsed into.
    pub(super) fn lens_folder(&self, id: SpaceId) -> Option<PathBuf> {
        let view = self.config.desktop.space(id)?.folder_view()?;
        Some(subfolder_path(&view.path, &self.subfolder_of(id)))
    }

    /// Shows `item` in place when it is a folder in a lens, and returns
    /// whether it did; anything else is for the caller to open as before.
    /// The lens's old items go at once, and the re-pointed watch lists the
    /// new folder.
    pub(super) fn browse_into_item(&mut self, ui: &mut Ui, item: ItemId) -> bool {
        let Some(id) = self.config.desktop.space_containing(item) else {
            return false;
        };
        let (Some(root), Some(shown)) = (
            self.config
                .desktop
                .space(id)
                .and_then(|space| space.folder_view())
                .map(|view| view.path.clone()),
            self.lens_folder(id),
        ) else {
            return false;
        };
        let Some(folder) = self
            .config
            .desktop
            .item(item)
            .and_then(|entry| browse_into(&root, &shown, entry))
        else {
            return false;
        };
        let Ok(sub) = folder.strip_prefix(&root).map(Path::to_path_buf) else {
            return false;
        };
        self.show_subfolder(ui, id, root, sub);
        true
    }

    /// Shows the parent of the subfolder lens `id` shows (D18), and returns
    /// whether there was one; at the lens's own folder it does nothing.
    pub(super) fn browse_up(&mut self, ui: &mut Ui, id: SpaceId) -> bool {
        let Some(root) = self
            .config
            .desktop
            .space(id)
            .and_then(|space| space.folder_view())
            .map(|view| view.path.clone())
        else {
            return false;
        };
        let Some(parent) = parent_subfolder(&self.subfolder_of(id)) else {
            return false;
        };
        self.show_subfolder(ui, id, root, parent);
        true
    }

    /// Whether lens `id` shows a folder inside a OneDrive root.
    pub(in crate::app) fn is_onedrive_lens(&self, id: SpaceId) -> bool {
        self.onedrive_lenses.contains(&id)
    }

    /// Updates OneDrive membership from a completed listing for `id` and adds
    /// the `Status` column once when a newly created lens turns out to live
    /// under OneDrive. Returns `(membership_changed, view_changed)`.
    fn apply_onedrive_listing_state(&mut self, id: SpaceId, in_onedrive: bool) -> (bool, bool) {
        let was_onedrive = self.onedrive_lenses.contains(&id);
        if in_onedrive {
            self.onedrive_lenses.insert(id);
        } else {
            self.onedrive_lenses.remove(&id);
        }
        let mut view_changed = false;
        if self.pending_new_lenses.remove(&id)
            && in_onedrive
            && let Some(space) = self.config.desktop.space(id)
        {
            let updated = space.view().with_column_after_name(Column::Status);
            if &updated != space.view()
                && self
                    .config
                    .desktop
                    .apply(
                        Command::SetSpaceView { id, view: updated },
                        deskspace_core::Rect::default(),
                    )
                    .is_applied()
            {
                self.undo.amend_after(&self.config.desktop, id);
                view_changed = true;
            }
        }
        (was_onedrive != in_onedrive, view_changed)
    }

    /// Whether lens `id` shows a subfolder, so there is somewhere to go back
    /// to.
    /// It runs after every event, so it borrows rather than copies the path.
    pub(super) fn is_browsed(&self, id: SpaceId) -> bool {
        self.browsed_entry(id).is_some()
    }

    /// Updates the session browse state for lens `id` (on `root`) to `sub`, or
    /// clears it when `sub` is empty, resetting selection items and scroll.
    pub(super) fn set_subfolder_state(&mut self, id: SpaceId, root: PathBuf, sub: PathBuf) {
        if sub.as_os_str().is_empty() {
            self.browsed.remove(&id);
        } else {
            self.browsed.insert(id, Browsed { root, sub });
        }
        // The lens stays the current space, so the keys keep reaching it, as
        // Explorer keeps focus in the folder it opens; `sync_lens` repaints.
        if self.selection.surface == Some(Surface::Space(id)) {
            self.selection.clear_items();
        }
        self.view_cache.set_scroll(id, 0);
        self.view_cache.set_scroll_x(id, 0);
        self.unavailable_lenses.remove(&id);
    }

    /// Points lens `id` (on `root`) at `sub` below its own folder, or at its
    /// own folder when `sub` is empty. The old items go at once, and the
    /// re-pointed watch lists the new folder.
    pub(super) fn show_subfolder(&mut self, ui: &mut Ui, id: SpaceId, root: PathBuf, sub: PathBuf) {
        self.set_subfolder_state(id, root, sub);
        self.sync_lens(ui, id, Vec::new());
        self.sync_watches(ui);
    }

    /// Returns lens `id` to its own folder.
    pub(super) fn forget_browse(&mut self, id: SpaceId) {
        self.browsed.remove(&id);
    }

    /// Brings the folder watches in line with the model: the Desktop folder
    /// while the layer is drawn, and the folder every lens shows.
    pub(super) fn sync_watches(&mut self, ui: &mut Ui) {
        // A lens whose folder changed (Change folder…, its undo) or that was
        // deleted forgets the subfolder it showed.
        let spaces = &self.config.desktop;
        self.browsed.retain(|id, browsed| {
            spaces
                .space(*id)
                .and_then(|space| space.folder_view())
                .is_some_and(|view| view.path == browsed.root)
        });
        self.listed
            .retain(|id, _| spaces.space(*id).is_some_and(Space::is_lens));
        self.onedrive_lenses
            .retain(|id| spaces.space(*id).is_some_and(Space::is_lens));
        self.pending_new_lenses
            .retain(|id| spaces.space(*id).is_some_and(Space::is_lens));
        let desktop = if self.layer_active() {
            match desktop_directory() {
                Ok(directory) => Some(directory),
                Err(error) => {
                    tracing::warn!(%error, "could not resolve the Desktop folder to watch");
                    None
                }
            }
        } else {
            None
        };
        let wanted = self.desired_watches(desktop);
        for key in ui.watched_folders() {
            if !wanted.contains_key(&key) {
                ui.unwatch_folder(key);
            }
        }
        let now = now_unix();
        self.arm_window_timer(ui, now);
        // The worker refuses a folder that resolves to the store, off this
        // thread: resolving a path can block on an unreachable share.
        for (key, path) in wanted {
            if ui.is_watching_folder(key, &path) {
                if let WatchKey::Space(id) = key
                    && let Some(rules) = self
                        .config
                        .desktop
                        .space(id)
                        .and_then(|space| space.lens_rules(now))
                {
                    ui.set_lens_rules(key, rules);
                }
                continue;
            }
            let root = match key {
                WatchKey::Desktop => None,
                WatchKey::Space(id) => self.browsed_root(id),
            };
            let builder = match key {
                WatchKey::Desktop => None,
                WatchKey::Space(id) => self.new_lens_builder(id),
            };
            ui.watch_folder(
                key,
                &path,
                self.storage.final_root(),
                root.as_deref(),
                builder,
            );
        }
    }

    /// What a new watch on lens `id` builds its lists with: the lens's rules,
    /// ids reserved for it, and the ids of what the lens holds now, such as
    /// items an undo brought back.
    fn new_lens_builder(&mut self, id: SpaceId) -> Option<LensBuilder> {
        let ids = self.config.desktop.reserve_item_ids();
        let space = self.config.desktop.space(id)?;
        Some(LensBuilder::new(
            space.lens_rules(now_unix())?,
            ids,
            space.items(),
        ))
    }

    /// Keeps the "Modified" windows moving while any lens has one: the timer
    /// fires just after the next step begins, and its `sync_watches` sends
    /// each lens's moved cutoff, so an entry ages out though its folder never
    /// changes. A time change or a wake from sleep shows up at the next
    /// `sync_watches`, which every model change runs.
    fn arm_window_timer(&self, ui: &mut Ui, now: u64) {
        let any_window = self.config.desktop.spaces().iter().any(|space| {
            space
                .folder_view()
                .is_some_and(|view| view.modified_within_days > 0)
        });
        if any_window {
            Self::set_timer(ui, Timer::LensWindow, window_timer_ms(now));
        } else {
            Self::clear_timer(ui, Timer::LensWindow);
        }
    }

    /// The watches the model wants. Pure: the caller passes the Desktop folder
    /// it resolved, so the set is tested without the shell.
    pub(super) fn desired_watches(&self, desktop: Option<PathBuf>) -> HashMap<WatchKey, PathBuf> {
        let mut wanted = HashMap::new();
        if let Some(directory) = desktop.filter(|_| self.layer_active()) {
            wanted.insert(WatchKey::Desktop, directory);
        }
        for space in self.config.desktop.spaces() {
            if let Some(folder) = self.lens_folder(space.id) {
                wanted.insert(WatchKey::Space(space.id), folder);
            }
        }
        wanted
    }

    /// Reconciles the desktop layer after the Desktop folder changed. The
    /// layer re-reads the shell, not the listing, so a listing from another
    /// folder is not stale data: it means the Desktop moved (OneDrive backup,
    /// the Location tab), and the watch follows it before the layer re-reads.
    pub(super) fn on_desktop_listing(&mut self, ui: &mut Ui, folder: &Path) {
        if let Ok(directory) = desktop_directory()
            && !listing_is_current(folder, &directory)
        {
            tracing::debug!(
                listed = %folder.display(),
                desktop = %directory.display(),
                "the Desktop folder moved; watching the new one"
            );
            self.sync_watches(ui);
        }
        self.resync_desktop_layer(ui);
    }

    /// Applies a listing the watch worker posted for lens `id` from `folder`.
    pub(super) fn on_lens_listing(
        &mut self,
        ui: &mut Ui,
        id: SpaceId,
        folder: &Path,
        listing: FolderListing,
    ) {
        if !self.lens_shows(id, folder) {
            tracing::debug!(
                space = %id,
                listed = %folder.display(),
                "dropped a listing for a folder the lens no longer shows"
            );
            free_off_thread(items_of(listing));
            return;
        }
        if let FolderListing::Moved { to } = listing {
            self.on_lens_moved(ui, id, &to);
            return;
        }
        if let Some(root) = self.home_for_missing_subfolder(id, &listing) {
            // A renamed or deleted subfolder leaves the browse behind, but the
            // lens's own folder is still there to show.
            tracing::info!(space = %id, "the subfolder a lens showed is gone; returning to its own folder");
            self.listed.remove(&id);
            self.show_subfolder(ui, id, root, PathBuf::new());
            return;
        }
        if let FolderListing::Listed(list) = &listing
            && !self.list_is_current(id, list)
        {
            // The worker builds again for the current rules. Telling it here
            // too means no change of rules can leave a lens waiting for good.
            tracing::debug!(space = %id, "dropped a list built under older rules");
            free_off_thread(items_of(listing));
            self.sync_watches(ui);
            return;
        }
        let mut onedrive_changed = false;
        let mut view_changed = false;
        match &listing {
            FolderListing::Listed(list) => {
                self.listed
                    .insert(id, (folder.to_path_buf(), list.listed_any));
                (onedrive_changed, view_changed) =
                    self.apply_onedrive_listing_state(id, list.in_onedrive);
            }
            FolderListing::Unavailable(_)
            | FolderListing::Refused
            | FolderListing::Moved { .. } => {
                self.listed.remove(&id);
            }
        }
        let was_unavailable = self.unavailable_lenses.get(&id).copied();
        let items = self.take_listing(id, listing);
        self.sync_lens(ui, id, items);
        if view_changed {
            self.resnapshot_settings(ui, id);
            self.schedule_save(ui);
        }
        if onedrive_changed || self.unavailable_lenses.get(&id).copied() != was_unavailable {
            self.refresh_settings(ui);
        }
    }

    /// Whether `list` was built under the rules lens `id` has now.
    fn list_is_current(&self, id: SpaceId, list: &LensList) -> bool {
        self.config
            .desktop
            .space(id)
            .and_then(|space| space.lens_rules(now_unix()))
            .is_some_and(|rules| rules == list.rules)
    }

    /// The lens item whose model path is exactly `path`, with its space, id,
    /// and modified time. Only a lens's items: undo stores a normal space's, so
    /// restoring one already re-points it. The exact `==` keeps this cheap on a
    /// big lens, and the caller passes the path a rename wrote.
    pub(super) fn lens_item_at(&self, path: &Path) -> Option<(SpaceId, ItemId, Option<u64>)> {
        self.config
            .desktop
            .spaces()
            .iter()
            .filter(|space| space.is_lens())
            .find_map(|space| {
                space
                    .items()
                    .iter()
                    .find(|item| item.path == path)
                    .map(|item| (space.id, item.id, item.modified))
            })
    }

    /// Tells lens `id`'s worker where an item the model re-pointed now is, so
    /// the next listing keeps its id. A rename's new path is otherwise unknown
    /// to the worker, and a normal space has no worker to tell.
    pub(super) fn note_renamed_lens_item(&self, ui: &mut Ui, item: ItemId) {
        let desktop = &self.config.desktop;
        let Some(id) = desktop.space_containing(item) else {
            return;
        };
        if desktop.space(id).is_some_and(Space::is_lens)
            && let Some(entry) = desktop.item(item)
        {
            ui.note_lens_item(
                WatchKey::Space(id),
                entry.path.clone(),
                item,
                entry.modified,
            );
        }
    }

    /// Acts on the folder lens `id` shows having moved to `to` (ROADMAP D19).
    fn on_lens_moved(&mut self, ui: &mut Ui, id: SpaceId, to: &Path) {
        match self.follow_moved_folder(id, to) {
            Moved::Followed(effects) => {
                self.run(ui, effects);
                self.sync_watches(ui);
                self.resnapshot_settings(ui, id);
                Self::set_timer(ui, Timer::Notice, NOTICE_MS);
                self.refresh_space(ui, id);
            }
            Moved::Ignored => {}
        }
    }

    /// The model half of `on_lens_moved`, without a `Ui`. A lens follows its
    /// own folder as one "Change folder" undo entry and says where it went on
    /// its notice bar. A browsed lens watches that same folder, so it follows
    /// the move too and `sync_watches` drops the subfolder it showed.
    fn follow_moved_folder(&mut self, id: SpaceId, to: &Path) -> Moved {
        let Some((view, current)) = self.config.desktop.space(id).and_then(|space| {
            space
                .folder_view()
                .cloned()
                .map(|view| (view, space.title().to_owned()))
        }) else {
            return Moved::Ignored;
        };
        let mut next = view;
        next.path = to.to_path_buf();
        let title = lens_title(&next, &current, &self.profile);
        let at = self.space_center(id);
        let (applied, effects) = self.set_lens_folder(id, next.path, title, at);
        if !applied {
            return Moved::Ignored;
        }
        tracing::info!(space = %id, to = %to.display(), "a lens followed its moved folder");
        self.unavailable_lenses.remove(&id);
        self.notices
            .insert(id, format!("{FOLDER_MOVED_NOTICE}\n{}", to.display()));
        Moved::Followed(effects)
    }

    /// Clears every space's notice bar once `Timer::Notice` fires.
    pub(super) fn clear_notices(&mut self, ui: &mut Ui) {
        Self::clear_timer(ui, Timer::Notice);
        for id in std::mem::take(&mut self.notices).into_keys() {
            self.refresh_space(ui, id);
        }
    }

    /// Whether lens `id`'s filters leave none of its listing's entries, so
    /// its placeholder says so instead of looking broken.
    pub(super) fn filtered_out(&self, id: SpaceId) -> bool {
        let Some(space) = self.config.desktop.space(id) else {
            return false;
        };
        let filtered = space.folder_view().is_some_and(|view| {
            !view.include.is_empty() || !view.exclude.is_empty() || view.modified_within_days > 0
        });
        filtered
            && space.items().is_empty()
            && self
                .listed
                .get(&id)
                .is_some_and(|(folder, listed_any)| *listed_any && self.lens_shows(id, folder))
    }

    /// Notes what `listing` says about lens `id` (whether its folder is
    /// available, and which icons went stale) and returns the items the lens
    /// holds now.
    fn take_listing(&mut self, id: SpaceId, listing: FolderListing) -> Vec<Item> {
        match listing {
            FolderListing::Listed(list) => {
                // The icon cache keeps an icon until it is told to drop it, so
                // a file rewritten in place would keep its old icon.
                for path in &list.rewritten {
                    self.icons.invalidate(path);
                }
                self.unavailable_lenses.remove(&id);
                list.items
            }
            // A move the lens follows never reaches here (`on_lens_listing`).
            FolderListing::Unavailable(reason) => {
                self.unavailable_lenses.insert(id, reason);
                tracing::debug!(
                    space = %id,
                    ?reason,
                    unavailable = self.unavailable_lenses.len(),
                    "lens folder is unavailable"
                );
                Vec::new()
            }
            FolderListing::Moved { .. } => {
                self.unavailable_lenses.insert(id, UnavailableReason::Other);
                tracing::debug!(
                    space = %id,
                    unavailable = self.unavailable_lenses.len(),
                    "lens folder moved without following"
                );
                Vec::new()
            }
            FolderListing::Refused => {
                self.unavailable_lenses.insert(id, UnavailableReason::Other);
                // The worker warns with the folder and where it leads.
                tracing::debug!(space = %id, "lens folder is DeskSpace's storage; not watching it");
                Vec::new()
            }
        }
    }

    /// Whether lens `id` shows `folder` now. A listing can wait in the event
    /// queue while Change folder… or a browse moves the lens, so one for its
    /// earlier folder is dropped.
    fn lens_shows(&self, id: SpaceId, folder: &Path) -> bool {
        self.lens_folder(id)
            .is_some_and(|shown| listing_is_current(folder, &shown))
    }

    /// Swaps in lens `id`'s finished list and repaints it. The items are not
    /// persisted, so this needs no save.
    fn sync_lens(&mut self, ui: &mut Ui, id: SpaceId, items: Vec<Item>) {
        let Some(at) = self
            .config
            .desktop
            .space(id)
            .map(|space| space.rect().origin())
        else {
            return;
        };
        if self
            .dispatch(Command::SyncLens { id, items }, at)
            .is_applied()
        {
            self.refresh_space(ui, id);
        }
    }
}

/// The items a dropped listing carries.
fn items_of(listing: FolderListing) -> Vec<Vec<Item>> {
    match listing {
        FolderListing::Listed(list) => vec![list.items],
        FolderListing::Unavailable(_) | FolderListing::Refused | FolderListing::Moved { .. } => {
            Vec::new()
        }
    }
}

/// Frees item lists without holding up the UI thread: freeing a 50,000-item
/// list takes several milliseconds of a frame's 8. A small list is not worth a
/// thread. If the thread cannot start, the lists are freed here.
pub(super) fn free_off_thread(lists: Vec<Vec<Item>>) {
    if lists.iter().map(Vec::len).sum::<usize>() < FREE_OFF_THREAD_FROM {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("deskspace-free-items".into())
        .spawn(move || drop(lists));
}

/// Whether a listing of `listed` is for `shown`, the folder a surface shows
/// now. Two folders are the same when each is inside the other, by the one
/// rule `is_inside` keeps for comparing paths.
fn listing_is_current(listed: &Path, shown: &Path) -> bool {
    is_inside(listed, shown) && is_inside(shown, listed)
}

/// The parent of `sub`, a lens's subfolder relative to its own folder: empty
/// for the lens's own folder, and `None` when `sub` already is it, since a
/// lens never goes above its folder (D18).
fn parent_subfolder(sub: &Path) -> Option<PathBuf> {
    if sub.as_os_str().is_empty() {
        return None;
    }
    Some(sub.parent().map(Path::to_path_buf).unwrap_or_default())
}

/// The folder to show when `entry` is opened in a lens on `root` that shows
/// `shown`: a folder the listing put there, never a shortcut (it can point
/// anywhere), and never outside `root` (D18). `None` means open it as
/// before.
fn browse_into(root: &Path, shown: &Path, entry: &Item) -> Option<PathBuf> {
    if entry.kind != ItemKind::Folder {
        return None;
    }
    // `file_name` is `None` for a path that ends in `..`.
    let name = entry.path.file_name()?;
    if !listing_is_current(entry.path.parent()?, shown) {
        return None;
    }
    let folder = shown.join(name);
    is_inside(&folder, root).then_some(folder)
}

/// Milliseconds from `now` (seconds since the Unix epoch) until just after
/// the next "Modified" window step begins.
fn window_timer_ms(now: u64) -> u32 {
    let left = MODIFIED_WINDOW_STEP_SECS - now % MODIFIED_WINDOW_STEP_SECS;
    u32::try_from(left * 1_000 + WINDOW_TIMER_SLACK_MS).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    use deskspace_config::{Config, ConfigStore};
    use deskspace_core::Rect;
    use deskspace_core::source::FolderEntry;

    use crate::app::LayerState;
    use crate::fixtures;

    fn app() -> App {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        App::new(Config::new(), store, false)
    }

    #[test]
    fn the_default_desktop_watch_stops_when_takeover_is_disabled() {
        let mut app = app();
        let desktop = PathBuf::from("C:/Users/me/Desktop");
        assert_eq!(
            app.desired_watches(Some(desktop.clone()))
                .get(&WatchKey::Desktop),
            Some(&desktop)
        );
        app.config.window.take_over_desktop = false;
        assert!(app.desired_watches(Some(desktop)).is_empty());
    }

    #[test]
    fn lens_item_at_finds_a_lens_item_and_ignores_a_normal_space() {
        let mut app = app();
        let path = r"C:\Users\me\Downloads\report.txt";
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        fixtures::sync_lens(
            &mut app.config.desktop,
            lens,
            vec![FolderEntry {
                path: path.into(),
                label: "report".into(),
                kind: ItemKind::File,
                size: Some(4),
                modified: Some(9),
                created: Some(5),
                hidden: false,
                cloud_status: Default::default(),
            }],
        );
        let item = app.config.desktop.space(lens).unwrap().items()[0].id;

        // A normal space listing the same path does not win.
        let normal = fixtures::create_space(
            &mut app.config.desktop,
            "Normal",
            Rect::new(300, 0, 240, 120),
        );
        fixtures::add_item(&mut app.config.desktop, normal, path);
        assert_eq!(
            app.lens_item_at(Path::new(path)),
            Some((lens, item, Some(9)))
        );

        let only_normal = r"C:\Users\me\Documents\only.txt";
        fixtures::add_item(&mut app.config.desktop, normal, only_normal);
        assert_eq!(app.lens_item_at(Path::new(only_normal)), None);
    }

    fn entry(path: &str, kind: ItemKind) -> Item {
        let mut item = Item::new(ItemId(1), path, deskspace_core::item::ItemFacts::default());
        item.kind = kind;
        item
    }

    #[test]
    fn a_list_built_under_older_rules_is_not_current() {
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        let rules = app
            .config
            .desktop
            .space(lens)
            .and_then(|space| space.lens_rules(now_unix()))
            .unwrap();
        let list = LensList {
            rules,
            ..LensList::default()
        };
        assert!(app.list_is_current(lens, &list));
        let mut view = app
            .config
            .desktop
            .space(lens)
            .unwrap()
            .folder_view()
            .unwrap()
            .clone();
        view.include = vec!["*.pdf".into()];
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetLensView { id: lens, view },
        );
        assert!(!app.list_is_current(lens, &list));
    }

    #[test]
    fn only_a_folder_listed_in_the_folder_shown_is_browsed_into() {
        let root = Path::new(r"C:\Users\me\Downloads");
        let browse = |shown: &Path, path: &str, kind| browse_into(root, shown, &entry(path, kind));
        assert_eq!(
            browse(root, r"C:\Users\me\Downloads\Photos", ItemKind::Folder),
            Some(root.join("Photos"))
        );
        assert_eq!(
            browse(root, r"C:\Users\me\Downloads\notes.txt", ItemKind::File),
            None,
            "a file"
        );
        assert_eq!(
            browse(
                root,
                r"C:\Users\me\Downloads\Elsewhere.lnk",
                ItemKind::Shortcut
            ),
            None,
            "a shortcut can point anywhere"
        );
        assert_eq!(
            browse(root, r"C:\Users\me\Downloads\..", ItemKind::Folder),
            None,
            "the parent"
        );
        assert_eq!(
            browse(root, r"C:\Users\me\Downloads\a..b", ItemKind::Folder),
            Some(root.join("a..b")),
            "a name with two dots in it"
        );
        assert_eq!(
            browse(root, r"c:\users\ME\downloads\Photos", ItemKind::Folder),
            Some(root.join("Photos")),
            "another case keeps the lens's own spelling"
        );
        assert_eq!(
            browse(root, r"C:\Users\me\Documents\Photos", ItemKind::Folder),
            None,
            "a folder the lens does not show"
        );
        let photos = root.join("Photos");
        assert_eq!(
            browse(
                &photos,
                r"C:\Users\me\Downloads\Photos\2026",
                ItemKind::Folder
            ),
            Some(photos.join("2026")),
            "a second level"
        );
    }

    #[test]
    fn a_browsed_lens_watches_and_takes_listings_for_its_subfolder() {
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        let root = PathBuf::from(r"C:\Users\me\Downloads");
        let shown = root.join(r"Photos\2026");
        app.browsed.insert(
            lens,
            Browsed {
                root: root.clone(),
                sub: PathBuf::from(r"Photos\2026"),
            },
        );
        assert_eq!(app.lens_folder(lens), Some(shown.clone()));
        assert_eq!(
            app.desired_watches(None).get(&WatchKey::Space(lens)),
            Some(&shown)
        );
        assert!(app.lens_shows(lens, &shown));
        assert!(
            !app.lens_shows(lens, &root),
            "a listing of the lens's own folder is stale now"
        );
    }

    #[test]
    fn the_window_timer_fires_just_after_the_next_step() {
        let step = MODIFIED_WINDOW_STEP_SECS;
        let slack = u32::try_from(WINDOW_TIMER_SLACK_MS).unwrap();
        let step_ms = u32::try_from(step * 1_000).unwrap();
        assert_eq!(window_timer_ms(10 * step), step_ms + slack);
        assert_eq!(window_timer_ms(11 * step - 1), 1_000 + slack);
    }

    #[test]
    fn a_modified_window_that_leaves_no_entry_says_so() {
        let mut app = app();
        let folder = PathBuf::from(r"C:\Users\me\Downloads");
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        let mut view = app
            .config
            .desktop
            .space(lens)
            .unwrap()
            .folder_view()
            .unwrap()
            .clone();
        view.modified_within_days = 7;
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetLensView { id: lens, view },
        );
        let undated = FolderEntry {
            path: folder.join("notes.txt"),
            label: String::new(),
            kind: ItemKind::File,
            size: Some(1),
            modified: None,
            created: None,
            hidden: false,
            cloud_status: Default::default(),
        };
        fixtures::sync_lens(&mut app.config.desktop, lens, vec![undated]);
        app.listed.insert(lens, (folder, true));
        assert!(app.filtered_out(lens));
    }

    #[test]
    fn filters_that_leave_no_entry_are_told_apart_from_an_empty_folder() {
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        let folder = PathBuf::from(r"C:\Users\me\Downloads");
        let entry = FolderEntry {
            path: folder.join("notes.txt"),
            label: String::new(),
            kind: ItemKind::File,
            size: Some(1),
            modified: None,
            created: None,
            hidden: false,
            cloud_status: Default::default(),
        };
        // An empty folder, with no filter: nothing to say.
        app.listed.insert(lens, (folder.clone(), false));
        assert!(!app.filtered_out(lens));
        // A file the "Show only" list leaves out.
        app.listed.insert(lens, (folder.clone(), true));
        let mut view = app
            .config
            .desktop
            .space(lens)
            .unwrap()
            .folder_view()
            .unwrap()
            .clone();
        view.include = vec!["*.pdf".into()];
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetLensView { id: lens, view },
        );
        fixtures::sync_lens(&mut app.config.desktop, lens, vec![entry]);
        assert!(app.filtered_out(lens));
        // A listing of a folder the lens no longer shows proves nothing.
        app.listed
            .insert(lens, (PathBuf::from(r"C:\Elsewhere"), true));
        assert!(!app.filtered_out(lens));
    }

    #[test]
    fn back_goes_to_the_parent_and_never_above_the_lens() {
        assert_eq!(
            parent_subfolder(Path::new(r"Photos\2026")),
            Some(PathBuf::from("Photos"))
        );
        assert_eq!(
            parent_subfolder(Path::new("Photos")),
            Some(PathBuf::new()),
            "one level down goes back to the lens's own folder"
        );
        assert_eq!(parent_subfolder(Path::new("")), None, "nothing above it");
    }

    #[test]
    fn a_lens_follows_its_moved_folder_and_says_so() {
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Work",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Work",
        );
        app.unavailable_lenses
            .insert(lens, UnavailableReason::Missing);
        let to = Path::new(r"C:\Archive\Projects");
        assert!(matches!(
            app.follow_moved_folder(lens, to),
            Moved::Followed(_)
        ));
        let space = app.config.desktop.space(lens).unwrap();
        assert_eq!(space.folder_view().unwrap().path, to);
        assert_eq!(space.title(), "Projects", "the title follows the folder");
        assert!(!app.unavailable_lenses.contains_key(&lens));
        assert_eq!(
            app.notices.get(&lens).map(String::as_str),
            Some("Folder moved:\nC:\\Archive\\Projects")
        );
        assert_eq!(app.undo.undo_label(), Some("Change folder"));
    }

    #[test]
    fn a_browsed_lens_follows_where_its_own_folder_moved() {
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        app.browsed.insert(
            lens,
            Browsed {
                root: PathBuf::from(r"C:\Users\me\Downloads"),
                sub: PathBuf::from(r"Photos\2026"),
            },
        );
        let moved = app.follow_moved_folder(lens, Path::new(r"C:\Users\me\Archive"));
        assert!(matches!(moved, Moved::Followed(_)));
        let space = app.config.desktop.space(lens).unwrap();
        assert_eq!(
            space.folder_view().unwrap().path,
            Path::new(r"C:\Users\me\Archive"),
            "the lens follows its own folder, not the subfolder"
        );
        assert_eq!(space.title(), "Archive", "the title follows the folder");
        assert_eq!(
            app.notices.get(&lens).map(String::as_str),
            Some("Folder moved:\nC:\\Users\\me\\Archive")
        );
        assert_eq!(app.undo.undo_label(), Some("Change folder"));
        assert!(
            app.subfolder_of(lens).as_os_str().is_empty(),
            "the browse does not survive its root moving"
        );
    }

    #[test]
    fn change_folder_returns_a_browsed_lens_to_its_own_folder() {
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        app.browsed.insert(
            lens,
            Browsed {
                root: PathBuf::from(r"C:\Users\me\Downloads"),
                sub: PathBuf::from("Photos"),
            },
        );
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetLensFolder {
                id: lens,
                path: r"C:\Users\me\Documents".into(),
                title: "Documents".into(),
            },
        );
        assert_eq!(app.subfolder_of(lens), PathBuf::new());
        assert_eq!(
            app.lens_folder(lens),
            Some(PathBuf::from(r"C:\Users\me\Documents"))
        );
    }

    #[test]
    fn only_a_browsed_lens_names_its_own_folder_to_the_watch() {
        let mut app = app();
        let root = PathBuf::from(r"C:\Users\me\Downloads");
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        assert_eq!(app.browsed_root(lens), None, "a lens on its own folder");
        app.browsed.insert(
            lens,
            Browsed {
                root: root.clone(),
                sub: PathBuf::from("Photos"),
            },
        );
        assert_eq!(app.browsed_root(lens), Some(root));
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetLensFolder {
                id: lens,
                path: r"C:\Users\me\Documents".into(),
                title: "Documents".into(),
            },
        );
        assert_eq!(
            app.browsed_root(lens),
            None,
            "a browse left under the old folder is not reported"
        );
    }

    #[test]
    fn a_browsed_lens_returns_home_only_when_its_subfolder_is_unavailable() {
        let mut app = app();
        let root = PathBuf::from(r"C:\Users\me\Downloads");
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        assert_eq!(
            app.home_for_missing_subfolder(
                lens,
                &FolderListing::Unavailable(UnavailableReason::Missing)
            ),
            None,
            "a lens on its own folder has none to leave"
        );
        app.browsed.insert(
            lens,
            Browsed {
                root: root.clone(),
                sub: PathBuf::from("Photos"),
            },
        );
        assert_eq!(
            app.home_for_missing_subfolder(
                lens,
                &FolderListing::Unavailable(UnavailableReason::Missing)
            ),
            Some(root),
            "a vanished subfolder goes back to the lens's own folder"
        );
        assert_eq!(
            app.home_for_missing_subfolder(lens, &FolderListing::Refused),
            None,
            "a store junction stays unavailable"
        );
    }

    #[test]
    fn the_drawn_layer_wants_the_desktop_folder() {
        let mut app = app();
        app.config.window.take_over_desktop = false;
        app.layer = LayerState::new(true, false);
        let wanted = app.desired_watches(Some("C:/Users/me/Desktop".into()));
        assert_eq!(
            wanted.get(&WatchKey::Desktop),
            Some(&PathBuf::from("C:/Users/me/Desktop"))
        );
    }

    #[test]
    fn every_lens_wants_its_folder_and_normal_spaces_want_none() {
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            "C:/Users/me/Downloads",
        );
        fixtures::create_space(
            &mut app.config.desktop,
            "Space",
            Rect::new(300, 0, 240, 120),
        );
        let wanted = app.desired_watches(None);
        assert_eq!(
            wanted.get(&WatchKey::Space(lens)),
            Some(&PathBuf::from("C:/Users/me/Downloads"))
        );
        assert_eq!(wanted.len(), 1, "the normal space wants no watch");
    }

    #[test]
    fn a_lens_on_the_storage_folder_is_left_to_the_worker_to_refuse() {
        let mut app = app();
        let root = app.storage.root().to_string_lossy().into_owned();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            &root,
        );
        // Checking the folder here would resolve it on the UI thread.
        assert!(
            app.desired_watches(None)
                .contains_key(&WatchKey::Space(lens))
        );
    }

    #[test]
    fn a_refused_listing_shows_the_lens_unavailable_and_empty() {
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            "C:/Users/me/Downloads",
        );
        assert!(app.take_listing(lens, FolderListing::Refused).is_empty());
        assert_eq!(
            app.unavailable_lenses.get(&lens).copied(),
            Some(UnavailableReason::Other)
        );
        assert!(
            app.take_listing(lens, FolderListing::Unavailable(UnavailableReason::Network))
                .is_empty()
        );
        assert_eq!(
            app.unavailable_lenses.get(&lens).copied(),
            Some(UnavailableReason::Network)
        );
        assert!(
            app.take_listing(lens, FolderListing::Listed(LensList::default()))
                .is_empty()
        );
        assert!(
            !app.unavailable_lenses.contains_key(&lens),
            "a later listing makes it available again"
        );
    }

    #[test]
    fn a_listing_of_the_shown_folder_is_current() {
        let shown = Path::new(r"C:\Users\me\Downloads");
        assert!(listing_is_current(shown, shown));
        assert!(
            listing_is_current(Path::new(r"c:\users\ME\downloads"), shown),
            "another case"
        );
        assert!(
            listing_is_current(Path::new("C:/Users/me/Downloads"), shown),
            "other slashes"
        );
        assert!(
            listing_is_current(Path::new(r"C:\Users\me\Downloads\"), shown),
            "a trailing separator"
        );
    }

    #[test]
    fn a_listing_of_another_folder_is_stale() {
        let shown = Path::new(r"C:\Users\me\Downloads");
        assert!(!listing_is_current(
            Path::new(r"C:\Users\me\Documents"),
            shown
        ));
        assert!(
            !listing_is_current(Path::new(r"C:\Users\me"), shown),
            "the parent"
        );
        assert!(
            !listing_is_current(Path::new(r"C:\Users\me\Downloads\Old"), shown),
            "a subfolder"
        );
        assert!(
            !listing_is_current(Path::new(r"C:\Users\me\Downloads.old"), shown),
            "a sibling sharing the prefix"
        );
    }

    #[test]
    fn after_change_folder_a_listing_of_the_old_folder_is_dropped() {
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            "C:/Users/me/Downloads",
        );
        let space = fixtures::create_space(
            &mut app.config.desktop,
            "Space",
            Rect::new(300, 0, 240, 120),
        );
        assert!(app.lens_shows(lens, Path::new("C:/Users/me/Downloads")));
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetLensFolder {
                id: lens,
                path: "C:/Users/me/Documents".into(),
                title: "Documents".into(),
            },
        );
        assert!(!app.lens_shows(lens, Path::new("C:/Users/me/Downloads")));
        assert!(app.lens_shows(lens, Path::new("C:/Users/me/Documents")));
        assert!(
            !app.lens_shows(space, Path::new("C:/Users/me/Documents")),
            "a normal space shows no folder"
        );
    }

    /// Run by hand in release for the Performance rule's dated timing of what
    /// stays on the UI thread for a big lens:
    /// `cargo test --release -p deskspace-app -- --ignored --nocapture time_the_ui`.
    #[test]
    #[ignore = "a timing, for release builds; run by hand"]
    fn time_the_ui_threads_share_of_a_fifty_thousand_entry_lens() {
        let time = |label: &str, work: &mut dyn FnMut()| {
            let start = std::time::Instant::now();
            work();
            println!("{label}: {:?}", start.elapsed());
        };
        let entries: Vec<FolderEntry> = (0..50_000)
            .map(|n| FolderEntry {
                path: PathBuf::from(format!(
                    r"C:\Users\me\Big\quarterly report {n} final.{}",
                    ["pdf", "docx", "png", "txt", "zip", "exe", "lnk"][n as usize % 7]
                )),
                label: format!("quarterly report {n} final"),
                kind: ItemKind::File,
                size: Some(n),
                modified: Some(n),
                created: Some(n),
                hidden: false,
                cloud_status: [
                    deskspace_core::CloudStatus::OnlineOnly,
                    deskspace_core::CloudStatus::Available,
                    deskspace_core::CloudStatus::AlwaysAvailable,
                    deskspace_core::CloudStatus::None,
                ][n as usize % 4],
            })
            .collect();
        let mut app = app();
        let lens = fixtures::create_lens(
            &mut app.config.desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Big",
        );
        let mut builder = app.new_lens_builder(lens).unwrap();
        let mut list = builder.listed(entries.clone());
        time("build+sort Status (worker), 50k", &mut || {
            let mut rules = app
                .config
                .desktop
                .space(lens)
                .unwrap()
                .lens_rules(0)
                .unwrap();
            rules.sort.key = deskspace_core::SortKey::Status;
            let mut status_builder = LensBuilder::new(rules, Default::default(), &[]);
            let _ = status_builder.listed(entries.clone());
        });
        time("swap, a first list", &mut || {
            let items = std::mem::take(&mut list.items);
            app.dispatch(Command::SyncLens { id: lens, items }, Default::default());
        });
        let mut list = builder.listed(entries.clone());
        time("swap, replacing a list", &mut || {
            let items = std::mem::take(&mut list.items);
            app.dispatch(Command::SyncLens { id: lens, items }, Default::default());
        });
        time("the undo snapshot of the lens", &mut || {
            app.undo.begin("Timing");
            app.undo.note_space(&app.config.desktop, lens);
            app.undo.cancel();
        });
        time("rename one item, kept order", &mut || {
            let id = app.config.desktop.space(lens).unwrap().items()[25_000].id;
            app.dispatch(
                Command::RenameItem {
                    id,
                    path: PathBuf::from(r"C:\Users\me\Big\zzzz renamed.pdf"),
                    label: "zzzz renamed".into(),
                },
                Default::default(),
            );
        });
        time("the Shortcuts preview of the lens", &mut || {
            let preview = app.space_preview(Some(lens));
            assert_eq!(preview.items.len(), 50_000);
        });
        time("warm type names off the UI thread", &mut || {
            let mut seen = std::collections::HashSet::new();
            let names: Vec<(PathBuf, bool)> = entries
                .iter()
                .filter(|entry| {
                    let key = if entry.kind == ItemKind::Folder {
                        "<folder>".to_string()
                    } else {
                        entry
                            .path
                            .extension()
                            .and_then(OsStr::to_str)
                            .unwrap_or_default()
                            .to_ascii_lowercase()
                    };
                    seen.insert(key)
                })
                .map(|entry| (entry.path.clone(), entry.kind == ItemKind::Folder))
                .collect();
            std::thread::spawn(move || {
                for (path, is_folder) in names {
                    let _ = deskspace_platform::type_name(&path, is_folder);
                }
            })
            .join()
            .expect("the warming thread");
        });
        for key in [
            deskspace_core::SortKey::Name,
            deskspace_core::SortKey::Kind,
            deskspace_core::SortKey::Size,
            deskspace_core::SortKey::Modified,
            deskspace_core::SortKey::Created,
            deskspace_core::SortKey::Status,
        ] {
            let mut view = app.config.desktop.space(lens).unwrap().view().clone();
            view.group = Some(deskspace_core::view::GroupBy {
                key,
                descending: false,
            });
            fixtures::apply(
                &mut app.config.desktop,
                Command::SetSpaceView { id: lens, view },
            );
            time(&format!("sync_grouping by {key:?}, built"), &mut || {
                app.sync_grouping(lens);
            });
            time(&format!("sync_grouping by {key:?}, unchanged"), &mut || {
                app.sync_grouping(lens);
            });
            app.view_cache.toggle_group(lens, "no such group");
            time(&format!("sync_grouping by {key:?}, again"), &mut || {
                app.sync_grouping(lens);
            });
        }
    }

    #[test]
    fn a_new_onedrive_lens_gets_status_column_once_without_extra_undo_while_existing_does_not() {
        let mut app = app();
        let new_id = app.config.desktop.next_space_id();
        app.undo.begin("New lens");
        app.undo.note_space(&app.config.desktop, new_id);
        let new_lens = fixtures::create_lens(
            &mut app.config.desktop,
            "OneDrive",
            Rect::new(0, 0, 240, 120),
            "C:/OneDrive/Docs",
        );
        assert_eq!(new_lens, new_id);
        app.undo.finish(&app.config.desktop);
        app.pending_new_lenses.insert(new_id);

        let (changed, added) = app.apply_onedrive_listing_state(new_id, true);
        assert!(changed);
        assert!(added);
        assert!(app.is_onedrive_lens(new_id));
        assert_eq!(app.undo.undo_label(), Some("New lens"));
        let columns: Vec<_> = app
            .config
            .desktop
            .space(new_id)
            .unwrap()
            .view()
            .columns
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(columns[..2], [Column::Name, Column::Status]);

        let existing = fixtures::create_lens(
            &mut app.config.desktop,
            "Existing",
            Rect::new(260, 0, 240, 120),
            "C:/OneDrive/More",
        );
        let (changed, added) = app.apply_onedrive_listing_state(existing, true);
        assert!(changed);
        assert!(!added);
        assert!(app.is_onedrive_lens(existing));
        assert!(
            !app.config
                .desktop
                .space(existing)
                .unwrap()
                .view()
                .columns
                .iter()
                .any(|c| c.id == Column::Status)
        );
    }
}
