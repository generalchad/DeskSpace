//! Transient per-space view state and cached groupings.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use plinth_core::grouping::{Grouping, LocalDay};
use plinth_core::{FilterProjection, GroupBy, SpaceId};

/// Per-space view state that is not persisted, keyed by `SpaceId`.
#[derive(Debug, Default)]
pub(crate) struct ViewCache {
    /// Scroll offset in pixels. May exceed the current maximum after a
    /// resize, so the app reads it through `App::scroll_of`, which clamps.
    scroll: HashMap<SpaceId, i32>,
    /// Sideways offset of a Details header in pixels. May exceed the current
    /// maximum after a resize, so the scene reads it through
    /// `details_max_scroll`, which clamps.
    scroll_x: HashMap<SpaceId, i32>,
    /// Replaced with each scene so pointer moves need no layout or column measurement.
    pub(in crate::app) scroll_bars: HashMap<SpaceId, crate::scene::ScrollBars>,
    /// Each space's icon factor at its last re-flow: a fixed view's factor,
    /// or `App::icon_scale`'s, without DPI. A change to it can keep the
    /// space's size first (`App::keep_size_on_zoom`).
    icon_scales: HashMap<SpaceId, f32>,
    /// A grouped space's display order, until what it was made from changes.
    pub(super) groupings: HashMap<SpaceId, CachedGrouping>,
    /// The names of each space's folded groups, for the session (D18).
    pub(super) folded_groups: HashMap<SpaceId, HashSet<String>>,
}

/// A display order and the key of what it was made from.
#[derive(Debug)]
pub(super) struct CachedGrouping {
    pub(super) key: GroupingKey,
    pub(super) grouping: Arc<Grouping>,
}

/// Everything a cached `Grouping` depends on. Checked in O(1) on every
/// repaint without walking the space's items: item, fact, and order
/// mutations bump `Space::items_revision`.
#[derive(Debug, Clone)]
pub(super) struct GroupingKey {
    items_revision: u64,
    group: GroupBy,
    today_midnight: u64,
    folded: HashSet<String>,
    filter: Option<Arc<FilterProjection>>,
}

impl GroupingKey {
    pub(super) fn new(
        items_revision: u64,
        group: GroupBy,
        today: LocalDay,
        folded: &HashSet<String>,
        filter: Option<Arc<FilterProjection>>,
    ) -> Self {
        Self {
            items_revision,
            group,
            today_midnight: today.midnight,
            folded: folded.clone(),
            filter,
        }
    }

    pub(super) fn matches(
        &self,
        items_revision: u64,
        group: GroupBy,
        today: LocalDay,
        folded: &HashSet<String>,
        filter: Option<&Arc<FilterProjection>>,
    ) -> bool {
        self.items_revision == items_revision
            && self.group == group
            && self.today_midnight == today.midnight
            && self.folded == *folded
            && match (&self.filter, filter) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl ViewCache {
    /// The display order of a grouped space, once `App::sync_grouping` has made
    /// one.
    pub(in crate::app) fn grouping(&self, id: SpaceId) -> Option<Arc<Grouping>> {
        self.groupings
            .get(&id)
            .map(|cached| Arc::clone(&cached.grouping))
    }

    /// Folds group `name` of space `id` if it is open, or opens it.
    pub(in crate::app) fn toggle_group(&mut self, id: SpaceId, name: &str) {
        let folded = self.folded_groups.entry(id).or_default();
        if !folded.remove(name) {
            folded.insert(name.to_owned());
        }
    }

    /// The stored scroll offset, unclamped; 0 when never scrolled.
    pub(in crate::app) fn scroll_of(&self, id: SpaceId) -> i32 {
        self.scroll.get(&id).copied().unwrap_or(0)
    }

    pub(in crate::app) fn set_scroll(&mut self, id: SpaceId, px: i32) {
        self.scroll.insert(id, px);
    }

    /// The stored sideways offset, unclamped; 0 when never scrolled.
    pub(in crate::app) fn scroll_x_of(&self, id: SpaceId) -> i32 {
        self.scroll_x.get(&id).copied().unwrap_or(0)
    }

    pub(in crate::app) fn set_scroll_x(&mut self, id: SpaceId, px: i32) {
        self.scroll_x.insert(id, px);
    }

    /// Whether moving a scroll bar changed its offset.
    pub(in crate::app) fn scroll_to(
        &mut self,
        id: SpaceId,
        target: crate::scene::ScrollTarget,
        px: i32,
    ) -> bool {
        let offsets = match target {
            crate::scene::ScrollTarget::View(_) => &mut self.scroll,
            crate::scene::ScrollTarget::DetailsColumns => &mut self.scroll_x,
        };
        offsets.insert(id, px).unwrap_or_default() != px
    }

    /// Records `id`'s icon factor and returns the one from its last re-flow.
    pub(super) fn record_icon_scale(&mut self, id: SpaceId, factor: f32) -> Option<f32> {
        self.icon_scales.insert(id, factor)
    }

    /// Drops everything kept for a deleted space.
    pub(in crate::app) fn forget(&mut self, id: SpaceId) {
        self.groupings.remove(&id);
        self.folded_groups.remove(&id);
        self.scroll.remove(&id);
        self.scroll_x.remove(&id);
        self.scroll_bars.remove(&id);
        self.icon_scales.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use plinth_core::SpaceView;

    use super::*;

    #[test]
    fn the_key_notices_everything_a_grouping_reads() {
        let group = GroupBy {
            key: plinth_core::SortKey::Name,
            descending: false,
        };
        let today = LocalDay {
            year: 2026,
            month: 10,
            day: 31,
            weekday: 6,
            midnight: 1_000,
        };
        let none = HashSet::new();
        let folded: HashSet<String> = ["A - H".to_owned()].into();
        let proj_a = Arc::new(FilterProjection::from_matches(2, |i| i == 0));
        let proj_b = Arc::new(FilterProjection::from_matches(2, |i| i == 0));

        let base = GroupingKey::new(1, group, today, &none, None);
        assert!(base.matches(1, group, today, &none, None));
        assert!(!base.matches(2, group, today, &none, None));
        assert!(!base.matches(
            1,
            GroupBy {
                descending: true,
                ..group
            },
            today,
            &none,
            None,
        ));
        assert!(!base.matches(
            1,
            group,
            LocalDay {
                midnight: 2_000,
                ..today
            },
            &none,
            None,
        ));
        assert!(!base.matches(1, group, today, &folded, None));
        assert!(!base.matches(1, group, today, &none, Some(&proj_a)));

        let with_filter = GroupingKey::new(1, group, today, &none, Some(Arc::clone(&proj_a)));
        assert!(with_filter.matches(1, group, today, &none, Some(&proj_a)));
        assert!(!with_filter.matches(1, group, today, &none, None));
        assert!(!with_filter.matches(1, group, today, &none, Some(&proj_b)));
    }

    #[test]
    fn view_cache_forgets_a_deleted_space() {
        let mut cache = ViewCache::default();
        let id = SpaceId(1);
        assert_eq!(cache.scroll_of(id), 0);
        assert_eq!(cache.scroll_x_of(id), 0);
        cache.set_scroll(id, 40);
        cache.set_scroll_x(id, 25);
        cache
            .scroll_bars
            .insert(id, crate::scene::ScrollBars::default());
        assert_eq!(cache.record_icon_scale(id, 1.0), None);
        assert_eq!(cache.record_icon_scale(id, 1.5), Some(1.0));
        assert_eq!(cache.scroll_of(id), 40);
        assert_eq!(cache.scroll_x_of(id), 25);

        cache.forget(id);
        assert!(!cache.scroll_bars.contains_key(&id));
        assert_eq!(cache.scroll_of(id), 0);
        assert_eq!(cache.scroll_x_of(id), 0);
        assert_eq!(cache.record_icon_scale(id, 1.5), None, "no stale factor");
    }

    #[test]
    fn a_sideways_offset_clamps_and_grows_back_to_what_was_stored() {
        use plinth_core::{Column, ColumnSpec};

        let view = SpaceView {
            columns: ColumnSpec::sanitize(vec![
                ColumnSpec {
                    id: Column::Name,
                    width: None,
                },
                ColumnSpec {
                    id: Column::Modified,
                    width: Some(400),
                },
            ]),
            ..SpaceView::default()
        }
        .with_name_held(Some(300));
        let mut cache = ViewCache::default();
        let id = SpaceId(1);
        cache.set_scroll_x(id, 300);

        // The columns span 700. In 500 the most they scroll is 200, so the
        // stored 300 is clamped there.
        let narrow =
            crate::scene::details_columns(&view, 500, 0, cache.scroll_x_of(id), 24, 1.0, false);
        assert_eq!(narrow.last().unwrap().rect.right(), 500);
        assert_eq!(cache.scroll_x_of(id), 300, "the stored value keeps");

        // Back in 200 the limit is 500, so the stored 300 shows again, and
        // the offset never grows past what was stored.
        let wide =
            crate::scene::details_columns(&view, 200, 0, cache.scroll_x_of(id), 24, 1.0, false);
        assert_eq!(wide.last().unwrap().rect.right(), 400);
    }
}
