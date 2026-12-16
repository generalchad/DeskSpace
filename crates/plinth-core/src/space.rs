use serde::{Deserialize, Serialize, Serializer};

use crate::animation::Animations;
use crate::fold::{FoldSettings, compact_title_rect};
use crate::geometry::{Point, Rect};
use crate::icon::SpaceIcon;
use crate::id::{ItemId, SpaceId};
use crate::item::Item;
use crate::layout::GridSpec;
use crate::source::SpaceSource;
pub use crate::space_look::SpaceLook;
use crate::tabs::{TabMembership, TabSettings};
use crate::theme::{Color, Theme};
use crate::view::{SpaceView, ViewMode};

pub const DEFAULT_TITLE_HEIGHT: i32 = 28;
/// Explorer's status bar height at 100 %, in pixels. Provisional until the
/// status bar's on-screen check measures Explorer's own; it scales with the title bar.
pub const STATUS_BAR_HEIGHT: i32 = 24;

/// Session-only monotonic revision for a space's items, item facts, and item
/// order. Never persisted and never affects equality, so cached views can
/// detect item changes in O(1) without walking every item.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Revision(u64);

impl Revision {
    pub(crate) fn get(self) -> u64 {
        self.0
    }

    pub(crate) fn bump(&mut self) -> Self {
        self.0 = self.0.wrapping_add(1);
        *self
    }
}

impl PartialEq for Revision {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Revision {}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Space {
    pub id: SpaceId,
    pub(crate) title: String,
    /// The whole space, title bar included, in desktop coordinates.
    pub(crate) rect: Rect,
    /// What fills the space: its own items, or a folder it mirrors (a lens).
    /// A lens's items are a live cache and are never written to the config.
    #[serde(default)]
    pub(crate) source: SpaceSource,
    /// How the space lays its items out (D17). Views are not part of the look,
    /// so a normal space and a lens share this.
    #[serde(default)]
    pub(crate) view: SpaceView,
    /// Per-space tab strip settings (space chrome, outside `SpaceLook`).
    #[serde(default)]
    pub(crate) tabs: TabSettings,
    /// Active 0-based page index when tabs are enabled; clamped when pages shrink.
    #[serde(default)]
    pub(crate) current_page: usize,
    /// The tab group the space is a tab of, if any.
    #[serde(default)]
    pub(crate) tab: Option<TabMembership>,
    #[serde(default)]
    pub(crate) items: Vec<Item>,
    #[serde(default)]
    pub(crate) locked: bool,
    /// Shown left of the title. A reference, resolved when drawn.
    #[serde(default, skip_serializing_if = "SpaceIcon::is_none")]
    pub(crate) icon: SpaceIcon,
    /// Folded to its title bar. The key keeps its old name, `rolled_up`, so
    /// configs from before the rename load and older versions read new ones.
    #[serde(default, rename = "rolled_up")]
    pub(crate) folded: bool,
    /// Per-space fold open mode, idle fold, and compact folded bar options.
    #[serde(default)]
    pub(crate) fold: Option<FoldSettings>,
    /// None follows the shared effects independently of the space's look.
    #[serde(default)]
    pub(crate) animations: Option<Animations>,
    /// Whether the space uses its own `look` instead of the global settings.
    #[serde(default)]
    pub(crate) custom: bool,
    /// The space's own settings. Kept while `custom` is off, so turning it
    /// back on restores them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) look: Option<SpaceLook>,
    // The per-space overrides that `look` replaced: read from older files,
    // merged into `look` by `merge_legacy_overrides`, and never written.
    #[serde(default = "default_opacity", rename = "opacity", skip_serializing)]
    legacy_opacity: u8,
    #[serde(default, rename = "tint", skip_serializing)]
    legacy_tint: Option<Color>,
    #[serde(default, rename = "text", skip_serializing)]
    legacy_text: Option<Color>,
    #[serde(default, rename = "icon_size", skip_serializing)]
    legacy_icon_size: Option<u8>,
    #[serde(default = "default_title_height")]
    pub title_height: i32,
    /// Set once the user resizes the space. A user-sized space keeps its
    /// size, flows its items into as many columns as its width allows, and
    /// scrolls when they do not fit. Otherwise it grows to fit its items.
    #[serde(default)]
    pub(crate) user_sized: bool,
    /// Privacy mode (D34): icons blur and labels mask until the pointer is
    /// over the space. Saved with the space; not part of its look.
    #[serde(default)]
    pub(crate) privacy: bool,
    /// Keeps the space's windows out of screenshots and screen shares (D34,
    /// F-98), while the user still sees them.
    #[serde(default)]
    pub(crate) exclude_capture: bool,
    /// Quick-hide (D35) leaves this space showing while it hides the rest.
    #[serde(default)]
    pub(crate) never_hide: bool,
    #[serde(skip)]
    pub(crate) items_revision: Revision,
}

/// Which edges of a space a resize gesture moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResizeEdges {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

impl ResizeEdges {
    pub const NONE: Self = Self {
        left: false,
        top: false,
        right: false,
        bottom: false,
    };

    pub const fn any(self) -> bool {
        self.left || self.top || self.right || self.bottom
    }
}

fn default_opacity() -> u8 {
    255
}

fn default_title_height() -> i32 {
    DEFAULT_TITLE_HEIGHT
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The fields of `Space` that are saved. A lens's items are a view of its
/// folder, so they are omitted: `SyncLens` fills them again on startup.
#[derive(Serialize)]
struct PersistedSpace<'a> {
    id: SpaceId,
    title: &'a str,
    rect: Rect,
    locked: bool,
    #[serde(rename = "rolled_up")]
    folded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    fold: Option<FoldSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    animations: Option<Animations>,
    custom: bool,
    title_height: i32,
    user_sized: bool,
    /// Omitted when off, so a space without them looks as it always did.
    #[serde(skip_serializing_if = "is_false")]
    privacy: bool,
    #[serde(skip_serializing_if = "is_false")]
    exclude_capture: bool,
    #[serde(skip_serializing_if = "is_false")]
    never_hide: bool,
    /// Shown left of the title. A reference, resolved when drawn.
    #[serde(skip_serializing_if = "SpaceIcon::is_none")]
    icon: SpaceIcon,
    #[serde(skip_serializing_if = "SpaceView::is_default")]
    view: SpaceView,
    #[serde(skip_serializing_if = "TabSettings::is_default")]
    tabs: TabSettings,
    #[serde(skip_serializing_if = "is_zero")]
    current_page: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    tab: Option<TabMembership>,
    #[serde(skip_serializing_if = "Option::is_none")]
    look: Option<&'a SpaceLook>,
    /// Omitted for an ordinary space, so its file looks as it always did.
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'a SpaceSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    items: Option<&'a [Item]>,
}

impl Serialize for Space {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        PersistedSpace {
            id: self.id,
            title: &self.title,
            rect: self.rect,
            locked: self.locked,
            folded: self.folded,
            fold: self.fold,
            animations: self.animations,
            custom: self.custom,
            title_height: self.title_height,
            user_sized: self.user_sized,
            privacy: self.privacy,
            exclude_capture: self.exclude_capture,
            never_hide: self.never_hide,
            icon: self.icon.clone(),
            view: self.view.clone(),
            tabs: self.tabs.clone(),
            current_page: self.current_page,
            tab: self.tab,
            look: self.look.as_ref(),
            source: (!self.source.is_items()).then_some(&self.source),
            items: (!self.is_lens()).then_some(self.items.as_slice()),
        }
        .serialize(serializer)
    }
}

impl Space {
    pub fn new(id: SpaceId, title: impl Into<String>, rect: Rect) -> Self {
        Self {
            id,
            title: title.into(),
            rect,
            source: SpaceSource::Items,
            view: SpaceView::default(),
            tabs: TabSettings::default(),
            current_page: 0,
            tab: None,
            items: Vec::new(),
            locked: false,
            icon: SpaceIcon::None,
            folded: false,
            fold: None,
            animations: None,
            custom: false,
            look: None,
            legacy_opacity: default_opacity(),
            legacy_tint: None,
            legacy_text: None,
            legacy_icon_size: None,
            title_height: default_title_height(),
            user_sized: false,
            privacy: false,
            exclude_capture: false,
            never_hide: false,
            items_revision: Revision::default(),
        }
    }

    /// The tab group the space is a tab of, if any.
    pub fn tab(&self) -> Option<TabMembership> {
        self.tab
    }

    /// Monotonic session revision bumped whenever a command changes this
    /// space's items, their facts, or their order.
    pub fn items_revision(&self) -> u64 {
        self.items_revision.get()
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn icon(&self) -> &SpaceIcon {
        &self.icon
    }

    /// What fills the space.
    pub fn source(&self) -> &SpaceSource {
        &self.source
    }

    /// How the space lays its items out (D17).
    pub fn view(&self) -> &SpaceView {
        &self.view
    }

    /// Per-space tab strip settings (D45).
    pub fn tabs(&self) -> &TabSettings {
        &self.tabs
    }

    /// Current 0-based tab page index for paginated spaces (D45).
    pub fn current_page(&self) -> usize {
        self.current_page
    }

    /// Whether the space mirrors a folder (M4).
    pub fn is_lens(&self) -> bool {
        self.source.folder().is_some()
    }

    /// Whether the space holds its sort as items come and go: a lens always
    /// does, and a normal space when its view asks (D17).
    pub fn keeps_sorted(&self) -> bool {
        self.is_lens() || self.view.keep_sorted
    }

    /// The lens's folder and view settings, or `None` for an ordinary space.
    pub fn folder_view(&self) -> Option<&crate::source::FolderView> {
        self.source.folder()
    }

    /// Whether `other` is this space as a refresh leaves it: the item facts
    /// (`size`, `modified`, `created`, `compressed`, `encrypted`) are ignored.
    /// A space that keeps its order sorted re-sorts and re-places its items on
    /// a refresh, so there the items are matched by id; a hand-ordered space
    /// keeps its order and positions.
    pub fn same_ignoring_facts(&self, other: &Self) -> bool {
        let Self {
            id,
            title,
            rect,
            source,
            view,
            tabs,
            current_page,
            tab,
            items,
            locked,
            icon,
            folded,
            fold,
            animations,
            custom,
            look,
            legacy_opacity,
            legacy_tint,
            legacy_text,
            legacy_icon_size,
            title_height,
            user_sized,
            privacy,
            exclude_capture,
            never_hide,
            items_revision: _,
        } = self;
        let Self {
            id: other_id,
            title: other_title,
            rect: other_rect,
            source: other_source,
            view: other_view,
            tabs: other_tabs,
            current_page: other_current_page,
            tab: other_tab,
            items: other_items,
            locked: other_locked,
            icon: other_icon,
            folded: other_folded,
            fold: other_fold,
            animations: other_animations,
            custom: other_custom,
            look: other_look,
            legacy_opacity: other_legacy_opacity,
            legacy_tint: other_legacy_tint,
            legacy_text: other_legacy_text,
            legacy_icon_size: other_legacy_icon_size,
            title_height: other_title_height,
            user_sized: other_user_sized,
            privacy: other_privacy,
            exclude_capture: other_exclude_capture,
            never_hide: other_never_hide,
            items_revision: _,
        } = other;
        id == other_id
            && title == other_title
            && rect == other_rect
            && source == other_source
            && view == other_view
            && tabs == other_tabs
            && current_page == other_current_page
            && tab == other_tab
            && locked == other_locked
            && icon == other_icon
            && folded == other_folded
            && fold == other_fold
            && animations == other_animations
            && custom == other_custom
            && look == other_look
            && legacy_opacity == other_legacy_opacity
            && legacy_tint == other_legacy_tint
            && legacy_text == other_legacy_text
            && legacy_icon_size == other_legacy_icon_size
            && title_height == other_title_height
            && user_sized == other_user_sized
            && privacy == other_privacy
            && exclude_capture == other_exclude_capture
            && never_hide == other_never_hide
            && items_match_ignoring_facts(items, other_items, self.keeps_sorted())
    }

    /// This space as undo stores and compares it (D11). A lens's items are a
    /// live view of its folder, not something a user action made: its worker
    /// replaces them with every list, so storing them would make every undo
    /// entry naming the lens stale, and copy them on the UI thread for nothing.
    pub fn undo_snapshot(&self) -> Self {
        if !self.is_lens() {
            return self.clone();
        }
        Self {
            id: self.id,
            title: self.title.clone(),
            rect: self.rect,
            source: self.source.clone(),
            view: self.view.clone(),
            tabs: self.tabs.clone(),
            current_page: self.current_page,
            tab: self.tab,
            items: Vec::new(),
            locked: self.locked,
            icon: self.icon.clone(),
            folded: self.folded,
            fold: self.fold,
            animations: self.animations,
            custom: self.custom,
            look: self.look.clone(),
            legacy_opacity: self.legacy_opacity,
            legacy_tint: self.legacy_tint,
            legacy_text: self.legacy_text,
            legacy_icon_size: self.legacy_icon_size,
            title_height: self.title_height,
            user_sized: self.user_sized,
            privacy: self.privacy,
            exclude_capture: self.exclude_capture,
            never_hide: self.never_hide,
            items_revision: self.items_revision,
        }
    }

    /// What decides which entries this lens lists and in what order at `now`
    /// (seconds since the Unix epoch), or `None` for a normal space. The
    /// rules change with `now` only when a "Modified" window is set, and then
    /// once every `MODIFIED_WINDOW_STEP_SECS`.
    pub fn lens_rules(&self, now: u64) -> Option<crate::lens_build::LensRules> {
        let view = self.folder_view()?;
        Some(crate::lens_build::LensRules {
            show_hidden: view.show_hidden,
            include: view.include.clone(),
            exclude: view.exclude.clone(),
            sort: self.view.sort,
            limit: std::num::NonZeroU32::new(view.limit),
            modified_after: view.modified_after(now),
        })
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    pub fn folded(&self) -> bool {
        self.folded
    }

    pub fn animations(&self) -> Option<Animations> {
        self.animations
    }

    pub fn fold(&self) -> Option<FoldSettings> {
        self.fold
    }

    /// Whether the space's own Privacy mode is on (D34). The session-wide
    /// Privacy mode is the app's, not the space's.
    pub fn privacy(&self) -> bool {
        self.privacy
    }

    /// Whether the space's windows are kept out of screen captures (D34).
    pub fn exclude_capture(&self) -> bool {
        self.exclude_capture
    }

    /// Whether Quick-hide leaves this space showing (D35).
    pub fn never_hide(&self) -> bool {
        self.never_hide
    }

    /// Returns the folded title-bar rectangle for `self`, shrinking horizontally
    /// to `desired_width` when `compact folding` is enabled and a width is given.
    pub fn folded_rect_for_width(&self, desired_width: Option<i32>, shared: FoldSettings) -> Rect {
        let fold = self.fold.unwrap_or(shared);
        match (fold.compact, desired_width) {
            (true, Some(width)) => {
                compact_title_rect(self.rect, self.title_height, width, fold.anchor)
            }
            _ => self.title_bar(),
        }
    }

    pub fn custom(&self) -> bool {
        self.custom
    }

    pub fn look(&self) -> Option<&SpaceLook> {
        self.look.as_ref()
    }

    pub fn user_sized(&self) -> bool {
        self.user_sized
    }

    /// Whether layouts leave the space's size alone, so its items flow to its
    /// width and scroll: the user sized it, or it is a lens that does not
    /// resize to fit.
    pub fn keeps_size(&self) -> bool {
        self.user_sized || self.folder_view().is_some_and(|view| !view.resize_to_fit)
    }

    /// A folder can grow without limit. Only Details has columns to fit
    /// independently of the folder's row count.
    pub fn can_fit(&self) -> bool {
        if self.locked {
            return false;
        }
        match self.source {
            SpaceSource::Folder(_) => self.view.mode == ViewMode::Details,
            SpaceSource::Items => self.keeps_size() || self.view.places_by_order(),
        }
    }

    /// Whether dragging may not rearrange the items: the space holds its sort,
    /// or groups them (D18).
    pub fn order_is_fixed(&self) -> bool {
        self.keeps_sorted() || self.view.group.is_some()
    }

    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn item_mut(&mut self, id: ItemId) -> Option<&mut Item> {
        self.items.iter_mut().find(|item| item.id == id)
    }

    pub fn contains_item(&self, id: ItemId) -> bool {
        self.items.iter().any(|item| item.id == id)
    }

    pub fn push_item(&mut self, item: Item) {
        if !self.contains_item(item.id) {
            self.items.push(item);
        }
    }

    pub(crate) fn remove_item(&mut self, id: ItemId) -> Option<Item> {
        let index = self.items.iter().position(|item| item.id == id)?;
        Some(self.items.remove(index))
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn set_position(&mut self, origin: Point) {
        self.rect = self.rect.with_position(origin);
    }

    /// The space's own look while it is customized; `None` follows the global
    /// settings.
    pub fn active_look(&self) -> Option<&SpaceLook> {
        self.look.as_ref().filter(|_| self.custom)
    }

    /// The theme the space is drawn with.
    pub fn theme<'a>(&'a self, global: &'a Theme) -> &'a Theme {
        self.active_look().map_or(global, |look| &look.theme)
    }

    /// The base grid the space lays out on: `global` with the space's own
    /// spacing while it is customized.
    pub fn grid(&self, global: GridSpec) -> GridSpec {
        self.active_look().map_or(global, |look| look.grid(global))
    }

    /// Drops the per-space overrides read from an older file without applying
    /// them, for files whose values meant something else (config v1).
    pub fn clear_legacy_overrides(&mut self) {
        self.legacy_opacity = default_opacity();
        self.legacy_tint = None;
        self.legacy_text = None;
        self.legacy_icon_size = None;
    }

    /// Converts the per-space overrides of older files (opacity, tint, text,
    /// icon size) into a customized `look` that starts from the global
    /// settings. Opacity becomes the tint opacity it produced, and a tint or
    /// text color turns on custom colors, taking the other color from the
    /// palette shown at the time. Returns whether anything was merged.
    pub fn merge_legacy_overrides(
        &mut self,
        global: &Theme,
        layout: &GridSpec,
        system_dark: bool,
    ) -> bool {
        let opacity = std::mem::replace(&mut self.legacy_opacity, default_opacity());
        let tint = self.legacy_tint.take();
        let text = self.legacy_text.take();
        let icon_size = self.legacy_icon_size.take();
        if opacity == default_opacity() && tint.is_none() && text.is_none() && icon_size.is_none() {
            return false;
        }
        let mut look = SpaceLook::from_global(global, layout);
        if let Some(icon_size) = icon_size {
            look.theme.icon_size = icon_size;
        }
        if opacity != default_opacity() {
            look.theme.tint_opacity =
                ((global.tint_opacity as u32 * opacity as u32 + 127) / 255) as u8;
        }
        if tint.is_some() || text.is_some() {
            let palette = global.palette(system_dark);
            look.theme.custom_colors = true;
            look.theme.tint = tint.unwrap_or(palette.tint).with_alpha(255);
            look.theme.text = text.unwrap_or(palette.title_text);
        }
        self.look = Some(look.clamped());
        self.custom = true;
        true
    }
}

/// Whether two item lists match, ignoring their file facts. A kept-sorted
/// space may list the same items in another order, so it compares them by id.
fn items_match_ignoring_facts(a: &[Item], b: &[Item], sorted: bool) -> bool {
    if a.len() != b.len() {
        return false;
    }
    if sorted {
        let mut a = a.to_vec();
        let mut b = b.to_vec();
        a.sort_by_key(|item| item.id);
        b.sort_by_key(|item| item.id);
        a.iter()
            .zip(&b)
            .all(|(a, b)| item_matches_ignoring_facts(a, b, true))
    } else {
        a.iter()
            .zip(b)
            .all(|(a, b)| item_matches_ignoring_facts(a, b, false))
    }
}

/// Whether two items match, ignoring the file facts a refresh updates and,
/// when `ignore_position`, the position a re-sort moves.
fn item_matches_ignoring_facts(a: &Item, b: &Item, ignore_position: bool) -> bool {
    let Item {
        id,
        path,
        label,
        kind,
        position,
        size: _,
        modified: _,
        created: _,
        compressed: _,
        encrypted: _,
        cloud_status: _,
    } = a;
    let Item {
        id: other_id,
        path: other_path,
        label: other_label,
        kind: other_kind,
        position: other_position,
        size: _,
        modified: _,
        created: _,
        compressed: _,
        encrypted: _,
        cloud_status: _,
    } = b;
    id == other_id
        && path == other_path
        && label == other_label
        && kind == other_kind
        && (ignore_position || position == other_position)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::GAP_RANGE;

    #[test]
    fn a_kept_order_or_a_grouping_fixes_the_order() {
        let mut space = Space::new(SpaceId(1), "F", Rect::new(10, 20, 200, 300));
        assert!(!space.order_is_fixed());
        space.view.keep_sorted = true;
        assert!(space.order_is_fixed());
        space.view.keep_sorted = false;
        space.view.group = Some(crate::view::GroupBy {
            key: crate::item::SortKey::Name,
            descending: false,
        });
        assert!(space.order_is_fixed());
    }

    #[test]
    fn only_a_fit_that_would_do_something_is_offered() {
        let mut space = Space::new(SpaceId(1), "F", Rect::new(10, 20, 200, 300));
        assert!(!space.can_fit(), "an icon view already fits");
        space.user_sized = true;
        assert!(space.can_fit());
        space.user_sized = false;
        space.view = SpaceView::default().with_mode(crate::view::ViewMode::List);
        assert!(space.can_fit(), "an order-placed view fits only when asked");
        space.locked = true;
        assert!(!space.can_fit());
    }

    #[test]
    fn a_look_applies_only_while_customized() {
        let global = Theme::default();
        let grid = GridSpec::default();
        let mut space = Space::new(SpaceId(1), "F", Rect::new(0, 0, 200, 200));
        assert!(space.active_look().is_none());
        assert_eq!(space.theme(&global), &global);

        let mut look = SpaceLook::from_global(&global, &grid);
        look.theme.icon_size = 150;
        look.gap = 2;
        space.look = Some(look);
        assert!(space.active_look().is_none(), "kept but inactive");
        assert_eq!(space.grid(grid), grid);

        space.custom = true;
        assert_eq!(space.theme(&global).icon_size, 150);
        assert_eq!(space.grid(grid).gap, 2);
        assert_eq!(space.grid(grid).cell_width, grid.cell_width);
    }

    #[test]
    fn legacy_overrides_merge_into_a_custom_look() {
        let global = Theme::default();
        let grid = GridSpec::default();
        let mut space = Space::new(SpaceId(1), "Old", Rect::new(0, 0, 200, 200));
        space.legacy_opacity = 51;
        space.legacy_text = Some(Color::rgb(1, 2, 3));
        space.legacy_icon_size = Some(150);
        assert!(space.merge_legacy_overrides(&global, &grid, true));
        assert!(space.custom);
        let look = space.look.as_ref().unwrap();
        assert_eq!(look.theme.icon_size, 150);
        assert_eq!(look.theme.tint_opacity, 8, "40 % at a 51/255 multiplier");
        assert!(look.theme.custom_colors);
        assert_eq!(look.theme.text, Color::rgb(1, 2, 3));
        assert_eq!(look.theme.tint, global.palette(true).tint.with_alpha(255));
        assert!(!space.merge_legacy_overrides(&global, &grid, true), "once");
    }

    #[test]
    fn a_plain_space_merges_nothing() {
        let mut space = Space::new(SpaceId(1), "F", Rect::new(0, 0, 200, 200));
        assert!(!space.merge_legacy_overrides(&Theme::default(), &GridSpec::default(), false));
        assert!(!space.custom && space.look.is_none());
    }

    #[test]
    fn clamped_look_bounds_theme_and_spacing() {
        let look = SpaceLook {
            theme: Theme {
                icon_size: 1,
                overlay_size: 5,
                ..Theme::default()
            },
            gap: 999,
            padding: -10,
            ..SpaceLook::default()
        }
        .clamped();
        assert_eq!(look.theme.icon_size, crate::theme::ICON_SIZE_RANGE.0);
        assert_eq!(look.gap, GAP_RANGE.1);
        assert_eq!(look.padding, GAP_RANGE.0);
    }

    fn item(id: u64) -> Item {
        Item::new(
            ItemId(id),
            format!("C:/Users/me/file{id}.txt"),
            crate::item::ItemFacts::default(),
        )
    }

    #[test]
    fn item_facts_do_not_make_a_space_differ() {
        let mut space = Space::new(SpaceId(1), "Work", Rect::new(0, 0, 200, 200));
        space.items.push(item(1));
        let fact_changes: [fn(&mut Item); 5] = [
            |item| item.size = Some(10),
            |item| item.modified = Some(20),
            |item| item.created = Some(30),
            |item| item.compressed = true,
            |item| item.encrypted = true,
        ];
        for change in fact_changes {
            let mut after = space.clone();
            change(&mut after.items[0]);
            assert!(space.same_ignoring_facts(&after));
        }

        let mut after = space.clone();
        after.items[0].label = "Other".into();
        assert!(!space.same_ignoring_facts(&after), "a label still differs");

        let mut after = space.clone();
        after.title = "Elsewhere".into();
        assert!(!space.same_ignoring_facts(&after), "a title still differs");
    }

    #[test]
    fn a_kept_sorted_space_matches_its_items_in_any_order() {
        let mut a = Space::new(SpaceId(1), "Work", Rect::new(0, 0, 200, 200));
        a.items = vec![item(1), item(2)];
        a.items[0].position = Point::new(0, 0);
        a.items[1].position = Point::new(96, 0);

        let mut b = a.clone();
        b.items.reverse();
        b.items[0].position = Point::new(96, 0);
        b.items[1].position = Point::new(0, 0);
        assert!(
            !a.same_ignoring_facts(&b),
            "a hand-ordered space keeps its order and positions"
        );

        a.view.keep_sorted = true;
        b.view.keep_sorted = true;
        assert!(
            a.same_ignoring_facts(&b),
            "a kept-sorted space matches items by id"
        );
    }

    #[test]
    fn default_tabs_are_omitted_when_a_space_serializes() {
        let mut space = Space::new(SpaceId(1), "Work", Rect::new(0, 0, 200, 200));
        let default_toml = toml::to_string(&space).unwrap();
        assert!(!default_toml.contains("tabs"), "{default_toml}");
        let round_trip: Space = toml::from_str(&default_toml).unwrap();
        assert_eq!(round_trip.tabs, TabSettings::default());

        space.tabs.enabled = true;
        space.current_page = 2;
        let enabled_toml = toml::to_string(&space).unwrap();
        assert!(enabled_toml.contains("tabs"), "{enabled_toml}");
        assert!(enabled_toml.contains("current_page = 2"), "{enabled_toml}");
        let round_trip: Space = toml::from_str(&enabled_toml).unwrap();
        assert_eq!(round_trip.tabs, space.tabs);
        assert_eq!(round_trip.current_page, 2);
    }

    #[test]
    fn privacy_flags_are_off_by_default_omitted_and_round_trip() {
        let mut space = Space::new(SpaceId(1), "Work", Rect::new(0, 0, 200, 200));
        let default_toml = toml::to_string(&space).unwrap();
        assert!(!default_toml.contains("privacy"), "{default_toml}");
        assert!(!default_toml.contains("exclude_capture"), "{default_toml}");
        let round_trip: Space = toml::from_str(&default_toml).unwrap();
        assert!(!round_trip.privacy() && !round_trip.exclude_capture());

        space.privacy = true;
        space.exclude_capture = true;
        let on_toml = toml::to_string(&space).unwrap();
        assert!(on_toml.contains("privacy = true"), "{on_toml}");
        assert!(on_toml.contains("exclude_capture = true"), "{on_toml}");
        let round_trip: Space = toml::from_str(&on_toml).unwrap();
        assert_eq!(round_trip, space);
        assert!(round_trip.undo_snapshot().privacy());
    }

    #[test]
    fn never_hide_is_off_by_default_omitted_and_round_trips() {
        let mut space = Space::new(SpaceId(1), "Work", Rect::new(0, 0, 200, 200));
        let default_toml = toml::to_string(&space).unwrap();
        assert!(!default_toml.contains("never_hide"), "{default_toml}");
        let round_trip: Space = toml::from_str(&default_toml).unwrap();
        assert!(!round_trip.never_hide());

        space.never_hide = true;
        let on_toml = toml::to_string(&space).unwrap();
        assert!(on_toml.contains("never_hide = true"), "{on_toml}");
        let round_trip: Space = toml::from_str(&on_toml).unwrap();
        assert_eq!(round_trip, space);
        assert!(round_trip.undo_snapshot().never_hide());

        let mut lens = space.clone();
        lens.source = SpaceSource::Folder(crate::source::FolderView {
            path: "C:/Temp".into(),
            ..Default::default()
        });
        assert!(
            lens.undo_snapshot().never_hide(),
            "a lens's snapshot keeps it"
        );
        let mut hides = space.clone();
        hides.never_hide = false;
        assert!(
            !space.same_ignoring_facts(&hides),
            "undo sees the flag change"
        );
    }
}
