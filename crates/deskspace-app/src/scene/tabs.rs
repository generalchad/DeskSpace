//! Pure tab strip slot geometry and hit-testing for `SpaceScene` (D45).

use deskspace_core::geometry::{Point, Rect};
use deskspace_core::{Space, TabOrientation};
use deskspace_platform::{TabStripVisual, TabVisual};

/// Maximum logical tab width for horizontal strips (`Top` / `Bottom`) at 96 DPI.
const MAX_HORIZONTAL_TAB_WIDTH: i32 = 120;
/// Minimum logical tab width when fitting many tabs in horizontal strips.
const MIN_HORIZONTAL_TAB_WIDTH: i32 = 24;
/// Maximum logical tab height for vertical strips (`Left` / `Right`) at 96 DPI.
const MAX_VERTICAL_TAB_HEIGHT: i32 = 32;
/// Minimum logical tab height when fitting many tabs in vertical strips.
const MIN_VERTICAL_TAB_HEIGHT: i32 = 20;

/// Tab strip rect in window-local coordinates, or `None` when disabled/folded.
pub(crate) fn tab_strip_local_rect(space: &Space, folded: bool) -> Option<Rect> {
    let strip = space.tab_strip_rect_when(folded)?;
    let origin = space.rect().origin();
    Some(Rect::new(
        strip.x - origin.x,
        strip.y - origin.y,
        strip.width,
        strip.height,
    ))
}

/// Computes `count` tab button rects inside `strip` (in `strip`'s coordinate
/// system), capping individual tab size so 1–2 tabs stay compact while still
/// fitting every tab inside `strip` when `count` is large.
pub(crate) fn tab_rects(
    strip: Rect,
    orientation: TabOrientation,
    count: usize,
    scale: f32,
) -> Vec<Rect> {
    let count = count.max(1);
    let scale = scale.max(0.1);
    let scaled = |px: i32| ((px as f32 * scale).round() as i32).max(1);
    let n = count as i32;
    match orientation {
        TabOrientation::Top | TabOrientation::Bottom => {
            if strip.width <= 0 || strip.height <= 0 {
                return vec![strip; count];
            }
            let max_w = scaled(MAX_HORIZONTAL_TAB_WIDTH);
            let min_w = scaled(MIN_HORIZONTAL_TAB_WIDTH).min(strip.width);
            let slot_w = (strip.width / n).clamp(min_w.min(max_w), max_w);
            let fits_evenly = slot_w * n > strip.width;
            let mut rects = Vec::with_capacity(count);
            for i in 0..count {
                let x = if fits_evenly {
                    strip.x + (strip.width * i as i32) / n
                } else {
                    strip.x + i as i32 * slot_w
                };
                let right = if fits_evenly {
                    strip.x + (strip.width * (i as i32 + 1)) / n
                } else {
                    (x + slot_w).min(strip.right())
                };
                rects.push(Rect::new(x, strip.y, (right - x).max(1), strip.height));
            }
            rects
        }
        TabOrientation::Left | TabOrientation::Right => {
            if strip.width <= 0 || strip.height <= 0 {
                return vec![strip; count];
            }
            let max_h = scaled(MAX_VERTICAL_TAB_HEIGHT);
            let min_h = scaled(MIN_VERTICAL_TAB_HEIGHT).min(strip.height);
            let slot_h = (strip.height / n).clamp(min_h.min(max_h), max_h);
            let fits_evenly = slot_h * n > strip.height;
            let mut rects = Vec::with_capacity(count);
            for i in 0..count {
                let y = if fits_evenly {
                    strip.y + (strip.height * i as i32) / n
                } else {
                    strip.y + i as i32 * slot_h
                };
                let bottom = if fits_evenly {
                    strip.y + (strip.height * (i as i32 + 1)) / n
                } else {
                    (y + slot_h).min(strip.bottom())
                };
                rects.push(Rect::new(strip.x, y, strip.width, (bottom - y).max(1)));
            }
            rects
        }
    }
}

/// Builds the window-local tab strip visual for `space`, or `None` while tabs
/// are disabled or folded.
pub(crate) fn tab_strip_visual(
    space: &Space,
    folded: bool,
    labels: &[String],
    active: usize,
    hovered: Option<usize>,
    scale: f32,
) -> Option<TabStripVisual> {
    let strip = tab_strip_local_rect(space, folded)?;
    let orientation = space.tabs().orientation;
    let count = labels.len().max(1);
    let rects = tab_rects(strip, orientation, count, scale);
    let tabs = rects
        .into_iter()
        .enumerate()
        .map(|(index, rect)| TabVisual {
            rect,
            label: labels
                .get(index)
                .cloned()
                .unwrap_or_else(|| (index + 1).to_string()),
            active: index == active,
            hovered: hovered == Some(index),
        })
        .collect();
    Some(TabStripVisual {
        rect: strip,
        orientation,
        tabs,
    })
}

/// Index of the tab button containing desktop `point`, or `None`.
pub(crate) fn tab_at(
    space: &Space,
    folded: bool,
    page_count: usize,
    point: Point,
    scale: f32,
) -> Option<usize> {
    let strip = space.tab_strip_rect_when(folded)?;
    if !strip.contains(point) {
        return None;
    }
    let rects = tab_rects(strip, space.tabs().orientation, page_count.max(1), scale);
    rects.iter().position(|rect| rect.contains(point))
}

#[cfg(test)]
mod tests {
    use deskspace_core::{Command, Desktop, TabSettings};

    use super::*;

    fn tabbed_space(orientation: TabOrientation) -> Space {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Work", Rect::new(100, 50, 300, 200));
        crate::fixtures::apply(
            &mut desktop,
            Command::SetSpaceTabs {
                id,
                tabs: TabSettings {
                    enabled: true,
                    size: 28,
                    orientation,
                    ..TabSettings::default()
                },
            },
        );
        desktop.space(id).unwrap().clone()
    }

    #[test]
    fn strip_layout_and_hit_test_cover_all_orientations() {
        for orientation in [
            TabOrientation::Top,
            TabOrientation::Bottom,
            TabOrientation::Left,
            TabOrientation::Right,
        ] {
            let space = tabbed_space(orientation);
            let labels = vec!["1".into(), "2".into(), "3".into()];
            let visual = tab_strip_visual(&space, false, &labels, 1, Some(2), 1.0).unwrap();
            assert_eq!(visual.tabs.len(), 3);
            assert!(visual.tabs[1].active);
            assert!(visual.tabs[2].hovered);
            assert!(!visual.tabs[0].active);

            let strip_origin = space.rect().origin();
            for (idx, tab) in visual.tabs.iter().enumerate() {
                let desktop_pt = Point::new(
                    strip_origin.x + tab.rect.center().x,
                    strip_origin.y + tab.rect.center().y,
                );
                assert_eq!(tab_at(&space, false, 3, desktop_pt, 1.0), Some(idx));
            }
            assert_eq!(
                tab_at(
                    &space,
                    false,
                    3,
                    Point::new(110, 50 + deskspace_core::space::DEFAULT_TITLE_HEIGHT / 2),
                    1.0
                ),
                None,
                "title bar does not hit tabs"
            );
        }
    }
}
