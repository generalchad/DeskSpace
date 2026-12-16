//! What the pointer is over: its hover, its cursor shape, and its info tip.

use std::time::Instant;

use plinth_core::fold::FoldOpenMode;
use plinth_core::geometry::Point;
use plinth_core::{ItemId, ResizeEdges, SpaceId};
use plinth_platform::{CursorShape, Ui};

use crate::app::Timer;
use crate::app::filter::FilterBarHit;

use super::{App, PointerState, RESIZE_BORDER, Surface};

/// How long the pointer must rest on an item before its info tip appears,
/// matching Explorer's tooltip delay.
const INFO_TIP_DELAY_MS: u32 = 600;

impl PointerState {
    /// The item hovered on `surface`, when that surface owns the hover.
    pub(in crate::app) fn hovered_item_on(&self, surface: Surface) -> Option<ItemId> {
        self.hovered
            .filter(|(owner, _)| *owner == surface)
            .map(|(_, item)| item)
    }

    /// The hovered item and its surface, if any.
    pub(in crate::app) fn hovered(&self) -> Option<(Surface, ItemId)> {
        self.hovered
    }

    /// Forgets the hover, as when it is dismissed outright.
    pub(in crate::app) fn clear_hover(&mut self) {
        self.hovered = None;
        self.status_cell_hover = None;
        self.tab_hover = None;
        self.title_tab_hover = None;
    }

    /// Forgets the hover when it is on `surface`.
    pub(in crate::app) fn clear_hover_on(&mut self, surface: Surface) {
        if self.hovered.is_some_and(|(owner, _)| owner == surface) {
            self.hovered = None;
        }
        if self
            .status_cell_hover
            .is_some_and(|(id, ..)| Surface::Space(id) == surface)
        {
            self.status_cell_hover = None;
        }
        if self
            .tab_hover
            .is_some_and(|(id, _)| Surface::Space(id) == surface)
        {
            self.tab_hover = None;
        }
        if self
            .title_tab_hover
            .is_some_and(|(id, _)| Surface::Space(id) == surface)
        {
            self.title_tab_hover = None;
        }
    }

    /// Forgets the hover when it is `item`.
    pub(in crate::app) fn clear_hover_for_item(&mut self, item: ItemId) {
        if self.hovered.is_some_and(|(_, hovered)| hovered == item) {
            self.hovered = None;
        }
        if self
            .status_cell_hover
            .is_some_and(|(_, hovered, _)| hovered == item)
        {
            self.status_cell_hover = None;
        }
    }
}

impl App {
    pub(super) fn update_cursor(&self, ui: &mut Ui, id: SpaceId, point: Point) {
        if self.scroll_bar_at(Surface::Space(id), point).is_some()
            || self.title_icon_button_at(id, point)
            || self.fold_button_hit(id, point)
        {
            ui.set_space_cursor(id.0, CursorShape::Hand);
            return;
        }
        if self.title_edit_contains(id, point) {
            ui.set_space_cursor(id.0, CursorShape::IBeam);
            return;
        }
        let edges = if self.is_effectively_folded(id) {
            ResizeEdges::NONE
        } else {
            self.config
                .desktop
                .space(id)
                .map_or(ResizeEdges::NONE, |space| {
                    space.resize_edges_at(point, RESIZE_BORDER)
                })
        };
        let cursor = if !edges.any()
            && (self.filter_bar_hit_at(id, point) == Some(FilterBarHit::Clear)
                || self.tab_at_point(id, point).is_some())
        {
            CursorShape::Hand
        } else if !edges.any() && self.filter_bar_hit_at(id, point) == Some(FilterBarHit::Input) {
            CursorShape::Arrow
        } else if !edges.any() && self.details_divider_at(id, point).is_some() {
            CursorShape::SizeWestEast
        } else {
            cursor_for(edges)
        };
        ui.set_space_cursor(id.0, cursor);
    }

    /// Reveal auto-hidden tracks before the first cursor and item hit tests.
    pub(super) fn note_pointer_over(&mut self, ui: &mut Ui, surface: Surface) {
        let over = match surface {
            Surface::Space(id) => Some(id),
            Surface::Desktop => None,
        };
        let left = std::mem::replace(&mut self.pointer.over, over);
        if left == over {
            return;
        }
        for id in [left, over].into_iter().flatten() {
            if self.selection.surface != Some(Surface::Space(id))
                && self.theme_for(id).auto_hide_scroll_bar
            {
                self.refresh_space(ui, id);
            }
        }
    }

    pub(super) fn update_hover(&mut self, ui: &mut Ui, surface: Surface, point: Point) {
        self.update_filter_hover(ui, surface, point);
        let now = Instant::now();
        let mut fold_repaint = false;
        let previous_fold_title = self.fold.title_hovered;
        if let Surface::Space(id) = surface {
            self.record_fold_activity(ui, id);
            self.reveal_under_pointer(ui, id);
            let title_hit = self
                .config
                .desktop
                .space(id)
                .is_some_and(|space| self.effective_title_bar(space).contains(point));
            let btn_hit = self.fold_button_hit_with_title(id, point, title_hit);
            let next_title = title_hit.then_some(id);
            let next_btn = btn_hit.then_some(id);
            if self.fold.title_hovered != next_title || self.fold.fold_button_hovered != next_btn {
                self.fold.title_hovered = next_title;
                self.fold.fold_button_hovered = next_btn;
                fold_repaint = true;
            }
            if let Some(space) = self.config.desktop.space(id) {
                if self.is_effectively_folded(id) {
                    if space
                        .fold()
                        .unwrap_or(self.config.window.new_space_fold)
                        .open_mode
                        == FoldOpenMode::Hover
                    {
                        let delay = space
                            .fold()
                            .unwrap_or(self.config.window.new_space_fold)
                            .hover_delay_ms;
                        if self.fold.schedule_hover(id, delay, now) {
                            self.set_temp_unfolded(ui, id, true);
                        }
                        self.arm_fold_timer(ui, now);
                    }
                } else if self.fold.is_temp_unfolded(id) {
                    self.fold.cancel_leave(id);
                    self.arm_fold_timer(ui, now);
                }
            }
        }
        let hovered = self
            .surface_item_at(surface, point)
            .map(|item| (surface, item));
        let status_cell_hover = match (surface, hovered) {
            (Surface::Space(id), Some(_))
                if self.is_onedrive_lens(id) && !self.is_effectively_folded(id) =>
            {
                let scroll = self.view_cache.scroll_of(id);
                self.config
                    .desktop
                    .space(id)
                    .filter(|space| space.view().mode == plinth_core::ViewMode::Details)
                    .and_then(|space| {
                        let content = self.space_content_rect(space);
                        let layout = self.view_layout(id)?;
                        let details = self.details_header(id)?;
                        let (item, rect) = crate::scene::status_cell_at(
                            space, content, &layout, &details, scroll, point,
                        )?;
                        Some((id, item, rect.origin()))
                    })
            }
            _ => None,
        };
        let status_hover = match (surface, hovered) {
            (Surface::Space(id), None) => self
                .config
                .desktop
                .space(id)
                .and_then(|space| {
                    crate::scene::status_button_at_when(
                        space,
                        self.is_effectively_folded(id),
                        point,
                    )
                })
                .map(|index| (surface, index)),
            _ => None,
        };
        // A lens's title bar tips the folder it displays. While that
        // space is being renamed the tip would cover the edit, so it is not
        // armed then.
        let title_hover = match (surface, hovered, status_hover) {
            (Surface::Space(id), None, None) => self
                .config
                .desktop
                .space(id)
                .filter(|space| space.is_lens() && self.effective_title_bar(space).contains(point))
                .filter(|_| self.edit.surface() != Some(surface))
                .filter(|_| self.filter_bar_hit_at(id, point).is_none())
                // Another tab of a group is not this lens's title.
                .filter(|_| {
                    self.title_tab_at_point(id, point)
                        .is_none_or(|(_, member)| member == id)
                })
                .map(|_| id),
            _ => None,
        };
        let icon_hover = match surface {
            Surface::Space(id) if self.title_icon_button_at(id, point) => Some(id),
            _ => None,
        };
        let tab_hover = match (surface, hovered, status_hover) {
            (Surface::Space(id), None, None) => self.tab_at_point(id, point).map(|idx| (id, idx)),
            _ => None,
        };
        let title_tab_hover = match surface {
            Surface::Space(id) if self.fold.fold_button_hovered != Some(id) => self
                .title_tab_at_point(id, point)
                .map(|(index, _)| (id, index)),
            _ => None,
        };
        if !fold_repaint
            && hovered == self.pointer.hovered
            && status_cell_hover == self.pointer.status_cell_hover
            && status_hover == self.pointer.status_hover
            && title_hover == self.pointer.title_hover
            && icon_hover == self.pointer.title_icon_hover
            && tab_hover == self.pointer.tab_hover
            && title_tab_hover == self.pointer.title_tab_hover
        {
            return;
        }
        if let Some(prev_id) = previous_fold_title.filter(|prev| Surface::Space(*prev) != surface) {
            self.refresh_surface(ui, Surface::Space(prev_id));
        }
        let previous = std::mem::replace(&mut self.pointer.hovered, hovered);
        self.pointer.status_cell_hover = status_cell_hover;
        let previous_status = std::mem::replace(&mut self.pointer.status_hover, status_hover);
        let previous_title = std::mem::replace(&mut self.pointer.title_hover, title_hover);
        self.pointer.title_icon_hover = icon_hover;
        let previous_tab = std::mem::replace(&mut self.pointer.tab_hover, tab_hover);
        let previous_title_tab =
            std::mem::replace(&mut self.pointer.title_tab_hover, title_tab_hover);
        // A different item (or none) cancels any shown tip and its delay.
        ui.hide_info_tip();
        Self::clear_timer(ui, Timer::InfoTip);
        if hovered.is_some() || status_hover.is_some() || title_hover.is_some() {
            Self::set_timer(ui, Timer::InfoTip, INFO_TIP_DELAY_MS);
        }
        if let Some((owner, _)) = previous.filter(|(owner, _)| *owner != surface) {
            self.refresh_surface(ui, owner);
        }
        if let Some((owner, _)) = previous_status.filter(|(owner, _)| *owner != surface) {
            self.refresh_surface(ui, owner);
        }
        if let Some(owner) = previous_title.filter(|owner| Surface::of(*owner) != surface) {
            self.refresh_surface(ui, Surface::of(owner));
        }
        for (owner, _) in [previous_tab, previous_title_tab]
            .into_iter()
            .flatten()
            .filter(|(owner, _)| Surface::Space(*owner) != surface)
        {
            self.refresh_surface(ui, Surface::Space(owner));
        }
        self.refresh_surface(ui, surface);
    }

    pub(super) fn on_pointer_leave(&mut self, ui: &mut Ui, surface: Surface) {
        self.dismiss_info_tip(ui);
        let mut repaint = false;
        if self
            .pointer
            .hovered
            .is_some_and(|(owner, _)| owner == surface)
        {
            self.pointer.hovered = None;
            repaint = true;
        }
        if self
            .pointer
            .status_hover
            .is_some_and(|(owner, _)| owner == surface)
        {
            self.pointer.status_hover = None;
            repaint = true;
        }
        if self
            .pointer
            .title_hover
            .is_some_and(|owner| Surface::of(owner) == surface)
        {
            self.pointer.title_hover = None;
            repaint = true;
        }
        if self
            .pointer
            .status_cell_hover
            .is_some_and(|(id, ..)| Surface::Space(id) == surface)
        {
            self.pointer.status_cell_hover = None;
        }
        if let Surface::Space(id) = surface {
            if self.pointer.over == Some(id) {
                self.pointer.over = None;
                repaint |= self.theme_for(id).auto_hide_scroll_bar;
            }
            if self.filter.clear_hover_for(id) {
                repaint = true;
            }
            if self.fold.clear_hover_for(id) {
                repaint = true;
            }
            let now = Instant::now();
            if self.fold.is_temp_unfolded(id) {
                self.fold.schedule_leave(id, now);
            }
            self.arm_fold_timer(ui, now);
            self.mask_after_leave(ui, id);
        }
        if self
            .pointer
            .tab_hover
            .is_some_and(|(owner, _)| Surface::Space(owner) == surface)
        {
            self.pointer.tab_hover = None;
            repaint = true;
        }
        if self
            .pointer
            .title_tab_hover
            .is_some_and(|(owner, _)| Surface::Space(owner) == surface)
        {
            self.pointer.title_tab_hover = None;
            repaint = true;
        }
        if repaint {
            self.refresh_surface(ui, surface);
        }
    }
}

fn cursor_for(edges: ResizeEdges) -> CursorShape {
    match (edges.left, edges.top, edges.right, edges.bottom) {
        (true, true, _, _) | (_, _, true, true) => CursorShape::SizeNorthWestSouthEast,
        (true, _, _, true) | (_, true, true, _) => CursorShape::SizeNorthEastSouthWest,
        (true, ..) | (_, _, true, _) => CursorShape::SizeWestEast,
        (_, true, ..) | (.., true) => CursorShape::SizeNorthSouth,
        _ => CursorShape::Arrow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_cursor_matches_grabbed_edges() {
        let edges = |left, top, right, bottom| ResizeEdges {
            left,
            top,
            right,
            bottom,
        };
        assert_eq!(cursor_for(ResizeEdges::NONE), CursorShape::Arrow);
        assert_eq!(
            cursor_for(edges(true, false, false, false)),
            CursorShape::SizeWestEast
        );
        assert_eq!(
            cursor_for(edges(false, false, false, true)),
            CursorShape::SizeNorthSouth
        );
        assert_eq!(
            cursor_for(edges(false, false, true, true)),
            CursorShape::SizeNorthWestSouthEast
        );
        assert_eq!(
            cursor_for(edges(false, true, true, false)),
            CursorShape::SizeNorthEastSouthWest
        );
    }

    #[test]
    fn clear_hover_resets_title_tab_hover() {
        let mut state = PointerState {
            title_tab_hover: Some((SpaceId(1), 2)),
            ..PointerState::default()
        };
        state.clear_hover_on(Surface::Space(SpaceId(2)));
        assert_eq!(state.title_tab_hover, Some((SpaceId(1), 2)));

        state.clear_hover_on(Surface::Space(SpaceId(1)));
        assert_eq!(state.title_tab_hover, None);

        state.title_tab_hover = Some((SpaceId(3), 0));
        state.clear_hover();
        assert_eq!(state.title_tab_hover, None);
    }
}
