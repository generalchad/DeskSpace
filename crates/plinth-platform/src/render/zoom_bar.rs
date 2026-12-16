//! The zoom pop-up (ROADMAP F-57): what it shows, and where its buttons are.
//! Pure, so the layout and hit test are unit-tested; `win32/zoom_bar.rs`
//! positions and paints it, and the app fills it in.

use plinth_core::geometry::{Point, Rect};
use plinth_core::theme::Color;
use plinth_core::typography::Typography;

use super::SpaceStyle;
use crate::input::ZoomAction;

/// What the zoom pop-up shows: optional space title/anchor, readout, and
/// which buttons apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoomBar {
    /// Target space title when anchored to a space, or `None` for the compact
    /// desktop zoom bar.
    pub title: Option<String>,
    /// Pre-formatted readout (for example `"100 %"` or `"Details"`).
    pub readout: String,
    /// Target space's `visible_rect()` in physical screen pixels, or `None` for
    /// the top-center desktop zoom bar.
    pub anchor: Option<Rect>,
    pub can_zoom_out: bool,
    pub can_zoom_in: bool,
    /// Whether Reset would change anything.
    pub can_reset: bool,
    /// Material, corners, border, and dark mode, as for a space.
    pub style: SpaceStyle,
    pub tint: Color,
    pub text: Color,
    /// The fill under a hovered button.
    pub hover: Color,
    pub border: Color,
    /// Optional per-space typography for the zoomed space, or `None`.
    pub typography: Option<Typography>,
}

impl ZoomBar {
    /// Whether `action`'s button does anything; a disabled one is drawn
    /// dimmed and ignores clicks.
    pub fn enabled(&self, action: ZoomAction) -> bool {
        match action {
            ZoomAction::Out => self.can_zoom_out,
            ZoomAction::In => self.can_zoom_in,
            ZoomAction::Reset => self.can_reset,
        }
    }

    /// The readout as drawn, for example `"110 %"` or `"Details"`.
    pub fn label(&self) -> &str {
        &self.readout
    }
}

// The layout in 96-DPI pixels; the window scales it for its monitor.
const PADDING: i32 = 4;
const TITLE_PADDING: i32 = 8;
const TITLE_WIDTH: i32 = 110;
const BUTTON_WIDTH: i32 = 36;
const PERCENT_WIDTH: i32 = 64;
const READOUT_WIDTH: i32 = 82;
/// Space on each side of a divider.
const DIVIDER_GAP: i32 = 6;
const RESET_WIDTH: i32 = 64;
const HEIGHT: i32 = 40;
/// How far below the top of the work area (or from a space's edge) the pop-up sits.
pub(crate) const ZOOM_BAR_MARGIN: i32 = 12;

/// Where each part of the pop-up is, in 96-DPI pixels from its top-left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ZoomBarLayout {
    pub title: Option<Rect>,
    pub title_divider_x: Option<i32>,
    pub zoom_out: Rect,
    pub percent: Rect,
    pub zoom_in: Rect,
    /// The x of the divider between the zoom buttons and Reset.
    pub divider_x: i32,
    pub reset: Rect,
    pub width: i32,
    pub height: i32,
}

impl ZoomBarLayout {
    /// Lays the parts out left to right: optional title and divider, zoom out,
    /// readout, zoom in, divider, and Reset.
    pub(crate) fn for_bar(has_title: bool) -> Self {
        let button_height = HEIGHT - 2 * PADDING;
        let (title, title_divider_x, x, readout_width) = if has_title {
            let title_rect = Rect::new(TITLE_PADDING, PADDING, TITLE_WIDTH, button_height);
            let div_x = title_rect.right() + DIVIDER_GAP;
            (
                Some(title_rect),
                Some(div_x),
                div_x + DIVIDER_GAP,
                READOUT_WIDTH,
            )
        } else {
            (None, None, PADDING, PERCENT_WIDTH)
        };
        let zoom_out = Rect::new(x, PADDING, BUTTON_WIDTH, button_height);
        let percent = Rect::new(zoom_out.right(), PADDING, readout_width, button_height);
        let zoom_in = Rect::new(percent.right(), PADDING, BUTTON_WIDTH, button_height);
        let divider_x = zoom_in.right() + DIVIDER_GAP;
        let reset = Rect::new(divider_x + DIVIDER_GAP, PADDING, RESET_WIDTH, button_height);
        Self {
            title,
            title_divider_x,
            zoom_out,
            percent,
            zoom_in,
            divider_x,
            reset,
            width: reset.right() + PADDING,
            height: HEIGHT,
        }
    }

    pub(crate) fn button(&self, action: ZoomAction) -> Rect {
        match action {
            ZoomAction::Out => self.zoom_out,
            ZoomAction::In => self.zoom_in,
            ZoomAction::Reset => self.reset,
        }
    }

    /// The button under `point` (96-DPI pixels from the top-left), if any.
    pub(crate) fn hit(&self, point: Point) -> Option<ZoomAction> {
        [ZoomAction::Out, ZoomAction::In, ZoomAction::Reset]
            .into_iter()
            .find(|action| self.button(*action).contains(point))
    }
}

/// The pop-up's top-left corner: centered horizontally at the top of
/// `work_area`, `width` physical pixels wide, `margin` pixels down.
pub(crate) fn zoom_bar_origin(work_area: Rect, width: i32, margin: i32) -> Point {
    Point::new(
        work_area.x + (work_area.width - width) / 2,
        work_area.y + margin,
    )
}

/// The pop-up's top-left corner when optionally anchored to a space's
/// `visible_rect()` in physical screen coordinates: centered above the space,
/// falling back below or inside the top edge, and clamped inside `work_area`.
pub(crate) fn zoom_bar_origin_for(
    anchor: Option<Rect>,
    work_area: Rect,
    width: i32,
    height: i32,
    margin: i32,
) -> Point {
    let Some(space) = anchor else {
        return zoom_bar_origin(work_area, width, margin);
    };
    let max_x = work_area.x + (work_area.width - width).max(0);
    let max_y = work_area.y + (work_area.height - height).max(0);
    let x = (space.x + (space.width - width) / 2).clamp(work_area.x, max_x);
    let fits_y = |y: i32| y >= work_area.y && y + height <= work_area.bottom();
    let y_above = space.y - margin - height;
    let y_below = space.bottom() + margin;
    let y = if fits_y(y_above) {
        y_above
    } else if fits_y(y_below) {
        y_below
    } else {
        (space.y + margin).clamp(work_area.y, max_y)
    };
    Point::new(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_sit_in_one_row_without_overlapping() {
        for has_title in [false, true] {
            let layout = ZoomBarLayout::for_bar(has_title);
            if let (Some(title), Some(div)) = (layout.title, layout.title_divider_x) {
                assert!(div > title.right());
                assert!(layout.zoom_out.x > div);
                assert_eq!(title.y, PADDING);
                assert_eq!(title.bottom(), layout.height - PADDING);
            } else {
                assert!(layout.title.is_none() && layout.title_divider_x.is_none());
            }
            assert_eq!(layout.percent.x, layout.zoom_out.right());
            assert_eq!(layout.zoom_in.x, layout.percent.right());
            assert!(layout.divider_x > layout.zoom_in.right());
            assert!(layout.reset.x > layout.divider_x);
            assert_eq!(layout.width, layout.reset.right() + PADDING);
            for rect in [
                layout.zoom_out,
                layout.percent,
                layout.zoom_in,
                layout.reset,
            ] {
                assert_eq!(rect.y, PADDING);
                assert_eq!(rect.bottom(), layout.height - PADDING);
            }
        }
    }

    #[test]
    fn a_point_hits_the_button_under_it() {
        for has_title in [false, true] {
            let layout = ZoomBarLayout::for_bar(has_title);
            for action in [ZoomAction::Out, ZoomAction::In, ZoomAction::Reset] {
                assert_eq!(layout.hit(layout.button(action).center()), Some(action));
            }
            assert_eq!(layout.hit(layout.percent.center()), None);
            assert_eq!(layout.hit(Point::new(layout.divider_x, 20)), None);
            assert_eq!(layout.hit(Point::new(0, 0)), None);
            if let Some(title) = layout.title {
                assert_eq!(layout.hit(title.center()), None);
            }
        }
    }

    #[test]
    fn the_bar_is_centered_at_the_top_of_the_work_area() {
        let work_area = Rect::new(2560, -673, 1080, 1880);
        assert_eq!(
            zoom_bar_origin_for(None, work_area, 200, 40, 12),
            Point::new(2560 + 440, -673 + 12)
        );
    }

    #[test]
    fn space_anchored_bar_centers_above_then_falls_back_below_or_inside() {
        let work_area = Rect::new(-1920, 0, 1920, 1040);
        // Normal middle space -> centered above.
        let space = Rect::new(-1200, 300, 400, 200);
        assert_eq!(
            zoom_bar_origin_for(Some(space), work_area, 300, 40, 12),
            Point::new(-1150, 248)
        );

        // Near top edge -> falls back below.
        let top_space = Rect::new(-1200, 20, 400, 200);
        assert_eq!(
            zoom_bar_origin_for(Some(top_space), work_area, 300, 40, 12),
            Point::new(-1150, 232)
        );

        // Full-height space -> falls back inside top.
        let tall = Rect::new(-1200, 10, 400, 1020);
        assert_eq!(
            zoom_bar_origin_for(Some(tall), work_area, 300, 40, 12),
            Point::new(-1150, 22)
        );

        // Near left/right work-area edges -> clamped horizontally.
        let left_space = Rect::new(-1915, 300, 120, 200);
        assert_eq!(
            zoom_bar_origin_for(Some(left_space), work_area, 300, 40, 12).x,
            -1920
        );
        let right_space = Rect::new(-130, 300, 120, 200);
        assert_eq!(
            zoom_bar_origin_for(Some(right_space), work_area, 300, 40, 12).x,
            -300
        );
    }
}
