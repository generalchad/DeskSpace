use serde::{Deserialize, Serialize, Serializer};

use crate::geometry::{Point, Rect, Size};
use crate::icon::SpaceIcon;
use crate::id::{ItemId, SpaceId};
use crate::item::Item;
use crate::layout::{GAP_RANGE, GridSpec};
use crate::source::SpaceSource;
use crate::tabs::{TabOrientation, TabSettings};
use crate::theme::{Color, Theme};
use crate::view::SpaceView;

pub const DEFAULT_TITLE_HEIGHT: i32 = 28;
/// Explorer's status bar height at 100 %, in pixels. Provisional until the
/// status bar's on-screen check measures Explorer's own; it scales with the title bar.
pub const STATUS_BAR_HEIGHT: i32 = 24;

/// A space's own look: every look-related setting (the theme, plus the grid's
/// icon spacing and edge padding). It starts as a copy of the global settings
/// when the space is first customized. `theme.ui_mode` is not used: the
/// settings window and menus follow the global setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpaceLook {
    /// The space's own copy of the whole theme; its `ui_mode` is unused.
    pub theme: Theme,
    /// Icon spacing (`GridSpec::gap`).
    pub gap: i32,
    /// Edge padding (`GridSpec::padding`).
    pub padding: i32,
}

impl Default for SpaceLook {
    fn default() -> Self {
        Self::from_global(&Theme::default(), &GridSpec::default())
    }
}

impl SpaceLook {
    /// A look that matches the global settings.
    pub fn from_global(theme: &Theme, layout: &GridSpec) -> Self {
        Self {
            theme: theme.clone(),
            gap: layout.gap,
            padding: layout.padding,
        }
    }

    /// `layout` with this look's spacing.
    pub fn grid(&self, layout: GridSpec) -> GridSpec {
        GridSpec {
            gap: self.gap,
            padding: self.padding,
            ..layout
        }
    }

    /// The look with every ranged value inside its bounds.
    pub fn clamped(mut self) -> Self {
        self.theme = self.theme.clamped();
        self.gap = self.gap.clamp(GAP_RANGE.0, GAP_RANGE.1);
        self.padding = self.padding.clamp(GAP_RANGE.0, GAP_RANGE.1);
        self
    }
}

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
    custom: bool,
    title_height: i32,
    user_sized: bool,
    /// Shown left of the title. A reference, resolved when drawn.
    #[serde(skip_serializing_if = "SpaceIcon::is_none")]
    icon: SpaceIcon,
    #[serde(skip_serializing_if = "SpaceView::is_default")]
    view: SpaceView,
    #[serde(skip_serializing_if = "TabSettings::is_default")]
    tabs: TabSettings,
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
            custom: self.custom,
            title_height: self.title_height,
            user_sized: self.user_sized,
            icon: self.icon.clone(),
            view: self.view.clone(),
            tabs: self.tabs.clone(),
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
            items: Vec::new(),
            locked: false,
            icon: SpaceIcon::None,
            folded: false,
            custom: false,
            look: None,
            legacy_opacity: default_opacity(),
            legacy_tint: None,
            legacy_text: None,
            legacy_icon_size: None,
            title_height: default_title_height(),
            user_sized: false,
            items_revision: Revision::default(),
        }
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
            items,
            locked,
            icon,
            folded,
            custom,
            look,
            legacy_opacity,
            legacy_tint,
            legacy_text,
            legacy_icon_size,
            title_height,
            user_sized,
            items_revision: _,
        } = self;
        let Self {
            id: other_id,
            title: other_title,
            rect: other_rect,
            source: other_source,
            view: other_view,
            tabs: other_tabs,
            items: other_items,
            locked: other_locked,
            icon: other_icon,
            folded: other_folded,
            custom: other_custom,
            look: other_look,
            legacy_opacity: other_legacy_opacity,
            legacy_tint: other_legacy_tint,
            legacy_text: other_legacy_text,
            legacy_icon_size: other_legacy_icon_size,
            title_height: other_title_height,
            user_sized: other_user_sized,
            items_revision: _,
        } = other;
        id == other_id
            && title == other_title
            && rect == other_rect
            && source == other_source
            && view == other_view
            && tabs == other_tabs
            && locked == other_locked
            && icon == other_icon
            && folded == other_folded
            && custom == other_custom
            && look == other_look
            && legacy_opacity == other_legacy_opacity
            && legacy_tint == other_legacy_tint
            && legacy_text == other_legacy_text
            && legacy_icon_size == other_legacy_icon_size
            && title_height == other_title_height
            && user_sized == other_user_sized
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
            items: Vec::new(),
            locked: self.locked,
            icon: self.icon.clone(),
            folded: self.folded,
            custom: self.custom,
            look: self.look.clone(),
            legacy_opacity: self.legacy_opacity,
            legacy_tint: self.legacy_tint,
            legacy_text: self.legacy_text,
            legacy_icon_size: self.legacy_icon_size,
            title_height: self.title_height,
            user_sized: self.user_sized,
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

    pub fn title_bar(&self) -> Rect {
        Rect::new(self.rect.x, self.rect.y, self.rect.width, self.title_height)
    }

    /// The area the space occupies on screen: only the title bar while rolled up.
    pub fn visible_rect(&self) -> Rect {
        if self.folded {
            self.title_bar()
        } else {
            self.rect
        }
    }

    pub fn content_rect(&self) -> Rect {
        if self.folded {
            return Rect::new(
                self.rect.x,
                self.rect.y + self.title_height,
                self.rect.width,
                0,
            );
        }
        let mut x = self.rect.x;
        let mut y = self.rect.y + self.title_height;
        let mut width = self.rect.width.max(0);
        let mut height = (self.rect.height - self.title_height - self.status_bar_height()).max(0);
        if let Some(strip) = self.tab_strip_rect() {
            match self.tabs.orientation {
                TabOrientation::Top => {
                    y += strip.height;
                    height = (height - strip.height).max(0);
                }
                TabOrientation::Bottom => {
                    height = (height - strip.height).max(0);
                }
                TabOrientation::Left => {
                    x += strip.width;
                    width = (width - strip.width).max(0);
                }
                TabOrientation::Right => {
                    width = (width - strip.width).max(0);
                }
            }
        }
        Rect::new(x, y, width, height)
    }

    /// The tab strip's thickness, scaled with the title bar (so a zoom leaves it
    /// alone), or 0 while disabled or folded.
    pub fn tab_strip_size(&self) -> i32 {
        if self.folded {
            return 0;
        }
        self.unfolded_tab_strip_size()
    }

    /// The tab strip's thickness once the space is open, folded or not.
    pub(crate) fn unfolded_tab_strip_size(&self) -> i32 {
        if !self.tabs.enabled {
            return 0;
        }
        (self.tabs.size as f32 * self.title_height as f32 / DEFAULT_TITLE_HEIGHT as f32).round()
            as i32
    }

    pub(crate) fn unfolded_tab_chrome_width(&self) -> i32 {
        if self.tabs.orientation.is_vertical() {
            self.unfolded_tab_strip_size()
        } else {
            0
        }
    }

    pub(crate) fn unfolded_tab_chrome_height(&self) -> i32 {
        if self.tabs.orientation.is_vertical() {
            0
        } else {
            self.unfolded_tab_strip_size()
        }
    }

    pub(crate) fn unfolded_chrome(&self) -> Size {
        Size::new(
            self.unfolded_tab_chrome_width(),
            self.title_height
                + self.unfolded_status_bar_height()
                + self.unfolded_tab_chrome_height(),
        )
    }

    /// Area occupied by the per-space tab strip in desktop coordinates, or `None`
    /// while disabled, folded, or collapsed to zero area.
    pub fn tab_strip_rect(&self) -> Option<Rect> {
        if !self.tabs.enabled || self.folded || self.rect.width <= 0 {
            return None;
        }
        let body_y = self.rect.y + self.title_height;
        let body_h = (self.rect.height - self.title_height - self.status_bar_height()).max(0);
        if body_h == 0 {
            return None;
        }
        let strip = self.tab_strip_size().max(0);
        match self.tabs.orientation {
            TabOrientation::Top => {
                let h = strip.min(body_h);
                Some(Rect::new(self.rect.x, body_y, self.rect.width, h))
            }
            TabOrientation::Bottom => {
                let h = strip.min(body_h);
                Some(Rect::new(
                    self.rect.x,
                    body_y + body_h - h,
                    self.rect.width,
                    h,
                ))
            }
            TabOrientation::Left => {
                let w = strip.min(self.rect.width);
                Some(Rect::new(self.rect.x, body_y, w, body_h))
            }
            TabOrientation::Right => {
                let w = strip.min(self.rect.width);
                Some(Rect::new(
                    self.rect.x + self.rect.width - w,
                    body_y,
                    w,
                    body_h,
                ))
            }
        }
    }

    /// The status bar's height, scaled with the title bar (so a zoom leaves it
    /// alone), or 0 while the view hides it or the space is folded.
    pub fn status_bar_height(&self) -> i32 {
        if self.folded {
            return 0;
        }
        self.unfolded_status_bar_height()
    }

    /// The status bar's height once the space is open, folded or not, for
    /// sizing a space that may be unfolded later.
    pub(crate) fn unfolded_status_bar_height(&self) -> i32 {
        if !self.view.status_bar {
            return 0;
        }
        (STATUS_BAR_HEIGHT as f32 * self.title_height as f32 / DEFAULT_TITLE_HEIGHT as f32).round()
            as i32
    }

    /// Whether Fit to contents would do anything: an icon view already fits a
    /// space that does not keep its size, while a view that places items by
    /// order fits only when asked, so it can always be asked again.
    pub fn can_fit(&self) -> bool {
        !self.locked && (self.keeps_size() || self.view.places_by_order())
    }

    /// Whether dragging may not rearrange the items: the space holds its sort,
    /// or groups them (D18).
    pub fn order_is_fixed(&self) -> bool {
        self.keeps_sorted() || self.view.group.is_some()
    }

    /// The edges a resize grabbed at `point` would move. Corners are wider
    /// than `border` so they are easy to hit. Locked and folded spaces
    /// cannot be resized.
    pub fn resize_edges_at(&self, point: Point, border: i32) -> ResizeEdges {
        if self.locked || self.folded || !self.rect.contains(point) {
            return ResizeEdges::NONE;
        }
        let corner = border * 2;
        let from_left = point.x - self.rect.x;
        let from_right = self.rect.right() - 1 - point.x;
        let from_top = point.y - self.rect.y;
        let from_bottom = self.rect.bottom() - 1 - point.y;
        let near_vertical_edge = from_left < corner || from_right < corner;
        let near_horizontal_edge = from_top < corner || from_bottom < corner;
        ResizeEdges {
            left: from_left < border || (from_left < corner && near_horizontal_edge),
            right: from_right < border || (from_right < corner && near_horizontal_edge),
            top: from_top < border || (from_top < corner && near_vertical_edge),
            bottom: from_bottom < border || (from_bottom < corner && near_vertical_edge),
        }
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

    #[test]
    fn folded_space_collapses_to_title_bar() {
        let mut space = Space::new(SpaceId(1), "F", Rect::new(10, 20, 200, 300));
        assert_eq!(space.visible_rect(), space.rect);
        space.folded = true;
        assert_eq!(
            space.visible_rect(),
            Rect::new(10, 20, 200, DEFAULT_TITLE_HEIGHT)
        );
        assert!(space.content_rect().is_empty());
    }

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
    fn a_status_bar_can_shrink_the_content_area() {
        let mut space = Space::new(SpaceId(1), "Work", Rect::new(0, 0, 200, 200));
        let full = space.content_rect();
        space.view = crate::SpaceView {
            status_bar: true,
            ..crate::SpaceView::default()
        };
        let with_bar = space.content_rect();
        assert_eq!(full.height - with_bar.height, space.status_bar_height());
        assert!(space.status_bar_height() > 0);
        space.folded = true;
        assert_eq!(space.status_bar_height(), 0, "folded hides the bar");
        assert_eq!(space.content_rect().height, 0);
    }

    #[test]
    fn resize_edges_cover_borders_and_wider_corners() {
        let space = Space::new(SpaceId(1), "F", Rect::new(100, 100, 200, 200));
        let edges = |x, y| space.resize_edges_at(Point::new(x, y), 6);
        assert_eq!(edges(200, 200), ResizeEdges::NONE);
        assert!(edges(101, 200).left && !edges(101, 200).top);
        assert!(edges(299, 200).right);
        assert!(edges(200, 299).bottom);
        let corner = edges(290, 297);
        assert!(corner.right && corner.bottom && !corner.left && !corner.top);
        let mut locked = space.clone();
        locked.locked = true;
        assert!(!locked.resize_edges_at(Point::new(101, 200), 6).any());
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
    fn tab_strip_shrinks_content_rect_along_its_chosen_edge() {
        let mut space = Space::new(SpaceId(1), "Tabs", Rect::new(100, 50, 300, 200));
        space.view.status_bar = true;
        let full = space.content_rect();
        assert_eq!(space.tab_strip_rect(), None);

        let bar_h = space.status_bar_height();
        let body_y = 50 + DEFAULT_TITLE_HEIGHT;
        let body_h = 200 - DEFAULT_TITLE_HEIGHT - bar_h;
        assert_eq!(full, Rect::new(100, body_y, 300, body_h));

        for (orientation, expected_strip, expected_content) in [
            (
                TabOrientation::Top,
                Rect::new(100, body_y, 300, 30),
                Rect::new(100, body_y + 30, 300, body_h - 30),
            ),
            (
                TabOrientation::Bottom,
                Rect::new(100, body_y + body_h - 30, 300, 30),
                Rect::new(100, body_y, 300, body_h - 30),
            ),
            (
                TabOrientation::Left,
                Rect::new(100, body_y, 30, body_h),
                Rect::new(130, body_y, 270, body_h),
            ),
            (
                TabOrientation::Right,
                Rect::new(370, body_y, 30, body_h),
                Rect::new(100, body_y, 270, body_h),
            ),
        ] {
            space.tabs = TabSettings {
                enabled: true,
                size: 30,
                orientation,
            };
            assert_eq!(
                space.tab_strip_rect(),
                Some(expected_strip),
                "{orientation:?}"
            );
            assert_eq!(space.content_rect(), expected_content, "{orientation:?}");
        }

        space.folded = true;
        assert_eq!(space.tab_strip_size(), 0);
        assert_eq!(space.tab_strip_rect(), None);
    }

    #[test]
    fn default_tabs_are_omitted_when_a_space_serializes() {
        let mut space = Space::new(SpaceId(1), "Work", Rect::new(0, 0, 200, 200));
        let default_toml = toml::to_string(&space).unwrap();
        assert!(!default_toml.contains("tabs"), "{default_toml}");
        let round_trip: Space = toml::from_str(&default_toml).unwrap();
        assert_eq!(round_trip.tabs, TabSettings::default());

        space.tabs.enabled = true;
        let enabled_toml = toml::to_string(&space).unwrap();
        assert!(enabled_toml.contains("tabs"), "{enabled_toml}");
        let round_trip: Space = toml::from_str(&enabled_toml).unwrap();
        assert_eq!(round_trip.tabs, space.tabs);
    }
}
