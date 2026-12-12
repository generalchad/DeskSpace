//! A space's chrome: its title bar, tab strip, and status bar, the content area they leave, and the edges a resize grabs.

use crate::geometry::{Point, Rect, Size};
use crate::space::{DEFAULT_TITLE_HEIGHT, ResizeEdges, STATUS_BAR_HEIGHT, Space};
use crate::tabs::{scaled_strip_size, split_body_for_tabs};

impl Space {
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

    fn body_rect_when(&self, folded: bool) -> Rect {
        Rect::new(
            self.rect.x,
            self.rect.y + self.title_height,
            self.rect.width.max(0),
            (self.rect.height - self.title_height - self.status_bar_height_when(folded)).max(0),
        )
    }

    /// Content rect when folded state is overridden (e.g. session-only unfold).
    pub fn content_rect_when(&self, folded: bool) -> Rect {
        if folded {
            return Rect::new(
                self.rect.x,
                self.rect.y + self.title_height,
                self.rect.width,
                0,
            );
        }
        split_body_for_tabs(
            self.body_rect_when(false),
            &self.tabs,
            self.tab_strip_size_when(false),
        )
        .1
    }

    pub fn content_rect(&self) -> Rect {
        self.content_rect_when(self.folded)
    }

    fn tab_strip_size_when(&self, folded: bool) -> i32 {
        if folded {
            0
        } else {
            self.unfolded_tab_strip_size()
        }
    }

    /// The tab strip's thickness, scaled with the title bar (so a zoom leaves it
    /// alone), or 0 while disabled or folded.
    pub fn tab_strip_size(&self) -> i32 {
        self.tab_strip_size_when(self.folded)
    }

    /// The tab strip's thickness once the space is open, folded or not.
    pub(crate) fn unfolded_tab_strip_size(&self) -> i32 {
        scaled_strip_size(&self.tabs, self.title_height, DEFAULT_TITLE_HEIGHT)
    }

    pub(crate) fn unfolded_tab_chrome_width(&self) -> i32 {
        if self.tabs.orientation.is_vertical() {
            self.unfolded_tab_strip_size()
        } else {
            0
        }
    }

    pub(crate) fn unfolded_chrome(&self) -> Size {
        let strip_h = if self.tabs.orientation.is_vertical() {
            0
        } else {
            self.unfolded_tab_strip_size()
        };
        Size::new(
            self.unfolded_tab_chrome_width(),
            self.title_height + self.unfolded_status_bar_height() + strip_h,
        )
    }

    /// Area occupied by the per-space tab strip when folded state is overridden.
    pub fn tab_strip_rect_when(&self, folded: bool) -> Option<Rect> {
        if folded {
            return None;
        }
        split_body_for_tabs(
            self.body_rect_when(false),
            &self.tabs,
            self.tab_strip_size_when(false),
        )
        .0
    }

    /// Area occupied by the per-space tab strip in desktop coordinates, or `None`
    /// while disabled, folded, or collapsed to zero area.
    pub fn tab_strip_rect(&self) -> Option<Rect> {
        self.tab_strip_rect_when(self.folded)
    }

    /// Status bar height when folded state is overridden.
    pub fn status_bar_height_when(&self, folded: bool) -> i32 {
        if folded {
            return 0;
        }
        self.unfolded_status_bar_height()
    }

    /// The status bar's height, scaled with the title bar (so a zoom leaves it
    /// alone), or 0 while the view hides it or the space is folded.
    pub fn status_bar_height(&self) -> i32 {
        self.status_bar_height_when(self.folded)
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::SpaceId;
    use crate::tabs::{TabOrientation, TabSettings};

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
                ..TabSettings::default()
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
}
