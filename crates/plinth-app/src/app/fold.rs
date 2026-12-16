//! Runtime state and timing for Fold open modes, compact folded pills, and
//! drag-over temporary unfolding (ROADMAP D36).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use plinth_core::animation::Kind;
use plinth_core::fold::FoldOpenMode;
use plinth_core::geometry::Rect;
use plinth_core::{Command, Desktop, Space, SpaceId};
use plinth_platform::{Ui, Way, space_dpi};

use crate::scene::{browse_title, compact_folded_width};

use super::drag::Drag;
use super::effect::Effect;
use super::{App, Surface, Timer};

/// Grace period after leaving a temporarily unfolded space before re-folding.
pub(super) const FOLD_LEAVE_GRACE_MS: u64 = 400;
/// Delay before an accepted OLE drag hovering over a folded space opens it.
pub(super) const FOLD_DRAG_OPEN_MS: u64 = 400;
pub(super) const FOLD_TIMER_MIN_MS: u32 = 16;

/// Actions due on a `Timer::FoldTick` wakeup.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct FoldTickActions {
    pub(super) to_temp_unfold: Vec<SpaceId>,
    pub(super) to_temp_refold: Vec<SpaceId>,
    pub(super) to_idle_fold: Vec<SpaceId>,
}

impl FoldTickActions {
    pub(super) fn is_empty(&self) -> bool {
        self.to_temp_unfold.is_empty()
            && self.to_temp_refold.is_empty()
            && self.to_idle_fold.is_empty()
    }
}

#[derive(Debug, Clone)]
struct MeasuredTitle {
    title: String,
    dpi: u32,
    width: i32,
    has_icon: bool,
}

/// Session-only fold runtime state (D36): temporary opens, delay timers,
/// title-bar hover state, and measured title-width cache for compact pills.
#[derive(Debug, Default)]
pub(super) struct FoldRuntime {
    pub(super) temp_unfolded: HashSet<SpaceId>,
    pending_hover: Option<(SpaceId, Instant)>,
    pending_leave: HashMap<SpaceId, Instant>,
    pending_drag_open: Option<(SpaceId, Instant)>,
    last_activity: HashMap<SpaceId, Instant>,
    pub(super) title_hovered: Option<SpaceId>,
    pub(super) fold_button_hovered: Option<SpaceId>,
    menu_open: bool,
    measured_titles: HashMap<SpaceId, MeasuredTitle>,
}

impl FoldRuntime {
    pub(super) fn is_temp_unfolded(&self, id: SpaceId) -> bool {
        self.temp_unfolded.contains(&id)
    }

    pub(super) fn set_menu_open(&mut self, open: bool) {
        self.menu_open = open;
    }

    pub(super) fn invalidate_title(&mut self, id: SpaceId) {
        self.measured_titles.remove(&id);
    }

    pub(super) fn cached_title(&self, id: SpaceId, title: &str, dpi: u32) -> Option<(i32, bool)> {
        self.measured_titles
            .get(&id)
            .filter(|entry| entry.title == title && entry.dpi == dpi)
            .map(|entry| (entry.width, entry.has_icon))
    }

    pub(super) fn cache_title(
        &mut self,
        id: SpaceId,
        title: String,
        dpi: u32,
        width: i32,
        has_icon: bool,
    ) {
        self.measured_titles.insert(
            id,
            MeasuredTitle {
                title,
                dpi,
                width,
                has_icon,
            },
        );
    }

    pub(super) fn clear_space(&mut self, id: SpaceId) {
        self.temp_unfolded.remove(&id);
        if self.pending_hover.is_some_and(|(owner, _)| owner == id) {
            self.pending_hover = None;
        }
        self.pending_leave.remove(&id);
        if self.pending_drag_open.is_some_and(|(owner, _)| owner == id) {
            self.pending_drag_open = None;
        }
        self.last_activity.remove(&id);
        if self.title_hovered == Some(id) {
            self.title_hovered = None;
        }
        if self.fold_button_hovered == Some(id) {
            self.fold_button_hovered = None;
        }
    }

    pub(super) fn clear_hover_for(&mut self, id: SpaceId) -> bool {
        let mut changed = false;
        if self.title_hovered == Some(id) {
            self.title_hovered = None;
            changed = true;
        }
        if self.fold_button_hovered == Some(id) {
            self.fold_button_hovered = None;
            changed = true;
        }
        if self.pending_hover.is_some_and(|(owner, _)| owner == id) {
            self.pending_hover = None;
        }
        changed
    }

    /// Arms hover-to-open for `id`. Returns `true` when `delay_ms == 0` so the
    /// caller unfolds immediately without waiting on a timer.
    pub(super) fn schedule_hover(&mut self, id: SpaceId, delay_ms: u16, now: Instant) -> bool {
        if delay_ms == 0 {
            self.pending_hover = None;
            return true;
        }
        if self.pending_hover.is_some_and(|(owner, _)| owner == id) {
            return false;
        }
        self.pending_hover = Some((id, now + Duration::from_millis(u64::from(delay_ms))));
        false
    }

    pub(super) fn schedule_drag_open(&mut self, id: SpaceId, now: Instant) {
        if self.pending_drag_open.is_some_and(|(owner, _)| owner == id) {
            return;
        }
        self.pending_drag_open = Some((id, now + Duration::from_millis(FOLD_DRAG_OPEN_MS)));
    }

    pub(super) fn cancel_drag_open(&mut self, id: SpaceId) {
        if self.pending_drag_open.is_some_and(|(owner, _)| owner == id) {
            self.pending_drag_open = None;
        }
    }

    pub(super) fn schedule_leave(&mut self, id: SpaceId, now: Instant) {
        self.pending_leave
            .insert(id, now + Duration::from_millis(FOLD_LEAVE_GRACE_MS));
    }

    pub(super) fn cancel_leave(&mut self, id: SpaceId) {
        self.pending_leave.remove(&id);
    }

    pub(super) fn touch_activity(&mut self, id: SpaceId, now: Instant) {
        self.last_activity.insert(id, now);
    }

    /// Seeds idle timestamps for any open space whose `idle_fold_secs > 0`
    /// lacks one yet, and drops stale entries for closed or removed spaces.
    fn sync_idle_anchors(
        &mut self,
        desktop: &Desktop,
        shared: plinth_core::fold::FoldSettings,
        now: Instant,
    ) {
        let mut active = HashSet::new();
        for space in desktop.spaces() {
            if space.is_hidden_tab() {
                continue;
            }
            let visually_open = !space.folded() || self.temp_unfolded.contains(&space.id);
            if visually_open && space.fold().unwrap_or(shared).idle_fold_secs > 0 {
                active.insert(space.id);
                self.last_activity.entry(space.id).or_insert(now);
            }
        }
        self.last_activity.retain(|id, _| active.contains(id));
    }

    pub(super) fn next_deadline(
        &self,
        desktop: &Desktop,
        shared: plinth_core::fold::FoldSettings,
        now: Instant,
        paused: impl Fn(SpaceId) -> bool,
    ) -> Option<Instant> {
        let mut earliest: Option<Instant> = None;
        let mut consider = |candidate: Instant| {
            earliest = Some(match earliest {
                Some(current) => current.min(candidate),
                None => candidate,
            });
        };
        if let Some((_, deadline)) = self.pending_hover {
            consider(deadline);
        }
        if let Some((_, deadline)) = self.pending_drag_open {
            consider(deadline);
        }
        for (id, deadline) in &self.pending_leave {
            if self.temp_unfolded.contains(id) && !paused(*id) && !self.menu_open {
                consider(*deadline);
            }
        }
        for space in desktop.spaces() {
            if space.is_hidden_tab() {
                continue;
            }
            let visually_open = !space.folded() || self.temp_unfolded.contains(&space.id);
            if !visually_open
                || space.fold().unwrap_or(shared).idle_fold_secs == 0
                || self.menu_open
                || self.pending_drag_open.is_some()
                || paused(space.id)
            {
                continue;
            }
            let base = self.last_activity.get(&space.id).copied().unwrap_or(now);
            consider(
                base + Duration::from_secs(u64::from(
                    space.fold().unwrap_or(shared).idle_fold_secs,
                )),
            );
        }
        earliest
    }

    pub(super) fn due_actions(
        &mut self,
        desktop: &Desktop,
        shared: plinth_core::fold::FoldSettings,
        now: Instant,
        paused: impl Fn(SpaceId) -> bool,
    ) -> FoldTickActions {
        let mut actions = FoldTickActions::default();
        if let Some((id, deadline)) = self.pending_hover
            && now >= deadline
        {
            self.pending_hover = None;
            if let Some(space) = desktop.space(id)
                && space.folded()
                && !self.temp_unfolded.contains(&id)
                && space.fold().unwrap_or(shared).open_mode == FoldOpenMode::Hover
            {
                actions.to_temp_unfold.push(id);
            }
        }
        if let Some((id, deadline)) = self.pending_drag_open
            && now >= deadline
        {
            self.pending_drag_open = None;
            if let Some(space) = desktop.space(id)
                && space.folded()
                && !self.temp_unfolded.contains(&id)
            {
                actions.to_temp_unfold.push(id);
            }
        }
        let leave_ids: Vec<SpaceId> = self.pending_leave.keys().copied().collect();
        for id in leave_ids {
            let Some(deadline) = self.pending_leave.get(&id).copied() else {
                continue;
            };
            if !self.temp_unfolded.contains(&id) || desktop.space(id).is_none() {
                self.pending_leave.remove(&id);
                continue;
            }
            if self.menu_open || self.pending_drag_open.is_some() || paused(id) {
                continue;
            }
            if now >= deadline {
                self.pending_leave.remove(&id);
                actions.to_temp_refold.push(id);
            }
        }
        for space in desktop.spaces() {
            if space.is_hidden_tab()
                || space.fold().unwrap_or(shared).idle_fold_secs == 0
                || self.menu_open
                || self.pending_drag_open.is_some()
                || paused(space.id)
            {
                continue;
            }
            let is_temp = self.temp_unfolded.contains(&space.id);
            let visually_open = !space.folded() || is_temp;
            if !visually_open {
                continue;
            }
            let Some(&last) = self.last_activity.get(&space.id) else {
                continue;
            };
            if now
                >= last
                    + Duration::from_secs(u64::from(space.fold().unwrap_or(shared).idle_fold_secs))
            {
                if is_temp {
                    if !actions.to_temp_refold.contains(&space.id) {
                        actions.to_temp_refold.push(space.id);
                    }
                } else {
                    actions.to_idle_fold.push(space.id);
                }
            }
        }
        actions
    }
}

fn non_fold_paused(
    edit: &super::rename::EditState,
    filter: &super::filter::FilterBarState,
    pointer: &super::pointer::PointerState,
    id: SpaceId,
) -> bool {
    edit.surface() == Some(Surface::Space(id))
        || filter.is_open(id)
        || !matches!(pointer.drag, Drag::None)
        || pointer.right_press.is_some()
}

impl App {
    pub(super) fn is_effectively_folded(&self, id: SpaceId) -> bool {
        self.config
            .desktop
            .space(id)
            .is_some_and(|space| space.folded() && !self.fold.is_temp_unfolded(id))
    }

    fn effective_title_for(&self, space: &Space) -> String {
        let sub = self.subfolder_of(space.id);
        browse_title(space.title(), &sub)
    }

    pub(super) fn ensure_measured_title(&mut self, ui: &Ui, id: SpaceId) {
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let title = self.effective_title_for(space);
        let dpi = (space_dpi(id.0) * 96.0).round().max(96.0) as u32;
        if self.fold.cached_title(id, &title, dpi).is_some() {
            return;
        }
        let width = ui.measure_title_width(&title, dpi);
        let palette = self.palette_for(id);
        let has_glyph = self
            .space_icons
            .space_icon(space, palette.title_text, space.title_height)
            .is_some();
        let has_icon = has_glyph || space.is_lens() || !space.icon().is_none();
        self.fold.cache_title(id, title, dpi, width, has_icon);
    }

    pub(super) fn effective_visible_rect(&self, space: &Space) -> Rect {
        if !self.is_effectively_folded(space.id) {
            return space.rect();
        }
        if !space
            .fold()
            .unwrap_or(self.config.window.new_space_fold)
            .compact
            || self.is_renaming_title(space.id)
            || space.tab().is_some()
        {
            return space.visible_rect();
        }
        let theme = space.theme(&self.config.theme);
        let title = self.effective_title_for(space);
        let dpi = (space_dpi(space.id.0) * 96.0).round().max(96.0) as u32;
        let (title_width, has_icon) = self.fold.cached_title(space.id, &title, dpi).unwrap_or((
            (title.chars().count() as i32) * 8,
            space.is_lens() || !space.icon().is_none(),
        ));
        let has_back = !self.subfolder_of(space.id).as_os_str().is_empty();
        let width = compact_folded_width(
            title_width,
            space.title_height,
            has_back,
            has_icon,
            theme.fold_button,
            space.locked(),
        );
        space.folded_rect_for_width(Some(width), self.config.window.new_space_fold)
    }

    pub(super) fn effective_title_bar(&self, space: &Space) -> Rect {
        let visible = self.effective_visible_rect(space);
        Rect::new(visible.x, visible.y, visible.width, space.title_height)
    }

    pub(super) fn arm_fold_timer(&mut self, ui: &mut Ui, now: Instant) {
        self.fold
            .sync_idle_anchors(&self.config.desktop, self.config.window.new_space_fold, now);
        let edit = &self.edit;
        let filter = &self.filter;
        let pointer = &self.pointer;
        let deadline = self.fold.next_deadline(
            &self.config.desktop,
            self.config.window.new_space_fold,
            now,
            |id| non_fold_paused(edit, filter, pointer, id),
        );
        match deadline {
            Some(at) => {
                let wait_ms = at
                    .saturating_duration_since(now)
                    .as_millis()
                    .clamp(u128::from(FOLD_TIMER_MIN_MS), u128::from(u32::MAX))
                    as u32;
                Self::set_timer(ui, Timer::FoldTick, wait_ms);
            }
            None => Self::clear_timer(ui, Timer::FoldTick),
        }
    }

    pub(super) fn record_fold_activity(&mut self, ui: &mut Ui, id: SpaceId) {
        if self.config.desktop.space(id).is_some_and(|space| {
            space
                .fold()
                .unwrap_or(self.config.window.new_space_fold)
                .idle_fold_secs
                > 0
        }) {
            let now = Instant::now();
            self.fold.touch_activity(id, now);
            self.arm_fold_timer(ui, now);
        }
    }

    pub(super) fn set_temp_unfolded(&mut self, ui: &mut Ui, id: SpaceId, open: bool) {
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        if !space.folded() {
            self.fold.temp_unfolded.remove(&id);
            return;
        }
        let already = self.fold.is_temp_unfolded(id);
        if already == open {
            return;
        }
        let now = Instant::now();
        if open {
            self.fold.temp_unfolded.insert(id);
            self.fold.cancel_leave(id);
            self.fold.touch_activity(id, now);
        } else {
            self.fold.temp_unfolded.remove(&id);
            self.fold.cancel_leave(id);
            self.filter.remove(id);
            if self.selection.surface == Some(Surface::Space(id)) {
                self.selection.clear();
            }
        }
        self.ensure_measured_title(ui, id);
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        let target = self.effective_visible_rect(space);
        let way = if open { Way::In } else { Way::Out };
        let play = self.space_play(id, Kind::Fold, way);
        ui.fold_space(id.0, target, play);
        self.refresh_space(ui, id);
        self.arm_fold_timer(ui, now);
    }

    pub(super) fn set_folded_persisted(&mut self, ui: &mut Ui, id: SpaceId, folded: bool) {
        self.fold.clear_space(id);
        let Some(space) = self.config.desktop.space(id) else {
            return;
        };
        if space.folded() == folded {
            self.refresh_space(ui, id);
            return;
        }
        if folded && self.selection.surface == Some(Surface::Space(id)) {
            self.selection.clear();
        }
        let label = if folded { "Fold space" } else { "Unfold space" };
        let near = self.space_center(id);
        let effects = self.record_effects(
            label,
            Command::SetFolded { id, folded },
            near,
            vec![Effect::FoldSpace(id)],
        );
        self.run(ui, effects);
        self.arm_fold_timer(ui, Instant::now());
    }

    pub(super) fn on_fold_tick(&mut self, ui: &mut Ui, now: Instant) {
        self.fold
            .sync_idle_anchors(&self.config.desktop, self.config.window.new_space_fold, now);
        let edit = &self.edit;
        let filter = &self.filter;
        let pointer = &self.pointer;
        let actions = self.fold.due_actions(
            &self.config.desktop,
            self.config.window.new_space_fold,
            now,
            |id| non_fold_paused(edit, filter, pointer, id),
        );
        if actions.is_empty() {
            self.arm_fold_timer(ui, now);
            return;
        }
        for id in actions.to_temp_unfold {
            self.set_temp_unfolded(ui, id, true);
        }
        for id in actions.to_temp_refold {
            self.set_temp_unfolded(ui, id, false);
        }
        for id in actions.to_idle_fold {
            self.set_folded_persisted(ui, id, true);
        }
        self.arm_fold_timer(ui, now);
    }
}

#[cfg(test)]
mod tests {
    use plinth_core::fold::{FoldAnchor, FoldSettings};

    use crate::fixtures;

    use super::*;

    #[test]
    fn hover_delay_fires_only_when_elapsed_and_mode_is_hover() {
        let mut desktop = Desktop::new();
        let id = fixtures::create_space(&mut desktop, "S", Rect::new(0, 0, 240, 180));
        fixtures::apply(&mut desktop, Command::SetFolded { id, folded: true });
        fixtures::apply(
            &mut desktop,
            Command::SetSpaceFold {
                id,
                fold: Some(FoldSettings {
                    open_mode: FoldOpenMode::Hover,
                    hover_delay_ms: 250,
                    ..FoldSettings::default()
                }),
            },
        );
        let t0 = Instant::now();
        let mut runtime = FoldRuntime::default();
        assert!(!runtime.schedule_hover(id, 250, t0));
        assert!(
            runtime
                .due_actions(
                    &desktop,
                    FoldSettings::default(),
                    t0 + Duration::from_millis(200),
                    |_| false
                )
                .is_empty()
        );
        let due = runtime.due_actions(
            &desktop,
            FoldSettings::default(),
            t0 + Duration::from_millis(250),
            |_| false,
        );
        assert_eq!(due.to_temp_unfold, vec![id]);
    }

    #[test]
    fn drag_over_opens_folded_space_and_leave_grace_refolds() {
        let mut desktop = Desktop::new();
        let id = fixtures::create_space(&mut desktop, "S", Rect::new(0, 0, 240, 180));
        fixtures::apply(&mut desktop, Command::SetFolded { id, folded: true });
        let t0 = Instant::now();
        let mut runtime = FoldRuntime::default();
        runtime.schedule_drag_open(id, t0);
        assert!(
            runtime
                .due_actions(
                    &desktop,
                    FoldSettings::default(),
                    t0 + Duration::from_millis(300),
                    |_| false
                )
                .is_empty()
        );
        let due = runtime.due_actions(
            &desktop,
            FoldSettings::default(),
            t0 + Duration::from_millis(400),
            |_| false,
        );
        assert_eq!(due.to_temp_unfold, vec![id]);

        runtime.temp_unfolded.insert(id);
        runtime.schedule_leave(id, t0 + Duration::from_millis(500));
        assert!(
            runtime
                .due_actions(
                    &desktop,
                    FoldSettings::default(),
                    t0 + Duration::from_millis(850),
                    |_| false
                )
                .is_empty()
        );
        // Paused while menu/drag active: grace holds off cleanly.
        assert!(
            runtime
                .due_actions(
                    &desktop,
                    FoldSettings::default(),
                    t0 + Duration::from_millis(950),
                    |_| true
                )
                .is_empty()
        );
        let refold = runtime.due_actions(
            &desktop,
            FoldSettings::default(),
            t0 + Duration::from_millis(950),
            |_| false,
        );
        assert_eq!(refold.to_temp_refold, vec![id]);
    }

    #[test]
    fn idle_fold_fires_after_inactivity_for_temp_and_persisted_open() {
        let mut desktop = Desktop::new();
        let open_id = fixtures::create_space(&mut desktop, "Open", Rect::new(0, 0, 240, 180));
        let temp_id = fixtures::create_space(&mut desktop, "Temp", Rect::new(300, 0, 240, 180));
        fixtures::apply(
            &mut desktop,
            Command::SetFolded {
                id: temp_id,
                folded: true,
            },
        );
        let fold = FoldSettings {
            idle_fold_secs: 30,
            ..FoldSettings::default()
        };
        fixtures::apply(
            &mut desktop,
            Command::SetSpaceFold {
                id: open_id,
                fold: Some(fold),
            },
        );
        fixtures::apply(
            &mut desktop,
            Command::SetSpaceFold {
                id: temp_id,
                fold: Some(fold),
            },
        );

        let t0 = Instant::now();
        let mut runtime = FoldRuntime::default();
        runtime.temp_unfolded.insert(temp_id);
        runtime.sync_idle_anchors(&desktop, FoldSettings::default(), t0);
        assert!(
            runtime
                .due_actions(
                    &desktop,
                    FoldSettings::default(),
                    t0 + Duration::from_secs(29),
                    |_| false
                )
                .is_empty()
        );
        let due = runtime.due_actions(
            &desktop,
            FoldSettings::default(),
            t0 + Duration::from_secs(30),
            |_| false,
        );
        assert_eq!(due.to_temp_refold, vec![temp_id]);
        assert_eq!(due.to_idle_fold, vec![open_id]);
    }

    #[test]
    fn compact_folded_rect_respects_anchor_and_expands_when_temp_unfolded() {
        let store = plinth_config::ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(plinth_config::Config::new(), store, false);
        let rect = Rect::new(100, 50, 300, 200);
        let id = fixtures::create_space(&mut app.config.desktop, "Notes", rect);
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetFolded { id, folded: true },
        );
        for anchor in [FoldAnchor::Left, FoldAnchor::Center, FoldAnchor::Right] {
            fixtures::apply(
                &mut app.config.desktop,
                Command::SetSpaceFold {
                    id,
                    fold: Some(FoldSettings {
                        compact: true,
                        anchor,
                        ..FoldSettings::default()
                    }),
                },
            );
            let space = app.config.desktop.space(id).unwrap();
            let eff = app.effective_visible_rect(space);
            assert!(eff.width < rect.width, "compact pill shrinks width");
            assert_eq!(eff.height, space.title_height);
            match anchor {
                FoldAnchor::Left => assert_eq!(eff.x, rect.x),
                FoldAnchor::Center => assert_eq!(eff.x, rect.x + (rect.width - eff.width) / 2),
                FoldAnchor::Right => assert_eq!(eff.right(), rect.right()),
            }
        }
        app.fold.temp_unfolded.insert(id);
        let space = app.config.desktop.space(id).unwrap();
        assert_eq!(app.effective_visible_rect(space), rect);
        assert!(
            app.config.desktop.space(id).unwrap().folded(),
            "temp unfold leaves persisted folded flag untouched"
        );
    }

    #[test]
    fn grouped_spaces_keep_full_folded_width_and_hidden_tabs_skip_idle_fold() {
        let store = plinth_config::ConfigStore::with_path("C:/nowhere/plinth.toml");
        let mut app = App::new(plinth_config::Config::new(), store, false);
        let rect = Rect::new(100, 50, 320, 200);
        let a = fixtures::create_space(&mut app.config.desktop, "A", rect);
        let b = fixtures::create_space(&mut app.config.desktop, "B", Rect::new(500, 50, 280, 200));
        fixtures::apply(
            &mut app.config.desktop,
            Command::MergeSpaces {
                source: b,
                target: a,
                index: 1,
            },
        );
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceFold {
                id: b,
                fold: Some(FoldSettings {
                    compact: true,
                    idle_fold_secs: 20,
                    ..FoldSettings::default()
                }),
            },
        );
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetSpaceFold {
                id: a,
                fold: Some(FoldSettings {
                    compact: true,
                    idle_fold_secs: 20,
                    ..FoldSettings::default()
                }),
            },
        );
        fixtures::apply(
            &mut app.config.desktop,
            Command::SetFolded {
                id: b,
                folded: true,
            },
        );

        let active = app.config.desktop.space(b).unwrap();
        assert_eq!(
            active.visible_rect(),
            Rect::new(100, 50, 320, active.title_height)
        );
        assert_eq!(
            app.effective_visible_rect(active),
            active.visible_rect(),
            "grouped space keeps full bar width for title tabs"
        );

        fixtures::apply(
            &mut app.config.desktop,
            Command::SetFolded {
                id: b,
                folded: false,
            },
        );
        let t0 = Instant::now();
        let mut runtime = FoldRuntime::default();
        runtime.sync_idle_anchors(&app.config.desktop, app.config.window.new_space_fold, t0);
        let due = runtime.due_actions(
            &app.config.desktop,
            app.config.window.new_space_fold,
            t0 + Duration::from_secs(20),
            |_| false,
        );
        assert_eq!(
            due.to_idle_fold,
            vec![b],
            "only active tab triggers idle fold, never hidden tab a"
        );
    }
}
