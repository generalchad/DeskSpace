//! The shell icon cache: base icons from the image factory, the classic
//! fallback, and the overlays composited as Explorer draws them. A scene's
//! icons load on a worker thread, so a slow folder never stalls the spaces.
//! The same worker reads item facts when the app asks, behind the icons.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use deskspace_core::{ItemId, ItemKind, SpaceId, UnavailableReason};

use crate::fact_jobs::FactBatch;
use crate::render::Icon;
use crate::win32::runtime;

mod load;
mod worker;

use load::{
    load_generic_file_icon, load_generic_folder_icon, load_icon, load_missing_folder_icon,
    load_network_folder_icon,
};
pub(crate) use load::{resample, shell_item_icon};
use worker::{Worker, start_thumb_worker, start_worker};

/// The window a loaded icon's scene goes to.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum IconUser {
    Space(u64),
    DesktopLayer,
    /// The settings window's Shortcuts preview of space `u64`, which asks for
    /// only the icons its first page shows.
    SettingsPreview(u64),
}

/// How an item icon should be fetched from the shell.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThumbnailMode {
    /// Always extract the file-type or shortcut icon, never a thumbnail.
    #[default]
    IconOnly,
    /// Return a thumbnail only if Windows' thumbnail cache already holds one
    /// (`SIIGBF_INCACHEONLY`); otherwise fall back to the icon without queuing
    /// thumbnail extraction. Used for OneDrive online-only placeholders.
    CacheOnly,
    /// Check cached thumbnails on `deskspace-icons` first, falling back to the
    /// icon while `deskspace-thumbs` extracts any uncached thumbnail.
    Full,
}

/// What a cached icon was rendered for, so two uses of one path never share
/// the wrong pixels: an item with the shell's overlays and thumbnail mode, or
/// an available lens title's folder icon.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum IconKind {
    Item {
        overlay_size: u8,
        mode: ThumbnailMode,
    },
    /// A folder's own shell icon for a lens title bar.
    Folder,
}

/// One icon: a path, the pixel size it was rendered at, and what it is for.
pub(super) type Key = (PathBuf, i32, IconKind);

/// Built-in fallback or reason icons keyed only by kind and pixel size.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum GenericIcon {
    Folder,
    File,
    MissingFolder,
    NetworkFolder,
}

impl GenericIcon {
    fn for_kind(kind: ItemKind) -> Self {
        match kind {
            ItemKind::Folder | ItemKind::Drive => Self::Folder,
            ItemKind::File | ItemKind::Shortcut | ItemKind::Other => Self::File,
        }
    }

    fn for_unavailable(reason: UnavailableReason) -> Self {
        match reason {
            UnavailableReason::Missing => Self::MissingFolder,
            UnavailableReason::Network => Self::NetworkFolder,
            UnavailableReason::Other => Self::Folder,
        }
    }
}

/// Icons decoded per path, pixel size, overlay size, and thumbnail mode,
/// bounded by both an entry-count limit and a soft byte budget. Evicting is
/// always safe: scenes hold their own reference-counted `Icon`s.
pub struct IconCache {
    capacity: usize,
    max_bytes: usize,
    cached_bytes: usize,
    clock: u64,
    entries: HashMap<Key, CachedIcon>,
    /// The entries' keys by last use, so the oldest is the first and eviction
    /// needs no scan of `entries`.
    by_age: BTreeMap<u64, Key>,
    /// The generic icon per kind and size, including a failed shell read, so a
    /// missing one is not asked for again on every item.
    generic: HashMap<(GenericIcon, i32), Option<Icon>>,
    /// The scene being built, and the icons/thumbnails it found missing or
    /// out of date.
    scene: Option<IconUser>,
    wanted: Vec<Key>,
    thumb_wanted: Vec<Key>,
    scene_items: usize,
    scene_bytes: usize,
    /// How many icons and pixel bytes each window's last scene drew. Limits
    /// never fall below their sum, or a repaint would evict icons still on
    /// screen and load them again.
    demand: HashMap<IconUser, Demand>,
    worker: Option<Arc<Worker>>,
    thumb_worker: Option<Arc<Worker>>,
}

#[derive(Clone, Copy, Default)]
struct Demand {
    count: usize,
    bytes: usize,
}

struct CachedIcon {
    /// `None` when the shell could not draw it, so it is not asked again.
    icon: Option<Icon>,
    bytes: usize,
    /// The file changed: draw these pixels until the new ones have loaded,
    /// so a rewritten file does not flash the generic icon.
    stale: bool,
    /// Phase 1 served an icon fallback while Phase 2 (`deskspace-thumbs`)
    /// should extract the uncached thumbnail.
    thumb_pending: bool,
    last_used: u64,
}

impl IconCache {
    /// Enough for every visible item on a crowded desktop.
    pub const DEFAULT_CAPACITY: usize = 1024;
    /// Soft memory cap for cached icon and thumbnail pixels (64 MiB), floored
    /// by active on-screen demand.
    pub const DEFAULT_MAX_BYTES: usize = 64 * 1024 * 1024;

    pub fn new() -> Self {
        Self::with_limits(Self::DEFAULT_CAPACITY, Self::DEFAULT_MAX_BYTES)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self::with_limits(capacity, Self::DEFAULT_MAX_BYTES)
    }

    pub fn with_limits(capacity: usize, max_bytes: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            max_bytes: max_bytes.max(1),
            cached_bytes: 0,
            clock: 0,
            entries: HashMap::new(),
            by_age: BTreeMap::new(),
            generic: HashMap::new(),
            scene: None,
            wanted: Vec::new(),
            thumb_wanted: Vec::new(),
            scene_items: 0,
            scene_bytes: 0,
            demand: HashMap::new(),
            worker: None,
            thumb_worker: None,
        }
    }

    /// Starts `user`'s scene: `icon_for` now notes what it is missing, and
    /// `end_scene` asks for those icons and thumbnails. Outside a scene it asks
    /// for nothing.
    pub fn begin_scene(&mut self, user: IconUser) {
        self.scene = Some(user);
        self.wanted.clear();
        self.thumb_wanted.clear();
        self.scene_items = 0;
        self.scene_bytes = 0;
    }

    /// Ends the scene: asks for what it was missing, and forgets what its
    /// window asked for before and no longer shows.
    pub fn end_scene(&mut self) {
        let Some(user) = self.scene.take() else {
            return;
        };
        self.demand.insert(
            user,
            Demand {
                count: self.scene_items,
                bytes: self.scene_bytes,
            },
        );
        if !(self.worker.is_none() && self.wanted.is_empty())
            && let Some(worker) = self.worker()
        {
            worker.lock().queue.set_wanted(&user, &self.wanted);
            worker.ready.notify_one();
            self.wanted.clear();
        }
        if !(self.thumb_worker.is_none() && self.thumb_wanted.is_empty())
            && let Some(worker) = self.thumb_worker()
        {
            worker.lock().queue.set_wanted(&user, &self.thumb_wanted);
            worker.ready.notify_one();
            self.thumb_wanted.clear();
        }
    }

    /// The icon or thumbnail to draw now for an item at `path`, rendered up to
    /// `size` pixels with the shell's overlay at `overlay_size` percent of
    /// that. Never touches the item's file: missing items fall back to any
    /// cached icon or the generic one for `kind`, and `Event::IconsLoaded`
    /// says when to draw the scene again.
    pub fn icon_for(
        &mut self,
        path: &Path,
        kind: ItemKind,
        size: i32,
        overlay_size: u8,
        mode: ThumbnailMode,
    ) -> Option<Icon> {
        let key = (
            path.to_path_buf(),
            size,
            IconKind::Item { overlay_size, mode },
        );
        self.scene_items += 1;
        let (icon, wanted, thumb_wanted) = match self.use_entry(&key) {
            Some(entry) => (
                entry.icon.clone(),
                entry.stale,
                !entry.stale && entry.thumb_pending,
            ),
            None => (None, true, false),
        };
        let estimated_bytes = (size.clamp(1, 1024) as usize).pow(2) * 4;
        self.scene_bytes += icon.as_ref().map_or(estimated_bytes, Icon::byte_len);
        if self.scene.is_some() {
            if wanted {
                self.wanted.push(key);
            } else if thumb_wanted {
                self.thumb_wanted.push(key);
            }
        }
        if let Some(icon) = icon {
            return Some(icon);
        }
        if mode != ThumbnailMode::IconOnly {
            let fallback_key = (
                path.to_path_buf(),
                size,
                IconKind::Item {
                    overlay_size,
                    mode: ThumbnailMode::IconOnly,
                },
            );
            if let Some(entry) = self.use_entry(&fallback_key)
                && let Some(fallback) = &entry.icon
            {
                return Some(fallback.clone());
            }
        }
        self.generic_icon(GenericIcon::for_kind(kind), size)
    }

    /// `icon_for`, but returning a cached thumbnail if ready or loading a
    /// missing fast icon on this thread without blocking on uncached thumbnail
    /// extraction, for drag images and the takeover layer.
    pub fn icon_now(&mut self, path: &Path, size: i32, overlay_size: u8) -> Option<Icon> {
        for mode in [
            ThumbnailMode::Full,
            ThumbnailMode::CacheOnly,
            ThumbnailMode::IconOnly,
        ] {
            let key = (
                path.to_path_buf(),
                size,
                IconKind::Item { overlay_size, mode },
            );
            if let Some(entry) = self.use_entry(&key)
                && !entry.stale
                && let Some(icon) = &entry.icon
            {
                return Some(icon.clone());
            }
        }
        let key = (
            path.to_path_buf(),
            size,
            IconKind::Item {
                overlay_size,
                mode: ThumbnailMode::IconOnly,
            },
        );
        let icon = load_icon(path, size, overlay_size);
        self.store(key, icon.clone(), false, false);
        icon
    }

    /// The icon to draw now for an item at `path`: the cached one when there is
    /// one, else the generic icon for `kind`. Asks for nothing, for the part of
    /// a picture that is not a scene's request, such as the settings preview's
    /// items past its first page.
    pub fn icon_ready(
        &mut self,
        path: &Path,
        kind: ItemKind,
        size: i32,
        overlay_size: u8,
    ) -> Option<Icon> {
        let key = (
            path.to_path_buf(),
            size,
            IconKind::Item {
                overlay_size,
                mode: ThumbnailMode::IconOnly,
            },
        );
        let icon = self.use_entry(&key).and_then(|entry| entry.icon.clone());
        icon.or_else(|| self.generic_icon(GenericIcon::for_kind(kind), size))
    }

    /// The requests the current scene still wants on `deskspace-icons`. For
    /// tests that check how many icons a caller asks for.
    pub fn wanted_len(&self) -> usize {
        self.wanted.len()
    }

    /// Moves what both workers loaded into the cache, and returns the windows
    /// that should draw their scenes again.
    pub fn take_loaded(&mut self) -> Vec<IconUser> {
        let mut users = BTreeSet::new();
        if let Some(worker) = self.worker.clone() {
            let mut items = Vec::new();
            {
                let mut state = worker.lock();
                state.reported = false;
                tracing::trace!(count = state.loaded.len(), "icons loaded");
                for (key, loaded) in std::mem::take(&mut state.loaded) {
                    if let Some(finished) = state.queue.finish(&key) {
                        items.push((key, loaded, finished));
                    }
                }
            }
            for (key, loaded, finished) in items {
                users.extend(finished.users);
                if !finished.stale || loaded.icon.is_some() {
                    let thumb_pending = loaded.thumb_pending && !finished.stale;
                    self.store(key, loaded.icon, finished.stale, thumb_pending);
                }
            }
            // Let the worker re-check whether it has any work left, which is
            // how the startup timeline sees it first go idle after startup.
            worker.ready.notify_one();
        }
        if let Some(worker) = self.thumb_worker.clone() {
            let mut items = Vec::new();
            {
                let mut state = worker.lock();
                state.reported = false;
                tracing::trace!(count = state.loaded.len(), "thumbnails loaded");
                for (key, loaded) in std::mem::take(&mut state.loaded) {
                    if let Some(finished) = state.queue.finish(&key) {
                        items.push((key, loaded, finished));
                    }
                }
            }
            for (key, loaded, finished) in items {
                users.extend(finished.users);
                if let Some(thumb) = loaded.icon {
                    self.store(key, Some(thumb), finished.stale, false);
                } else if let Some(entry) = self.entries.get_mut(&key) {
                    entry.thumb_pending = false;
                    entry.stale |= finished.stale;
                }
            }
            worker.ready.notify_one();
        }
        users.into_iter().collect()
    }

    /// Asks the load worker to read `space`'s `items` again, each from the
    /// path given, behind every icon a scene asks for: their facts, and
    /// whether each file is still there. `Event::ItemFactsRead` says when
    /// `take_item_facts` has the batch. Without a running UI there is no
    /// worker, and nothing is read.
    pub fn read_item_facts(&mut self, space: SpaceId, items: Vec<(ItemId, PathBuf)>) {
        if items.is_empty() {
            return;
        }
        let Some(worker) = self.worker() else {
            return;
        };
        worker.lock().facts.push(space, items);
        worker.ready.notify_one();
    }

    /// Takes the batches the worker has finished reading, one per space.
    pub fn take_item_facts(&mut self) -> Vec<FactBatch> {
        match &self.worker {
            Some(worker) => worker.lock().facts.take_done(),
            None => Vec::new(),
        }
    }

    /// The icon for a lens's folder, drawn `size` pixels square in a title bar.
    /// An available folder (`unavailable: None`) uses its own shell icon once
    /// the load worker has it, and the generic folder icon until then. An
    /// unavailable lens draws a shell stock picture describing `reason` without
    /// touching the disk or network.
    pub fn folder_icon(
        &mut self,
        path: &Path,
        size: i32,
        unavailable: Option<UnavailableReason>,
    ) -> Option<Icon> {
        if let Some(reason) = unavailable {
            return self.unavailable_folder_icon(reason, size);
        }
        let key = (path.to_path_buf(), size, IconKind::Folder);
        self.scene_items += 1;
        let (icon, wanted) = match self.use_entry(&key) {
            Some(entry) => (entry.icon.clone(), entry.stale),
            None => (None, true),
        };
        let estimated_bytes = (size.clamp(1, 1024) as usize).pow(2) * 4;
        self.scene_bytes += icon.as_ref().map_or(estimated_bytes, Icon::byte_len);
        if wanted && self.scene.is_some() {
            self.wanted.push(key);
        }
        icon.or_else(|| self.generic_icon(GenericIcon::Folder, size))
    }

    /// The stock picture for an unavailable lens (`Missing` folder+warning,
    /// `Network` disconnected drive, `Other` generic folder), cached at `size`
    /// without queueing the worker.
    pub fn unavailable_folder_icon(
        &mut self,
        reason: UnavailableReason,
        size: i32,
    ) -> Option<Icon> {
        self.generic_icon(GenericIcon::for_unavailable(reason), size)
    }

    /// Marks every size and thumbnail mode of `path` out of date, so the next
    /// scene reloads it (for example after the file changed).
    pub fn invalidate(&mut self, path: &Path) {
        let by_age = &mut self.by_age;
        let cached_bytes = &mut self.cached_bytes;
        self.entries.retain(|key, entry| {
            if key.0 != path {
                return true;
            }
            entry.stale = true;
            entry.thumb_pending = false;
            let keep = matches!(key.2, IconKind::Item { .. }) && entry.icon.is_some();
            if !keep {
                by_age.remove(&entry.last_used);
                *cached_bytes -= entry.bytes;
            }
            keep
        });
        if let Some(worker) = &self.worker {
            worker.lock().queue.mark_stale(|key| key.0 == path);
        }
        if let Some(worker) = &self.thumb_worker {
            worker.lock().queue.mark_stale(|key| key.0 == path);
        }
    }

    /// Forgets every cached icon, so each is rendered again on next use.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.by_age.clear();
        self.cached_bytes = 0;
        if let Some(worker) = &self.worker {
            worker.lock().queue.mark_stale(|_| true);
        }
        if let Some(worker) = &self.thumb_worker {
            worker.lock().queue.mark_stale(|_| true);
        }
    }

    /// Forgets what `user`'s scene last drew, so a window that closed no
    /// longer raises the cache's limit or leaves icons queued for it. Cached
    /// entries stay until age evicts them.
    pub fn forget_user(&mut self, user: IconUser) {
        self.demand.remove(&user);
        if let Some(worker) = &self.worker {
            worker.lock().queue.set_wanted(&user, &[]);
        }
        if let Some(worker) = &self.thumb_worker {
            worker.lock().queue.set_wanted(&user, &[]);
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Marks `key` as used now and returns its entry, when it is cached.
    fn use_entry(&mut self, key: &Key) -> Option<&CachedIcon> {
        let entry = self.entries.get_mut(key)?;
        self.clock += 1;
        self.by_age.remove(&entry.last_used);
        entry.last_used = self.clock;
        self.by_age.insert(self.clock, key.clone());
        Some(entry)
    }

    /// Marks `key` as used now and returns its icon, when it is cached.
    #[cfg(test)]
    fn touch(&mut self, key: &Key) -> Option<Icon> {
        self.use_entry(key)?.icon.clone()
    }

    #[cfg(test)]
    fn insert(&mut self, key: Key, icon: Icon) {
        self.store(key, Some(icon), false, false);
    }

    fn store(&mut self, key: Key, icon: Option<Icon>, stale: bool, thumb_pending: bool) {
        self.clock += 1;
        let bytes = icon.as_ref().map_or(0, Icon::byte_len);
        if let Some(entry) = self.entries.get(&key) {
            self.by_age.remove(&entry.last_used);
            self.cached_bytes -= entry.bytes;
        }
        self.cached_bytes += bytes;
        self.by_age.insert(self.clock, key.clone());
        self.entries.insert(
            key,
            CachedIcon {
                icon,
                bytes,
                stale,
                thumb_pending,
                last_used: self.clock,
            },
        );
        while (self.entries.len() > self.limit() || self.cached_bytes > self.byte_limit())
            && self.entries.len() > 1
        {
            let Some((_, oldest)) = self.by_age.pop_first() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.cached_bytes -= removed.bytes;
            }
        }
    }

    fn limit(&self) -> usize {
        let count_demand: usize = self.demand.values().map(|demand| demand.count).sum();
        self.capacity.max(count_demand)
    }

    fn byte_limit(&self) -> usize {
        let byte_demand: usize = self.demand.values().map(|demand| demand.bytes).sum();
        self.max_bytes.max(byte_demand)
    }

    fn generic_icon(&mut self, generic: GenericIcon, size: i32) -> Option<Icon> {
        if let Some(cached) = self.generic.get(&(generic, size)) {
            return cached.clone();
        }
        let clamped = size.clamp(1, 1024) as u32;
        let icon = match generic {
            GenericIcon::Folder => load_generic_folder_icon().map(|base| resample(&base, clamped)),
            GenericIcon::File => load_generic_file_icon().map(|base| resample(&base, clamped)),
            GenericIcon::MissingFolder => load_missing_folder_icon(clamped),
            GenericIcon::NetworkFolder => load_network_folder_icon(clamped),
        };
        self.generic.insert((generic, size), icon.clone());
        icon
    }

    /// The load worker, started the first time a scene needs it. Without a
    /// running UI there is no window to report to, so there is none.
    ///
    /// While no `SHGetFileInfoW` call has finished yet in the process, calls
    /// on other threads can succeed with a null icon: 2 or 3 of 300 on each of
    /// 8 threads, and none in 14,400 once one call had finished (measured
    /// 2026-10-31, Windows 11 build 26300). So one finishes here first.
    fn worker(&mut self) -> Option<Arc<Worker>> {
        if self.worker.is_none() {
            let target = runtime::controller_window()?;
            let _ = load_generic_file_icon();
            self.worker = start_worker(target);
        }
        self.worker.clone()
    }

    fn thumb_worker(&mut self) -> Option<Arc<Worker>> {
        if self.thumb_worker.is_none() {
            let target = runtime::controller_window()?;
            self.thumb_worker = start_thumb_worker(target);
        }
        self.thumb_worker.clone()
    }
}

impl Default for IconCache {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for IconCache {
    /// Asks both workers to stop without waiting for them: a shell call on a
    /// dead network path or a slow codec can block for a long time, and exit
    /// must not wait for that.
    fn drop(&mut self) {
        for worker in [&self.worker, &self.thumb_worker].into_iter().flatten() {
            worker.lock().stop = true;
            worker.ready.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::worker::LoadedIcon;
    use super::*;

    fn icon() -> Icon {
        Icon::new(1, 1, vec![0; 4].into_boxed_slice())
    }

    fn key(path: &str) -> Key {
        key_with_mode(path, ThumbnailMode::IconOnly)
    }

    fn key_with_mode(path: &str, mode: ThumbnailMode) -> Key {
        (
            PathBuf::from(path),
            32,
            IconKind::Item {
                overlay_size: 80,
                mode,
            },
        )
    }

    #[test]
    fn evicts_the_least_recently_used_icon() {
        let mut cache = IconCache::with_capacity(2);
        cache.insert(key("a"), icon());
        cache.insert(key("b"), icon());
        // Touch "a" so "b" becomes the oldest.
        assert!(cache.touch(&key("a")).is_some());
        cache.insert(key("c"), icon());
        assert_eq!(cache.len(), 2);
        assert!(cache.entries.contains_key(&key("a")));
        assert!(!cache.entries.contains_key(&key("b")));
    }

    #[test]
    fn a_hit_protects_the_icon_from_the_next_eviction() {
        let mut cache = IconCache::with_capacity(2);
        cache.insert(key("a"), icon());
        cache.insert(key("b"), icon());
        // A hit on the newest still moves its age, so the oldest is evicted.
        assert!(cache.touch(&key("b")).is_some());
        cache.insert(key("c"), icon());
        assert_eq!(cache.len(), 2);
        assert!(cache.entries.contains_key(&key("b")));
        assert!(cache.entries.contains_key(&key("c")));
        assert!(!cache.entries.contains_key(&key("a")));
        assert_eq!(cache.by_age.len(), cache.entries.len(), "ages stay in step");
    }

    #[test]
    fn invalidate_marks_every_item_size_and_forgets_a_folder_icon() {
        let mut cache = IconCache::new();
        let larger = (PathBuf::from("a"), 48, key("a").2);
        cache.insert(key("a"), icon());
        cache.insert(larger.clone(), icon());
        cache.insert((PathBuf::from("a"), 32, IconKind::Folder), icon());
        cache.insert(key("b"), icon());
        cache.invalidate(Path::new("a"));
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.by_age.len(), 3, "ages stay in step");
        assert!(cache.entries[&key("a")].stale);
        assert!(cache.entries[&larger].stale);
        assert!(!cache.entries[&key("b")].stale);
    }

    /// A cache with a worker's shared state but no thread, so a test plays the
    /// worker's part.
    fn cache_with_queue() -> IconCache {
        let mut cache = IconCache::new();
        cache.worker = Some(Arc::new(Worker::new()));
        cache.thumb_worker = Some(Arc::new(Worker::new()));
        // Already known, so these tests never reach the shell.
        cache.generic.insert((GenericIcon::File, 32), Some(icon()));
        cache
    }

    fn scene(cache: &mut IconCache, user: IconUser, paths: &[&str]) {
        cache.begin_scene(user);
        for path in paths {
            cache.icon_for(
                Path::new(path),
                ItemKind::File,
                32,
                80,
                ThumbnailMode::IconOnly,
            );
        }
        cache.end_scene();
    }

    /// Plays the worker: takes every request and hands back `result` for each.
    fn load_all(cache: &IconCache, result: Option<Icon>) -> usize {
        let worker = cache.worker.as_ref().expect("a worker");
        let mut state = worker.lock();
        let mut count = 0;
        while let Some(key) = state.queue.pop() {
            state.loaded.push((
                key,
                LoadedIcon {
                    icon: result.clone(),
                    thumb_pending: false,
                },
            ));
            count += 1;
        }
        count
    }

    fn load_all_thumbs(cache: &IconCache, result: Option<Icon>) -> usize {
        let worker = cache.thumb_worker.as_ref().expect("a thumb worker");
        let mut state = worker.lock();
        let mut count = 0;
        while let Some(key) = state.queue.pop() {
            state.loaded.push((
                key,
                LoadedIcon {
                    icon: result.clone(),
                    thumb_pending: false,
                },
            ));
            count += 1;
        }
        count
    }

    const SPACE: IconUser = IconUser::Space(1);

    #[test]
    fn a_missing_icon_is_asked_for_and_reaches_the_cache() {
        let mut cache = cache_with_queue();
        scene(&mut cache, SPACE, &["a"]);
        assert!(cache.is_empty(), "nothing loads on this thread");
        assert_eq!(load_all(&cache, Some(icon())), 1);
        assert_eq!(cache.take_loaded(), [SPACE]);
        assert!(cache.touch(&key("a")).is_some());
    }

    #[test]
    fn icon_ready_draws_the_generic_icon_and_asks_for_nothing() {
        let mut cache = cache_with_queue();
        cache.generic.insert((GenericIcon::File, 32), Some(icon()));
        cache.begin_scene(SPACE);
        assert!(
            cache
                .icon_ready(Path::new("a"), ItemKind::File, 32, 80)
                .is_some()
        );
        cache.end_scene();
        assert_eq!(cache.wanted_len(), 0);
        assert_eq!(load_all(&cache, Some(icon())), 0);
    }

    #[test]
    fn icon_ready_uses_a_cached_icon() {
        let mut cache = cache_with_queue();
        let held = icon();
        cache.insert(key("a"), held.clone());
        let drawn = cache.icon_ready(Path::new("a"), ItemKind::File, 32, 80);
        assert_eq!(drawn.map(|icon| icon.id()), Some(held.id()));
        assert_eq!(cache.wanted_len(), 0);
    }

    #[test]
    fn a_loaded_icon_is_not_asked_for_again() {
        let mut cache = cache_with_queue();
        scene(&mut cache, SPACE, &["a"]);
        load_all(&cache, Some(icon()));
        cache.take_loaded();
        scene(&mut cache, SPACE, &["a"]);
        assert_eq!(load_all(&cache, Some(icon())), 0);
    }

    #[test]
    fn an_icon_the_shell_cannot_draw_is_not_asked_for_again() {
        let mut cache = cache_with_queue();
        scene(&mut cache, SPACE, &["a"]);
        load_all(&cache, None);
        assert_eq!(cache.take_loaded(), [SPACE]);
        scene(&mut cache, SPACE, &["a"]);
        assert_eq!(load_all(&cache, Some(icon())), 0);
    }

    #[test]
    fn only_the_windows_that_asked_draw_again() {
        let mut cache = cache_with_queue();
        scene(&mut cache, SPACE, &["a"]);
        scene(&mut cache, IconUser::DesktopLayer, &["b"]);
        scene(&mut cache, IconUser::Space(2), &[]);
        load_all(&cache, Some(icon()));
        assert_eq!(cache.take_loaded(), [SPACE, IconUser::DesktopLayer]);
        assert!(cache.take_loaded().is_empty(), "each is reported once");
    }

    #[test]
    fn an_icon_scrolled_out_of_view_never_loads() {
        let mut cache = cache_with_queue();
        scene(&mut cache, SPACE, &["gone"]);
        scene(&mut cache, SPACE, &["kept"]);
        assert_eq!(load_all(&cache, Some(icon())), 1);
        cache.take_loaded();
        assert!(cache.touch(&key("kept")).is_some());
        assert!(cache.touch(&key("gone")).is_none());
    }

    #[test]
    fn a_changed_file_keeps_its_old_icon_until_the_new_one_loads() {
        let mut cache = cache_with_queue();
        let old = icon();
        cache.insert(key("a"), old.clone());
        cache.invalidate(Path::new("a"));
        cache.begin_scene(SPACE);
        let drawn = cache.icon_for(
            Path::new("a"),
            ItemKind::File,
            32,
            80,
            ThumbnailMode::IconOnly,
        );
        cache.end_scene();
        assert_eq!(drawn.map(|icon| icon.id()), Some(old.id()));
        let new = icon();
        assert_eq!(load_all(&cache, Some(new.clone())), 1);
        cache.take_loaded();
        assert_eq!(cache.touch(&key("a")).map(|icon| icon.id()), Some(new.id()));
        assert!(!cache.entries[&key("a")].stale);
        assert_eq!(cache.by_age.len(), cache.len(), "ages stay in step");
    }

    #[test]
    fn a_file_that_changes_while_loading_is_loaded_again() {
        let mut cache = cache_with_queue();
        scene(&mut cache, SPACE, &["a"]);
        let worker = cache.worker.clone().expect("a worker");
        let popped = worker.lock().queue.pop().expect("a request");
        cache.invalidate(Path::new("a"));
        worker.lock().loaded.push((
            popped,
            LoadedIcon {
                icon: Some(icon()),
                thumb_pending: false,
            },
        ));
        assert_eq!(cache.take_loaded(), [SPACE]);
        scene(&mut cache, SPACE, &["a"]);
        assert_eq!(load_all(&cache, Some(icon())), 1);
    }

    #[test]
    fn an_invalidated_missing_icon_is_asked_for_again() {
        let mut cache = cache_with_queue();
        scene(&mut cache, SPACE, &["a"]);
        load_all(&cache, None);
        assert_eq!(cache.take_loaded(), [SPACE]);
        assert_eq!(cache.len(), 1);
        cache.invalidate(Path::new("a"));
        assert!(cache.is_empty());
        assert_eq!(cache.by_age.len(), cache.len(), "ages stay in step");
        scene(&mut cache, SPACE, &["a"]);
        let loaded = icon();
        assert_eq!(load_all(&cache, Some(loaded.clone())), 1);
        assert_eq!(cache.take_loaded(), [SPACE]);
        assert_eq!(
            cache.touch(&key("a")).map(|icon| icon.id()),
            Some(loaded.id())
        );
    }

    #[test]
    fn a_failed_load_invalidated_in_flight_keeps_the_cached_icon_and_loads_again() {
        let mut cache = cache_with_queue();
        let old = icon();
        cache.insert(key("a"), old.clone());
        cache.invalidate(Path::new("a"));
        scene(&mut cache, SPACE, &["a"]);
        let worker = cache.worker.clone().expect("a worker");
        let popped = worker.lock().queue.pop().expect("a request");
        cache.invalidate(Path::new("a"));
        worker.lock().loaded.push((
            popped,
            LoadedIcon {
                icon: None,
                thumb_pending: false,
            },
        ));
        assert_eq!(cache.take_loaded(), [SPACE]);
        assert_eq!(cache.touch(&key("a")).map(|icon| icon.id()), Some(old.id()));
        scene(&mut cache, SPACE, &["a"]);
        let new = icon();
        assert_eq!(load_all(&cache, Some(new.clone())), 1);
        cache.take_loaded();
        assert_eq!(cache.touch(&key("a")).map(|icon| icon.id()), Some(new.id()));
    }

    #[test]
    fn item_facts_asked_for_come_back_as_one_batch_per_space() {
        use crate::fact_jobs::FileState;
        use deskspace_core::ItemFacts;

        let mut cache = cache_with_queue();
        assert!(cache.take_item_facts().is_empty());
        cache.read_item_facts(
            SpaceId(7),
            vec![
                (ItemId(1), PathBuf::from("a")),
                (ItemId(2), PathBuf::from("deleted")),
            ],
        );
        let facts = ItemFacts {
            size: Some(12),
            ..ItemFacts::default()
        };
        // Play the worker: read each file and record what it found.
        let worker = cache.worker.clone().expect("a worker");
        assert_eq!(worker.lock().facts.next(), Some(PathBuf::from("a")));
        assert!(!worker.lock().facts.record(FileState::Present(facts)));
        assert!(cache.take_item_facts().is_empty(), "still being read");
        assert_eq!(worker.lock().facts.next(), Some(PathBuf::from("deleted")));
        assert!(worker.lock().facts.record(FileState::Gone));
        assert_eq!(
            cache.take_item_facts(),
            [FactBatch {
                space: SpaceId(7),
                facts: vec![(ItemId(1), facts)],
                gone: vec![ItemId(2)],
            }]
        );
        assert!(cache.take_item_facts().is_empty(), "each is taken once");
    }

    #[test]
    fn a_scene_outside_a_window_asks_for_nothing() {
        let mut cache = cache_with_queue();
        cache.icon_for(
            Path::new("a"),
            ItemKind::File,
            32,
            80,
            ThumbnailMode::IconOnly,
        );
        cache.end_scene();
        assert_eq!(load_all(&cache, Some(icon())), 0);
    }

    #[test]
    fn a_scene_larger_than_the_cache_keeps_its_icons() {
        let mut cache = cache_with_queue();
        cache.capacity = 2;
        let paths = ["a", "b", "c"];
        scene(&mut cache, SPACE, &paths);
        load_all(&cache, Some(icon()));
        cache.take_loaded();
        assert_eq!(cache.len(), 3);
        scene(&mut cache, SPACE, &paths);
        assert_eq!(load_all(&cache, Some(icon())), 0, "or it never settles");
    }

    #[test]
    fn folders_and_drives_get_the_folder_icon_until_loaded() {
        assert_eq!(GenericIcon::for_kind(ItemKind::Folder), GenericIcon::Folder);
        assert_eq!(GenericIcon::for_kind(ItemKind::Drive), GenericIcon::Folder);
        for kind in [ItemKind::File, ItemKind::Shortcut, ItemKind::Other] {
            assert_eq!(GenericIcon::for_kind(kind), GenericIcon::File);
        }
    }

    #[test]
    fn evicted_icons_stay_usable_by_their_holders() {
        let mut cache = IconCache::with_capacity(1);
        let held = icon();
        cache.insert(key("a"), held.clone());
        cache.insert(key("b"), icon());
        assert_eq!(held.pixels().len(), 4);
    }

    #[test]
    fn forgetting_a_window_lowers_the_limit_and_evicts_down_to_it() {
        let mut cache = IconCache::with_capacity(2);
        let user = IconUser::Space(1);
        cache.demand.insert(user, Demand { count: 3, bytes: 0 });
        for path in ["a", "b", "c"] {
            cache.insert(key(path), icon());
        }
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.limit(), 3, "the scene's icons hold the limit up");

        cache.forget_user(user);
        assert_eq!(cache.limit(), 2, "the limit falls with the window's demand");
        cache.insert(key("d"), icon());
        assert_eq!(cache.len(), 2);
        assert!(!cache.entries.contains_key(&key("a")), "oldest first");
        assert!(!cache.entries.contains_key(&key("b")));
        assert!(cache.entries.contains_key(&key("c")));
        assert!(cache.entries.contains_key(&key("d")));
        assert_eq!(cache.by_age.len(), cache.entries.len(), "ages stay in step");
    }

    #[test]
    fn a_folder_title_icon_is_generic_until_the_worker_loads_it() {
        let missing = Path::new("C:/nowhere/DeskSpace title icon test");
        let folder_key = (missing.to_path_buf(), 16, IconKind::Folder);
        let missing_icon = icon();
        let network_icon = icon();
        let mut cache = cache_with_queue();
        cache
            .generic
            .insert((GenericIcon::Folder, 16), Some(icon()));
        cache
            .generic
            .insert((GenericIcon::MissingFolder, 16), Some(missing_icon.clone()));
        cache
            .generic
            .insert((GenericIcon::NetworkFolder, 16), Some(network_icon.clone()));

        // Outside a scene nothing is asked for, and the generic icon is drawn.
        assert!(cache.folder_icon(missing, 16, None).is_some());
        assert_eq!(load_all(&cache, Some(icon())), 0);

        // In a scene, the generic icon is drawn now and the real one is queued.
        cache.begin_scene(SPACE);
        assert!(cache.folder_icon(missing, 16, None).is_some());
        cache.end_scene();
        assert!(
            cache.touch(&folder_key).is_none(),
            "nothing loads on this thread"
        );
        assert_eq!(load_all(&cache, Some(icon())), 1);
        assert_eq!(cache.take_loaded(), [SPACE]);
        assert!(cache.touch(&folder_key).is_some());

        // Once loaded, the folder is not asked for again.
        cache.begin_scene(SPACE);
        cache.folder_icon(missing, 16, None);
        cache.end_scene();
        assert_eq!(load_all(&cache, Some(icon())), 0);

        // Unavailable lenses draw reason-specific stock icons without queueing.
        cache.begin_scene(SPACE);
        assert_eq!(
            cache.folder_icon(missing, 16, Some(UnavailableReason::Missing)),
            Some(missing_icon)
        );
        assert_eq!(
            cache.folder_icon(missing, 16, Some(UnavailableReason::Network)),
            Some(network_icon)
        );
        assert!(
            cache
                .folder_icon(missing, 16, Some(UnavailableReason::Other))
                .is_some()
        );
        cache.end_scene();
        assert_eq!(load_all(&cache, Some(icon())), 0);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn byte_budget_evicts_oldest_and_respects_demand_floor() {
        let big = || Icon::new_thumbnail(2, 2, vec![255; 16].into_boxed_slice());
        let mut cache = IconCache::with_limits(100, 20);
        cache.insert(key("a"), big());
        cache.insert(key("b"), big());
        // Adding a third 16-byte entry exceeds 20 bytes, evicting "a" and "b".
        cache.insert(key("c"), big());
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.cached_bytes, 16);
        assert!(cache.entries.contains_key(&key("c")));

        // On-screen byte demand protects visible entries above max_bytes.
        cache.demand.insert(
            SPACE,
            Demand {
                count: 3,
                bytes: 48,
            },
        );
        cache.insert(key("d"), big());
        cache.insert(key("e"), big());
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.cached_bytes, 48);

        cache.forget_user(SPACE);
        cache.insert(key("f"), big());
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.cached_bytes, 16);
        assert!(cache.entries.contains_key(&key("f")));
    }

    #[test]
    fn two_phase_full_thumbnails_upgrade_or_keep_fallback() {
        let mut cache = cache_with_queue();
        cache.begin_scene(SPACE);
        cache.icon_for(
            Path::new("pic"),
            ItemKind::File,
            32,
            80,
            ThumbnailMode::Full,
        );
        cache.icon_for(
            Path::new("txt"),
            ItemKind::File,
            32,
            80,
            ThumbnailMode::Full,
        );
        cache.end_scene();

        // Phase 1 on deskspace-icons returns fallback icons with thumb_pending = true.
        let fallback_pic = icon();
        let fallback_txt = icon();
        {
            let worker = cache.worker.as_ref().unwrap();
            let mut state = worker.lock();
            while let Some(k) = state.queue.pop() {
                let fallback = if k.0 == Path::new("pic") {
                    fallback_pic.clone()
                } else {
                    fallback_txt.clone()
                };
                state.loaded.push((
                    k,
                    LoadedIcon {
                        icon: Some(fallback),
                        thumb_pending: true,
                    },
                ));
            }
        }
        assert_eq!(cache.take_loaded(), [SPACE]);
        assert_eq!(
            load_all_thumbs(&cache, None),
            0,
            "not queued until next scene"
        );

        // Next scene sees thumb_pending and dispatches Phase 2 to deskspace-thumbs.
        cache.begin_scene(SPACE);
        assert_eq!(
            cache
                .icon_for(
                    Path::new("pic"),
                    ItemKind::File,
                    32,
                    80,
                    ThumbnailMode::Full
                )
                .map(|i| i.id()),
            Some(fallback_pic.id())
        );
        assert_eq!(
            cache
                .icon_for(
                    Path::new("txt"),
                    ItemKind::File,
                    32,
                    80,
                    ThumbnailMode::Full
                )
                .map(|i| i.id()),
            Some(fallback_txt.id())
        );
        cache.end_scene();

        let thumb = Icon::new_thumbnail(2, 2, vec![255; 16].into_boxed_slice());
        {
            let worker = cache.thumb_worker.as_ref().unwrap();
            let mut state = worker.lock();
            while let Some(k) = state.queue.pop() {
                let loaded_thumb = (k.0 == Path::new("pic")).then(|| thumb.clone());
                state.loaded.push((
                    k,
                    LoadedIcon {
                        icon: loaded_thumb,
                        thumb_pending: false,
                    },
                ));
            }
        }
        assert_eq!(cache.take_loaded(), [SPACE]);
        assert_eq!(
            cache
                .touch(&key_with_mode("pic", ThumbnailMode::Full))
                .map(|i| i.id()),
            Some(thumb.id()),
            "pic upgrades to thumbnail"
        );
        assert_eq!(
            cache
                .touch(&key_with_mode("txt", ThumbnailMode::Full))
                .map(|i| i.id()),
            Some(fallback_txt.id()),
            "txt keeps its fallback icon when no thumbnail exists"
        );

        // Next scene asks neither worker again.
        cache.begin_scene(SPACE);
        cache.icon_for(
            Path::new("pic"),
            ItemKind::File,
            32,
            80,
            ThumbnailMode::Full,
        );
        cache.icon_for(
            Path::new("txt"),
            ItemKind::File,
            32,
            80,
            ThumbnailMode::Full,
        );
        cache.end_scene();
        assert_eq!(load_all(&cache, None), 0);
        assert_eq!(load_all_thumbs(&cache, None), 0);
    }

    #[test]
    fn cache_only_never_queues_thumb_worker() {
        let mut cache = cache_with_queue();
        cache.begin_scene(SPACE);
        cache.icon_for(
            Path::new("cloud"),
            ItemKind::File,
            32,
            80,
            ThumbnailMode::CacheOnly,
        );
        cache.end_scene();
        assert_eq!(load_all(&cache, Some(icon())), 1);
        assert_eq!(cache.take_loaded(), [SPACE]);

        cache.begin_scene(SPACE);
        cache.icon_for(
            Path::new("cloud"),
            ItemKind::File,
            32,
            80,
            ThumbnailMode::CacheOnly,
        );
        cache.end_scene();
        assert_eq!(load_all_thumbs(&cache, None), 0);
    }

    #[test]
    fn invalidate_marks_both_icon_only_and_thumbnail_entries_stale() {
        let mut cache = cache_with_queue();
        let icon_only = key_with_mode("a", ThumbnailMode::IconOnly);
        let full = key_with_mode("a", ThumbnailMode::Full);
        cache.insert(icon_only.clone(), icon());
        cache.insert(full.clone(), icon());
        cache.invalidate(Path::new("a"));
        assert!(cache.entries[&icon_only].stale);
        assert!(cache.entries[&full].stale);
    }

    #[test]
    fn icon_now_reuses_cached_thumbnail_without_reloading() {
        let mut cache = cache_with_queue();
        let thumb = Icon::new_thumbnail(2, 2, vec![255; 16].into_boxed_slice());
        cache.insert(key_with_mode("a", ThumbnailMode::Full), thumb.clone());
        let got = cache.icon_now(Path::new("a"), 32, 80);
        assert_eq!(got.map(|i| i.id()), Some(thumb.id()));
    }
}
