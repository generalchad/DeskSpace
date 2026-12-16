//! A grouped space's title bar (D45 Phase 2): one tab per member of its
//! group. The layout is arithmetic on the bar, so the scene and the hit
//! tests agree: equal shares no wider than a maximum, each no narrower than
//! a minimum, and past that a scroll that keeps the active tab in view. A
//! grip at the bar's end is always left free, so the group can be dragged
//! while a drag on a tab reorders or detaches it.

use plinth_core::space::DEFAULT_TITLE_HEIGHT;
use plinth_core::theme::Color;
use plinth_core::{ControlStyle, Point, Rect};
use plinth_platform::{SpaceScene, TitlePicture, TitleTab, TitleTabs};

use super::chrome::BACK_BUTTON_GAP;

/// Sizes at 96 DPI on the default title bar, scaled with the bar like the
/// title icon. A tab is never narrower than `TAB_MIN_WIDTH`: its icon and a
/// few letters before the ellipsis.
const TAB_MIN_WIDTH: i32 = 88;
/// The widest a tab grows, so a group of few tabs leaves bar to drag.
const TAB_MAX_WIDTH: i32 = 200;
/// The free bar always kept after the tabs: the grip that moves the group.
const GRIP_WIDTH: i32 = 32;
/// The bar's gap from the space's edges, and from the lock square.
const BAR_INSET: i32 = 4;
/// The gap between two tabs' pills.
const TAB_GAP: i32 = 2;
/// A pill's gap from the top and bottom of the bar.
const PILL_INSET: i32 = 3;
/// A pill's edge to its icon, and its label to the other edge.
pub(crate) const TAB_PADDING: i32 = 8;
const ICON_SIZE: i32 = 16;
/// The icon to the label, as the lone title has it.
const ICON_GAP: i32 = 6;
/// How far the active pill's tint moves toward white, of 255, and the least
/// opacity it keeps, so it reads as a lighter pill over a glassy bar.
const PILL_LIGHTEN: u16 = 80;
const PILL_MIN_ALPHA: u8 = 110;
/// An inactive tab's label opacity, of 255, and a hovered one's.
const LABEL_ALPHA: u8 = 175;
const HOVERED_LABEL_ALPHA: u8 = 225;

fn scaled(value: i32, title_height: i32) -> i32 {
    (value as f32 * title_height as f32 / DEFAULT_TITLE_HEIGHT as f32).round() as i32
}

/// Where one tab's parts go, in the space's coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TabSlot {
    /// The pill: what is drawn and what a click lands on.
    pub(crate) rect: Rect,
    pub(crate) icon: Rect,
    pub(crate) text: Rect,
}

/// The part of a title bar up to `right_limit` the tabs share: after the Back
/// button `back`, if a browsed lens shows one, and before `right_limit`.
pub(crate) fn tab_bar_within(right_limit: i32, title_height: i32, back: Option<Rect>) -> Rect {
    let left = back.map_or(scaled(BAR_INSET, title_height), |back| {
        back.right() + scaled(BACK_BUTTON_GAP, title_height)
    });
    let right = right_limit.max(left);
    Rect::new(left, 0, right - left, title_height)
}

/// The part of a title bar `width` by `title_height` the tabs share: after
/// the Back button `back`, if a browsed lens shows one, and before the grip
/// and the lock square, if the space is `locked`.
pub(crate) fn tab_bar(width: i32, title_height: i32, locked: bool, back: Option<Rect>) -> Rect {
    let lock = if locked { title_height } else { 0 };
    let grip = scaled(GRIP_WIDTH, title_height);
    tab_bar_within(
        width - scaled(BAR_INSET, title_height) - grip - lock,
        title_height,
        back,
    )
}

/// Lays `has_icon.len()` tabs out in `bar`: equal shares, up to the maximum
/// width, while each gets at least the minimum; else the minimum each,
/// scrolled so tab `in_view` sits as near the middle as the ends allow.
/// A tab with no icon starts its label where the icon would be.
pub(crate) fn tab_slots(bar: Rect, has_icon: &[bool], in_view: usize) -> Vec<TabSlot> {
    let Ok(count) = i32::try_from(has_icon.len()) else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let height = bar.height;
    let least = scaled(TAB_MIN_WIDTH, height);
    let most = scaled(TAB_MAX_WIDTH, height);
    let share = bar.width / count;
    let fits = share >= least;
    let width = if fits { share.min(most) } else { least };
    let offset = if fits {
        0
    } else {
        let in_view = i32::try_from(in_view).unwrap_or(0).min(count - 1);
        (in_view * width + width / 2 - bar.width / 2).clamp(0, count * width - bar.width)
    };
    let half_gap = scaled(TAB_GAP, height) / 2;
    let inset = scaled(PILL_INSET, height);
    let padding = scaled(TAB_PADDING, height);
    let icon_size = scaled(ICON_SIZE, height).max(1);
    let icon_gap = scaled(ICON_GAP, height);
    has_icon
        .iter()
        .zip(0..)
        .map(|(&has_icon, index)| {
            let left = bar.x - offset + index * width;
            // The last of equal shares takes what division left over.
            let right = if fits && width == share && index == count - 1 {
                bar.right()
            } else {
                left + width
            };
            let rect = Rect::new(
                left + half_gap,
                bar.y + inset,
                (right - left - 2 * half_gap).max(0),
                (height - 2 * inset).max(0),
            );
            let icon = Rect::new(
                rect.x + padding,
                bar.y + (height - icon_size) / 2,
                icon_size,
                icon_size,
            );
            let text_left = if has_icon {
                icon.right() + icon_gap
            } else {
                rect.x + padding
            };
            let text_right = (rect.right() - padding).max(text_left);
            TabSlot {
                rect,
                icon,
                text: Rect::new(text_left, bar.y, text_right - text_left, height),
            }
        })
        .collect()
}

/// The tab at `local` (the space's coordinates), if any. Only the part of a
/// tab inside the bar counts, since the rest is cut off.
pub(crate) fn title_tab_at(bar: Rect, slots: &[TabSlot], local: Point) -> Option<usize> {
    if !bar.contains(local) {
        return None;
    }
    slots.iter().position(|slot| slot.rect.contains(local))
}

/// What a tab shows for one member of a group.
pub(crate) struct TabMember {
    pub(crate) label: String,
    pub(crate) icon: Option<TitlePicture>,
    /// True when the tab must reserve its icon slot even while `icon` is
    /// `None` (for example while its title is being renamed and shows `+`).
    pub(crate) has_icon_slot: bool,
}

/// The title bar's tabs for `members` in tab order, laid out in `bar` with
/// tab `in_view` kept in view: `active` is this space, its pill colored from
/// `tint` / `title_fill` according to `control_style`, and `hovered` the one
/// under the pointer.
#[allow(clippy::too_many_arguments)]
pub(crate) fn title_tabs(
    bar: Rect,
    members: Vec<TabMember>,
    (active, in_view): (usize, usize),
    hovered: Option<usize>,
    tint: Color,
    title_fill: Color,
    title_text: Color,
    control_style: ControlStyle,
) -> TitleTabs {
    let has_icon: Vec<bool> = members
        .iter()
        .map(|member| member.icon.is_some() || member.has_icon_slot)
        .collect();
    let slots = tab_slots(bar, &has_icon, in_view);
    let (active_fill, active_border) = if control_style == ControlStyle::Classic {
        (Color::rgb(0xDF, 0xDF, 0xDF), Color::TRANSPARENT)
    } else {
        pill_colors(tint, title_fill, title_text)
    };
    let tabs = members
        .into_iter()
        .zip(slots)
        .enumerate()
        .map(|(index, (member, slot))| {
            let hovered = hovered == Some(index);
            let active = index == active;
            let (fill, border, text_color) = if control_style == ControlStyle::Classic {
                let fill = if active {
                    active_fill
                } else if hovered {
                    Color::rgb(0xCC, 0xCC, 0xCC)
                } else {
                    tint.with_alpha(255)
                };
                let text = if active || hovered {
                    Color::rgb(0x00, 0x00, 0x00)
                } else {
                    Color::rgb(0x20, 0x20, 0x20)
                };
                (fill, Color::TRANSPARENT, text)
            } else {
                let text = if active {
                    title_text
                } else if hovered {
                    title_text.fade(HOVERED_LABEL_ALPHA)
                } else {
                    title_text.fade(LABEL_ALPHA)
                };
                (
                    active_fill,
                    if active {
                        active_border
                    } else {
                        Color::TRANSPARENT
                    },
                    text,
                )
            };
            TitleTab {
                rect: slot.rect,
                icon_rect: slot.icon,
                text: slot.text,
                label: member.label,
                icon: member.icon,
                active,
                hovered,
                fill,
                border,
                text_color,
            }
        })
        .collect();
    TitleTabs { bar, tabs }
}

/// Puts `tabs` in `scene`'s title bar, with the scene's own title icon moved
/// into its active tab, and their names hidden if the scene hides titles.
pub(crate) fn with_title_tabs(scene: &mut SpaceScene, tabs: TitleTabs) {
    if let (Some(icon), Some(active)) = (scene.title_icon.as_mut(), tabs.active()) {
        icon.rect = active.icon_rect;
    }
    scene.title_tabs = Some(tabs);
    super::privacy::mask_title_tabs(scene);
}

/// The active tab's pill fill and border colors. Dark tints lighten toward
/// white; light bodies with light/white title text derive the pill from
/// `title_fill` so the label stays readable; light bodies with dark title
/// text use a crisp white (or slightly darkened) pill with a subtle dark border.
fn pill_colors(tint: Color, title_fill: Color, title_text: Color) -> (Color, Color) {
    if title_text.luminance() > 0.5 && tint.luminance() > 0.5 {
        let base = if title_fill.luminance() <= 0.36 {
            title_fill.mix_rgb(Color::rgb(255, 255, 255), 32)
        } else {
            title_fill.mix_rgb(Color::rgb(0, 0, 0), 48)
        };
        return (
            base.with_alpha(title_fill.a.max(210)),
            Color::rgba(255, 255, 255, 110),
        );
    }
    if tint.luminance() > 0.5 {
        let near_white = tint.r >= 245 && tint.g >= 245 && tint.b >= 245 && tint.a >= 230;
        let fill = if near_white {
            Color::rgba(
                tint.r.saturating_sub(18),
                tint.g.saturating_sub(18),
                tint.b.saturating_sub(18),
                255,
            )
        } else {
            Color::rgba(255, 255, 255, tint.a.max(215))
        };
        let border = if near_white {
            Color::rgba(0, 0, 0, 42)
        } else {
            Color::rgba(0, 0, 0, 32)
        };
        return (fill, border);
    }
    let lighten = |channel: u8| {
        let channel = u16::from(channel);
        let lighter = channel + (255 - channel) * PILL_LIGHTEN / 255;
        u8::try_from(lighter).unwrap_or(u8::MAX)
    };
    (
        Color::rgba(
            lighten(tint.r),
            lighten(tint.g),
            lighten(tint.b),
            tint.a.max(PILL_MIN_ALPHA),
        ),
        Color::rgba(255, 255, 255, 38),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEIGHT: i32 = DEFAULT_TITLE_HEIGHT;

    fn bar(width: i32) -> Rect {
        Rect::new(BAR_INSET, 0, width, HEIGHT)
    }

    fn widths(slots: &[TabSlot]) -> Vec<i32> {
        slots.iter().map(|slot| slot.rect.width).collect()
    }

    #[test]
    fn the_bar_runs_between_the_back_button_and_the_lock() {
        assert_eq!(
            tab_bar(400, HEIGHT, false, None),
            Rect::new(4, 0, 400 - 2 * BAR_INSET - GRIP_WIDTH, HEIGHT)
        );
        let back = Rect::new(4, 2, 24, 24);
        let locked = tab_bar(400, HEIGHT, true, Some(back));
        assert_eq!(locked.x, back.right() + BACK_BUTTON_GAP);
        assert_eq!(locked.right(), 400 - BAR_INSET - GRIP_WIDTH - HEIGHT);
    }

    #[test]
    fn a_narrow_bar_never_turns_inside_out() {
        let bar = tab_bar(10, HEIGHT, true, None);
        assert!(bar.width >= 0);
    }

    #[test]
    fn tabs_that_fit_share_the_bar_equally() {
        let slots = tab_slots(bar(300), &[true, true], 0);
        assert_eq!(widths(&slots), [148, 148]);
        assert_eq!(slots[0].rect.x, BAR_INSET + 1);
        assert_eq!(
            slots[1].rect.right(),
            BAR_INSET + 300 - 1,
            "the last reaches the end"
        );
        assert_eq!(slots[0].rect.y, PILL_INSET);
    }

    #[test]
    fn few_tabs_stop_at_the_maximum_and_leave_the_bar_free() {
        let slots = tab_slots(bar(1000), &[true, true], 0);
        assert_eq!(widths(&slots), [TAB_MAX_WIDTH - 2, TAB_MAX_WIDTH - 2]);
        assert_eq!(slots[1].rect.right(), BAR_INSET + 2 * TAB_MAX_WIDTH - 1);
    }

    #[test]
    fn the_last_share_takes_the_remainder() {
        let slots = tab_slots(bar(301), &[true; 3], 0);
        assert_eq!(slots[2].rect.right(), BAR_INSET + 301 - 1);
    }

    #[test]
    fn tabs_never_shrink_past_the_minimum_and_scroll_the_active_one_into_view() {
        let bar = bar(300);
        let first = tab_slots(bar, &[true; 12], 0);
        assert!(
            widths(&first)
                .iter()
                .all(|&width| width == TAB_MIN_WIDTH - 2)
        );
        assert_eq!(first[0].rect.x, bar.x + 1, "the first sits at the start");
        let last = tab_slots(bar, &[true; 12], 11);
        assert_eq!(
            last[11].rect.right(),
            bar.right() - 1,
            "the last at the end"
        );
        let middle = tab_slots(bar, &[true; 12], 6);
        let active = middle[6].rect;
        assert!(
            active.x >= bar.x && active.right() <= bar.right(),
            "{active:?}"
        );
    }

    #[test]
    fn the_label_follows_the_icon_or_takes_its_place() {
        let slots = tab_slots(bar(300), &[true, false], 0);
        let with_icon = slots[0];
        assert_eq!(with_icon.icon.x, with_icon.rect.x + TAB_PADDING);
        assert_eq!(with_icon.text.x, with_icon.icon.right() + ICON_GAP);
        assert_eq!(with_icon.text.right(), with_icon.rect.right() - TAB_PADDING);
        let bare = slots[1];
        assert_eq!(bare.text.x, bare.rect.x + TAB_PADDING);
    }

    #[test]
    fn a_taller_bar_scales_the_tabs() {
        let tall = Rect::new(0, 0, 200, HEIGHT * 2);
        let slots = tab_slots(tall, &[true; 4], 0);
        assert_eq!(slots[0].icon.width, ICON_SIZE * 2);
        assert!(
            widths(&slots)
                .iter()
                .all(|&width| width == TAB_MIN_WIDTH * 2 - 4)
        );
    }

    #[test]
    fn only_a_tab_inside_the_bar_is_hit() {
        let bar = bar(300);
        let slots = tab_slots(bar, &[true; 12], 0);
        let second = slots[1].rect.center();
        assert_eq!(title_tab_at(bar, &slots, second), Some(1));
        let cut_off = slots[11].rect.center();
        assert_eq!(
            title_tab_at(bar, &slots, cut_off),
            None,
            "scrolled past the bar"
        );
        assert_eq!(
            title_tab_at(bar, &slots, Point::new(slots[0].rect.x, HEIGHT + 5)),
            None
        );
    }

    #[test]
    fn the_active_tab_gets_a_lighter_pill() {
        let tabs = title_tabs(
            bar(300),
            vec![
                TabMember {
                    label: "One".to_owned(),
                    icon: None,
                    has_icon_slot: false,
                },
                TabMember {
                    label: "Two".to_owned(),
                    icon: None,
                    has_icon_slot: false,
                },
            ],
            (1, 1),
            Some(0),
            Color::rgba(20, 40, 60, 30),
            Color::rgba(20, 40, 60, 80),
            Color::rgb(255, 255, 255),
            ControlStyle::Fluent,
        );
        let [one, two] = tabs.tabs.as_slice() else {
            panic!("two tabs");
        };
        assert!(two.active && !one.active);
        assert!(one.hovered && !two.hovered);
        assert!(two.fill.r > 20 && two.fill.a == PILL_MIN_ALPHA);
        assert!(two.border.a > 0);
        assert_eq!(one.border, Color::TRANSPARENT);
        assert_eq!(
            one.text_color,
            Color::rgb(255, 255, 255).fade(HOVERED_LABEL_ALPHA)
        );
        assert_eq!(tabs.active(), Some(two));
    }

    #[test]
    fn light_mode_active_pill_has_contrast_and_subtle_border() {
        let light_acrylic = Color::rgba(0xF3, 0xF3, 0xF3, 180);
        let dark_text = Color::rgb(0x1A, 0x1A, 0x1A);
        let (fill, border) = pill_colors(light_acrylic, light_acrylic, dark_text);
        assert_eq!((fill.r, fill.g, fill.b), (255, 255, 255));
        assert!(fill.a >= 215);
        assert_eq!((border.r, border.g, border.b), (0, 0, 0));
        assert!(border.a > 0);

        let solid_white = Color::rgba(255, 255, 255, 255);
        let (white_fill, white_border) = pill_colors(solid_white, solid_white, dark_text);
        assert!(white_fill.r < 255 && white_fill.r >= 230);
        assert_eq!(white_fill.a, 255);
        assert!(white_border.a > 0);

        let dark = Color::rgba(32, 32, 32, 180);
        let white_text = Color::rgb(255, 255, 255);
        let (dark_fill, dark_border) = pill_colors(dark, dark, white_text);
        assert!(dark_fill.r > 32);
        assert_eq!(
            (dark_border.r, dark_border.g, dark_border.b),
            (255, 255, 255)
        );
    }

    #[test]
    fn classic_and_dark_header_tabs_maintain_label_contrast() {
        let members = || {
            vec![
                TabMember {
                    label: "First".to_owned(),
                    icon: None,
                    has_icon_slot: false,
                },
                TabMember {
                    label: "Second".to_owned(),
                    icon: None,
                    has_icon_slot: false,
                },
            ]
        };

        let check = |name: &str, theme: &plinth_core::Theme, accent: Option<Color>| {
            let p = theme.palette_with_accent(false, accent);
            let tabs = title_tabs(
                bar(300),
                members(),
                (0, 0),
                None,
                p.tint,
                p.title_fill,
                p.title_text,
                theme.control_style,
            );
            for (idx, tab) in tabs.tabs.iter().enumerate() {
                let contrast = (tab.fill.luminance() - tab.text_color.luminance()).abs();
                assert!(
                    contrast >= 0.45,
                    "{name} tab {idx} (active={}) has poor contrast {contrast:.2}: fill={:?} text={:?}",
                    tab.active,
                    tab.fill,
                    tab.text_color
                );
            }
        };

        for name in [
            "Windows 95–98",
            "Windows XP",
            "Windows XP (Frutiger Aero)",
            "Windows Vista",
        ] {
            let theme = plinth_core::builtin_theme(name).unwrap().look().theme;
            check(name, &theme, None);
        }

        let win8 = plinth_core::builtin_theme("Windows 8")
            .unwrap()
            .look()
            .theme;
        check(
            "Windows 8 dark accent",
            &win8,
            Some(Color::rgb(0x00, 0x33, 0x99)),
        );
    }
}
