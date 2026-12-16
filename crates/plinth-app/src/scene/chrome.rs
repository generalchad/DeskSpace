//! Space chrome: title icons, the Back button, title tips, and scroll thumbs.

use std::path::{Path, PathBuf};

use plinth_core::space::DEFAULT_TITLE_HEIGHT;
use plinth_core::view_layout::{ScrollAxis, ViewLayout};
use plinth_core::{
    ContentWellInsets, CornerRounding, FoldButtonVisibility, Palette, Point, Rect, ScrollBarShape,
    ScrollBarStyle, Space, Theme, UnavailableReason, content_well_insets,
};
use plinth_platform::{
    FoldButton, GroupHeaderVisual, Icon, ScrollBarVisual, TitleIcon, TitlePicture,
};

use super::subfolder_path;
use super::title_tabs::TAB_PADDING;

/// The gap between a scroll bar and the edge it runs along.
pub(super) const SCROLL_THUMB_MARGIN: i32 = 3;
const SCROLL_THUMB_MIN_LENGTH: i32 = 24;
/// A title icon is a 16 px square 10 px from the left edge at 96 DPI, scaled
/// with the title bar like the title text.
const TITLE_ICON_SIZE: i32 = 16;
const TITLE_ICON_INSET: i32 = 10;
/// The Back button of a browsed lens (D18), at 96 DPI: a 24 px square, 4 px
/// from the left edge, and 2 px before the title icon. Provisional until
/// the Back button's on-screen check compares it with Explorer's.
const BACK_BUTTON_SIZE: i32 = 24;
const BACK_BUTTON_INSET: i32 = 4;
pub(super) const BACK_BUTTON_GAP: i32 = 2;
/// Title-bar fold chevron square size and edge spacing at 96 DPI (D36).
const FOLD_BUTTON_SIZE: i32 = 22;
const FOLD_BUTTON_MARGIN: i32 = 4;
const FOLD_LOCK_GAP: i32 = 2;
const TITLE_INSET_PX: i32 = 12;
const TITLE_ICON_GAP_PX: i32 = 6;
const LOCK_MARGIN_PX: i32 = 4;
const MIN_COMPACT_SCALE: i32 = 2;

/// Where a space's title icon goes in a space `title_height` pixels tall: a
/// square `TITLE_ICON_SIZE` at 96 DPI, `TITLE_ICON_INSET` from the left edge,
/// centered vertically, both scaled by `title_height / DEFAULT_TITLE_HEIGHT`.
pub fn title_icon_rect(title_height: i32) -> Rect {
    title_icon_rect_after(title_height, None)
}

/// Where `space`'s title icon goes, moved past its Back button while the lens
/// is `browsed`.
pub fn title_icon_rect_of(space: &Space, browsed: bool) -> Rect {
    title_icon_rect_after(
        space.title_height,
        browsed.then(|| back_button_rect(space.title_height)),
    )
}

/// The inline title rename box's outer rect in window-local coordinates:
/// keeps the gap between `icon_rect` and the field equal to the container's
/// left-side inset (`TITLE_ICON_INSET` on a lone bar, `TAB_PADDING` inside a
/// tab pill).
pub fn title_edit_rect(
    bar_width: i32,
    title_height: i32,
    icon_rect: Rect,
    locked: bool,
    active_tab_pill: Option<Rect>,
) -> Rect {
    let scale = title_height as f32 / DEFAULT_TITLE_HEIGHT as f32;
    if let Some(pill) = active_tab_pill {
        let gap = (TAB_PADDING as f32 * scale).round() as i32;
        let left = icon_rect.right() + gap;
        let right = (pill.right() - gap).max(left + 1);
        let inset_y = (1.0 * scale).round().max(1.0) as i32;
        let top = pill.y + inset_y;
        let height = (pill.height - 2 * inset_y).max(1);
        return Rect::new(left, top, right - left, height);
    }
    let gap = (TITLE_ICON_INSET as f32 * scale).round() as i32;
    let pad_y = (3.0 * scale).round().max(2.0) as i32;
    let left = icon_rect.right() + gap;
    let right_limit = if locked {
        bar_width - LOCK_MARGIN_PX - title_height - gap
    } else {
        bar_width - gap
    };
    let right = right_limit.max(left + 1);
    let height = (title_height - 2 * pad_y).max(1);
    Rect::new(left, pad_y, right - left, height)
}

/// The title icon as a button while its space's title is renamed: the picture
/// it has, or the placeholder when `picture` is `None` (D16, D26).
pub fn title_icon_button(rect: Rect, picture: Option<TitlePicture>, hovered: bool) -> TitleIcon {
    TitleIcon {
        rect,
        picture,
        button: true,
        hovered,
    }
}

/// Segoe Fluent Icons / Segoe MDL2 Assets "Search", in both fonts: the title
/// icon of a lens that shows only some files (D45).
/// https://learn.microsoft.com/en-us/windows/apps/design/style/segoe-fluent-icons-font
pub(crate) const FILTER_SYMBOL: u16 = 0xE721;

/// What `space`'s title icon shows: the space's own icon (`glyph`) first,
/// then for a lens that shows only some files the magnifier, then its
/// folder's icon from `folder_image`. A folder that is missing or offline
/// shows the shell's picture saying so before any of them.
pub(crate) fn title_picture(
    space: &Space,
    glyph: Option<Icon>,
    unavailable: Option<UnavailableReason>,
    folder_image: impl FnOnce() -> Option<Icon>,
) -> Option<TitlePicture> {
    let offline = matches!(
        unavailable,
        Some(UnavailableReason::Missing | UnavailableReason::Network)
    );
    let filters = space
        .folder_view()
        .is_some_and(|folder| !folder.include.is_empty());
    if offline {
        folder_image().or(glyph).map(TitlePicture::Image)
    } else if let Some(glyph) = glyph {
        Some(TitlePicture::Image(glyph))
    } else if filters {
        Some(TitlePicture::Symbol(FILTER_SYMBOL))
    } else {
        folder_image().map(TitlePicture::Image)
    }
}

/// `title_icon_rect`, moved past a Back button at `back` when there is one,
/// by the same inset it keeps from the edge otherwise.
pub(crate) fn title_icon_rect_after(title_height: i32, back: Option<Rect>) -> Rect {
    let scale = title_height as f32 / DEFAULT_TITLE_HEIGHT as f32;
    let size = ((TITLE_ICON_SIZE as f32) * scale).round().max(1.0) as i32;
    let gap = match back {
        Some(_) => BACK_BUTTON_GAP,
        None => TITLE_ICON_INSET,
    };
    let left = back.map_or(0, Rect::right) + ((gap as f32) * scale).round() as i32;
    Rect::new(left, ((title_height - size) / 2).max(0), size, size)
}

/// Where the Back button goes in a title bar `title_height` pixels tall while
/// a lens shows a subfolder: a square `BACK_BUTTON_SIZE` at 96 DPI,
/// `BACK_BUTTON_INSET` from the left edge, centered vertically, scaled with
/// the bar like the title icon.
pub fn back_button_rect(title_height: i32) -> Rect {
    let scale = title_height as f32 / DEFAULT_TITLE_HEIGHT as f32;
    let size = ((BACK_BUTTON_SIZE as f32) * scale).round().max(1.0) as i32;
    let inset = ((BACK_BUTTON_INSET as f32) * scale).round() as i32;
    Rect::new(inset, ((title_height - size) / 2).max(0), size, size)
}

/// Whether `point`, in desktop coordinates, is on the Back button of
/// `space`, which shows one only while `browsed`.
pub fn back_button_at(space: &Space, browsed: bool, point: Point) -> bool {
    let origin = space.rect().origin();
    browsed
        && back_button_rect(space.title_height)
            .contains(Point::new(point.x - origin.x, point.y - origin.y))
}

fn scaled_fold_button_size(title_height: i32) -> i32 {
    let scale = title_height as f32 / DEFAULT_TITLE_HEIGHT as f32;
    ((FOLD_BUTTON_SIZE as f32) * scale).round().max(1.0) as i32
}

/// Fold chevron square in window-local coordinates at the right of a title
/// bar `width` pixels wide (left of the lock glyph when `locked`).
pub fn fold_button_rect(width: i32, title_height: i32, locked: bool) -> Rect {
    let size = scaled_fold_button_size(title_height);
    let right_reserve = if locked {
        LOCK_MARGIN_PX + title_height + FOLD_LOCK_GAP
    } else {
        FOLD_BUTTON_MARGIN
    };
    let x = (width - right_reserve - size).max(0);
    let y = ((title_height - size) / 2).max(0);
    Rect::new(x, y, size, size)
}

/// Rightmost x in window-local coordinates available to title-bar content
/// before the fold button (when enabled), lock glyph, or resize border.
pub(crate) fn title_right_limit(
    width: i32,
    title_height: i32,
    fold_button: FoldButtonVisibility,
    locked: bool,
) -> i32 {
    let scale = title_height as f32 / DEFAULT_TITLE_HEIGHT as f32;
    let gap = ((TITLE_ICON_GAP_PX as f32) * scale).round().max(2.0) as i32;
    if fold_button != FoldButtonVisibility::Hidden {
        (fold_button_rect(width, title_height, locked).x - gap).max(0)
    } else if locked {
        (width - LOCK_MARGIN_PX - title_height - gap).max(0)
    } else {
        let edge_reserve = (6.0 * scale).round().max(6.0) as i32;
        (width - edge_reserve).max(0)
    }
}

/// Whether `point`, in desktop coordinates, hits a visible fold button within
/// `visible_rect`.
pub fn fold_button_at(
    visible_rect: Rect,
    title_height: i32,
    locked: bool,
    visible: bool,
    point: Point,
) -> bool {
    let local = Point::new(point.x - visible_rect.x, point.y - visible_rect.y);
    visible && fold_button_rect(visible_rect.width, title_height, locked).contains(local)
}

/// Visual state of the title-bar fold button for a space frame.
pub(super) fn fold_button_for(
    visibility: FoldButtonVisibility,
    space: &Space,
    bar_width: i32,
    folded: bool,
    title_hovered: bool,
    button_hovered: bool,
) -> Option<FoldButton> {
    let show = match visibility {
        FoldButtonVisibility::Always => true,
        FoldButtonVisibility::OnHover => title_hovered || button_hovered,
        FoldButtonVisibility::Hidden => false,
    };
    show.then(|| FoldButton {
        rect: fold_button_rect(bar_width, space.title_height, space.locked()),
        folded,
        hovered: button_hovered,
    })
}

/// Compact pill width that fits `[Back?] [Icon?] [Title] [Fold?] [Lock?]` with
/// even horizontal padding for a measured `title_width`.
pub fn compact_folded_width(
    title_width: i32,
    title_height: i32,
    has_back: bool,
    has_icon: bool,
    fold_button: FoldButtonVisibility,
    locked: bool,
) -> i32 {
    let scale = title_height as f32 / DEFAULT_TITLE_HEIGHT as f32;
    let gap = ((TITLE_ICON_GAP_PX as f32) * scale).round() as i32;
    let back = has_back.then(|| back_button_rect(title_height));
    let left_start = if has_icon {
        title_icon_rect_after(title_height, back).right() + gap
    } else if let Some(back_rect) = back {
        back_rect.right() + gap
    } else {
        TITLE_INSET_PX
    };
    let fold_size = scaled_fold_button_size(title_height);
    let right_reserve = if fold_button != FoldButtonVisibility::Hidden {
        let after_fold = if locked {
            LOCK_MARGIN_PX + title_height + FOLD_LOCK_GAP
        } else {
            FOLD_BUTTON_MARGIN
        };
        (TITLE_INSET_PX / 2) + fold_size + after_fold
    } else if locked {
        TITLE_INSET_PX + title_height
    } else {
        TITLE_INSET_PX
    };
    // +2 px cushion avoids DirectWrite subpixel ellipsis trimming.
    let needed = left_start + title_width.max(0) + right_reserve + 2;
    needed.max(title_height * MIN_COMPACT_SCALE)
}

/// What a lens's title bar asks the icon cache for: the folder it shows
/// (`sub` below its own) and why that folder is unavailable (if it is), so
/// the icon and the message describe the same folder. Pure, so the scene test
/// needs no shell.
pub(super) fn title_icon_request(
    space: &Space,
    sub: &Path,
    unavailable: Option<UnavailableReason>,
) -> Option<(PathBuf, Option<UnavailableReason>)> {
    space
        .folder_view()
        .map(|folder| (subfolder_path(&folder.path, sub), unavailable))
}

/// The tip a lens's title bar shows on hover: the folder it displays,
/// prefixed with the unavailable reason when its folder is gone. `None` for
/// a normal space, whose title shows nothing, as before.
pub(crate) fn title_tip(
    space: &Space,
    shown: &Path,
    unavailable: Option<UnavailableReason>,
) -> Option<String> {
    space.is_lens().then(|| match unavailable {
        Some(reason) => format!("{}\n{}", reason.message(), shown.display()),
        None => shown.display().to_string(),
    })
}

/// What sizes a space's scroll bars and keeps them off its corners.
#[derive(Debug, Clone, Copy)]
pub(super) struct ThumbMetrics {
    /// A bar's thickness across the edge it runs along.
    pub(super) thickness: i32,
    /// The space's corner radius, which a bar's far end stays clear of.
    pub(super) corner_radius: i32,
    pub(super) corner_rounding: CornerRounding,
    pub(super) style: ScrollBarStyle,
    pub(super) shape: ScrollBarShape,
    pub(super) arrows: bool,
    pub(super) opacity: u8,
    pub(super) well_insets: Option<ContentWellInsets>,
}

impl ThumbMetrics {
    pub(super) fn of(theme: &Theme) -> Self {
        Self {
            thickness: theme.scroll_bar_width.px(),
            corner_radius: theme.effective_corner_radius().into(),
            corner_rounding: theme.corner_rounding,
            style: theme.scroll_bar_style,
            shape: theme.scroll_bar_shape,
            arrows: theme.effective_scroll_bar_arrows(),
            opacity: theme.scroll_bar_opacity,
            well_insets: content_well_insets(theme.frame_style, theme.content_well_color.is_some()),
        }
    }

    /// The gap at each end of a bar's track: enough to clear the rounded
    /// corner at its far end and the other bar's thickness, so Details' two
    /// bars never touch, and the same at its near end, so the bar sits
    /// evenly between the lines or edges it runs between.
    pub(super) fn track_margin(self) -> i32 {
        if self.style == ScrollBarStyle::Floating {
            SCROLL_THUMB_MARGIN + (self.corner_radius / 2).max(self.thickness)
        } else {
            2 + (self.corner_radius / 2).max(self.thickness)
        }
    }
}

/// Surrounding chrome context affecting non-floating scroll bar endpoints.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ScrollBarContext {
    pub(super) has_other_bar: bool,
    pub(super) has_status_bar: bool,
}

fn tracked_bar_margins(
    vertical: bool,
    header: i32,
    metrics: ThumbMetrics,
    ctx: ScrollBarContext,
) -> (i32, i32, i32) {
    let rounded_bottom = !ctx.has_status_bar
        && metrics.corner_radius > 0
        && metrics.corner_rounding == CornerRounding::All;
    let corner_clear = (metrics.corner_radius / 2).max(2);
    if vertical {
        let side_inset = metrics.well_insets.map_or(2, ContentWellInsets::inner_x);
        let near_margin = if header > 0 {
            0
        } else {
            metrics.well_insets.map_or(0, ContentWellInsets::inner_y)
        };
        let far_margin = if ctx.has_other_bar {
            metrics.well_insets.map_or(2, ContentWellInsets::inner_y) + metrics.thickness
        } else if let Some(w) = metrics.well_insets {
            w.inner_y()
        } else if rounded_bottom {
            corner_clear
        } else {
            2
        };
        (side_inset, near_margin, far_margin)
    } else {
        let side_inset = metrics.well_insets.map_or(2, ContentWellInsets::inner_y);
        let near_margin = if let Some(w) = metrics.well_insets {
            w.inner_x()
        } else if rounded_bottom {
            corner_clear
        } else {
            2
        };
        let far_margin = if ctx.has_other_bar {
            metrics.well_insets.map_or(2, ContentWellInsets::inner_x) + metrics.thickness
        } else if let Some(w) = metrics.well_insets {
            w.inner_x()
        } else if rounded_bottom {
            corner_clear
        } else {
            2
        };
        (side_inset, near_margin, far_margin)
    }
}

/// List scrolls sideways on the view's own axis. Only Details has a
/// separate offset for columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollTarget {
    View(ScrollAxis),
    DetailsColumns,
}

impl ScrollTarget {
    fn axis(self) -> ScrollAxis {
        match self {
            Self::View(axis) => axis,
            Self::DetailsColumns => ScrollAxis::Horizontal,
        }
    }

    fn along(self, point: Point) -> i32 {
        match self.axis() {
            ScrollAxis::Vertical => point.y,
            ScrollAxis::Horizontal => point.x,
        }
    }
}

/// Part of a scroll bar hit by the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollBarHit {
    DecArrow,
    TrackBefore,
    Thumb,
    TrackAfter,
    IncArrow,
}

/// The track, thumb, and optional arrow buttons in desktop coordinates.
/// Painting and pointer input share the same geometry so rows under a bar
/// cannot take its clicks.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ScrollBar {
    pub(crate) target: ScrollTarget,
    track: Rect,
    pub(crate) thumb: Rect,
    pub(crate) dec_button: Option<Rect>,
    pub(crate) inc_button: Option<Rect>,
    scroll: i32,
    max: i32,
    page: i32,
    step: i32,
    style: ScrollBarStyle,
    shape: ScrollBarShape,
    opacity: u8,
}

impl ScrollBar {
    pub(super) fn new(
        target: ScrollTarget,
        content: Rect,
        header: i32,
        metrics: ThumbMetrics,
        scroll: i32,
        max: i32,
        ctx: ScrollBarContext,
    ) -> Option<Self> {
        if max <= 0 {
            return None;
        }
        let thickness = metrics.thickness;
        let vertical = target.axis() == ScrollAxis::Vertical;
        let (side_inset, near_margin, far_margin) = if metrics.style == ScrollBarStyle::Floating {
            let margin = metrics.track_margin();
            (SCROLL_THUMB_MARGIN, margin, margin)
        } else {
            tracked_bar_margins(vertical, header, metrics, ctx)
        };
        let inset = side_inset + thickness;
        let viewport = if vertical {
            content.height
        } else {
            content.width
        };
        let page = viewport - header;
        let full_span = page - near_margin - far_margin;
        // Even the shortest track needs a pixel each for the thumb and travel.
        if full_span < 2 {
            return None;
        }
        let has_arrows = metrics.arrows && full_span >= 3 * thickness + 2;
        let arrow_span = if has_arrows { thickness } else { 0 };
        let span = full_span - 2 * arrow_span;
        let (dec_button, track, inc_button) = if vertical {
            let x = content.right() - inset;
            let top = content.y + header + near_margin;
            let dec = has_arrows.then(|| Rect::new(x, top, thickness, arrow_span));
            let track = Rect::new(x, top + arrow_span, thickness, span);
            let inc = has_arrows.then(|| Rect::new(x, track.bottom(), thickness, arrow_span));
            (dec, track, inc)
        } else {
            let y = content.bottom() - inset;
            let left = content.x + near_margin;
            let dec = has_arrows.then(|| Rect::new(left, y, arrow_span, thickness));
            let track = Rect::new(left + arrow_span, y, span, thickness);
            let inc = has_arrows.then(|| Rect::new(track.right(), y, arrow_span, thickness));
            (dec, track, inc)
        };
        // A large lens can span millions of pixels even on a small monitor.
        let length =
            (i64::from(span) * i64::from(viewport) / (i64::from(viewport) + i64::from(max))) as i32;
        let length = length.max(SCROLL_THUMB_MIN_LENGTH.min(span / 2));
        let scroll = scroll.clamp(0, max);
        let offset = (i64::from(span - length) * i64::from(scroll) / i64::from(max)) as i32;
        let thumb = if vertical {
            Rect::new(track.x, track.y + offset, thickness, length)
        } else {
            Rect::new(track.x + offset, track.y, length, thickness)
        };
        Some(Self {
            target,
            track,
            thumb,
            dec_button,
            inc_button,
            scroll,
            max,
            page,
            step: (page / 5).max(24),
            style: metrics.style,
            shape: metrics.shape,
            opacity: metrics.opacity,
        })
    }

    pub(crate) fn hit(self, point: Point) -> Option<ScrollBarHit> {
        if self.dec_button.is_some_and(|r| r.contains(point)) {
            return Some(ScrollBarHit::DecArrow);
        }
        if self.inc_button.is_some_and(|r| r.contains(point)) {
            return Some(ScrollBarHit::IncArrow);
        }
        if self.thumb.contains(point) {
            return Some(ScrollBarHit::Thumb);
        }
        if !self.track.contains(point) {
            return None;
        }
        if self.target.along(point) < self.target.along(self.thumb.origin()) {
            Some(ScrollBarHit::TrackBefore)
        } else {
            Some(ScrollBarHit::TrackAfter)
        }
    }

    /// Click on an arrow button steps smoothly; click on the track pages; click on the thumb starts a drag (`None`).
    pub(crate) fn click_at(self, point: Point) -> Option<i32> {
        match self.hit(point)? {
            ScrollBarHit::DecArrow => {
                Some(self.scroll.saturating_sub(self.step).clamp(0, self.max))
            }
            ScrollBarHit::IncArrow => {
                Some(self.scroll.saturating_add(self.step).clamp(0, self.max))
            }
            ScrollBarHit::TrackBefore => {
                Some(self.scroll.saturating_sub(self.page).clamp(0, self.max))
            }
            ScrollBarHit::TrackAfter => {
                Some(self.scroll.saturating_add(self.page).clamp(0, self.max))
            }
            ScrollBarHit::Thumb => None,
        }
    }

    /// A track press pages toward the pointer. A thumb press starts a drag.
    #[cfg(test)]
    pub(crate) fn page_at(self, point: Point) -> Option<i32> {
        if self.thumb.contains(point) {
            return None;
        }
        let before = self.target.along(point) < self.target.along(self.thumb.origin());
        let step = if before { -self.page } else { self.page };
        Some(self.scroll.saturating_add(step).clamp(0, self.max))
    }

    /// Builds window-local painting geometry and theme styling for this bar.
    pub(super) fn to_visual(self, origin: Point, palette: &Palette) -> ScrollBarVisual {
        let local = |r: Rect| r.offset(-origin.x, -origin.y);
        ScrollBarVisual {
            track: local(self.track),
            thumb: local(self.thumb),
            dec_button: self.dec_button.map(local),
            inc_button: self.inc_button.map(local),
            vertical: self.target.axis() == ScrollAxis::Vertical,
            style: self.style,
            shape: self.shape,
            track_color: palette.scroll_bar_track,
            thumb_color: palette.scroll_bar,
            border_color: palette.border,
            opacity: self.opacity,
            hover_dec: false,
            hover_inc: false,
            hover_thumb: false,
            pressed_dec: false,
            pressed_inc: false,
            pressed_thumb: false,
        }
    }

    /// Measure from the press, preserving the grab point and the exact
    /// starting offset even when many content pixels share one thumb pixel.
    pub(crate) fn drag_to(self, origin: Point, point: Point) -> i32 {
        let travel = match self.target.axis() {
            ScrollAxis::Vertical => self.track.height - self.thumb.height,
            ScrollAxis::Horizontal => self.track.width - self.thumb.width,
        };
        let delta = self.target.along(point) - self.target.along(origin);
        if delta == 0 {
            return self.scroll;
        }
        let start = self.target.along(self.thumb.origin()) - self.target.along(self.track.origin());
        let position = (start + delta).clamp(0, travel);
        (position as u64 * self.max as u64).div_ceil(travel as u64) as i32
    }
}

/// Both scroll bars from the last scene, including their unpainted tracks.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ScrollBars {
    pub(crate) view: Option<ScrollBar>,
    pub(crate) columns: Option<ScrollBar>,
}

impl ScrollBars {
    pub(crate) fn at(self, point: Point) -> Option<ScrollBar> {
        [self.view, self.columns]
            .into_iter()
            .flatten()
            .find(|bar| bar.hit(point).is_some())
    }
}

/// The header rows of `grouping`'s groups in the scroll window, as Explorer
/// labels them: the name, then the count.
pub(super) fn group_headers(
    folded: bool,
    layout: &ViewLayout,
    grouping: Option<&plinth_core::grouping::Grouping>,
    scroll: i32,
    content_area: Rect,
) -> Vec<GroupHeaderVisual> {
    let Some(grouping) = grouping.filter(|_| !folded) else {
        return Vec::new();
    };
    layout
        .visible_groups(scroll, content_area.size())
        .filter_map(|index| {
            let group = grouping.groups().get(index)?;
            let cell = layout.group_rect(index)?;
            let rect = Rect::new(
                content_area.x + cell.x,
                content_area.y + cell.y - scroll,
                cell.width,
                cell.height,
            );
            rect.intersects(content_area).then(|| GroupHeaderVisual {
                rect,
                label: format!("{} ({})", group.name, group.len),
                folded: group.folded,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use plinth_core::Desktop;

    use super::super::tests::space;
    use super::*;

    #[test]
    fn track_clicks_page_by_visible_rows_and_stop_at_the_ends() {
        let content = Rect::new(200, 300, 320, 240);
        let metrics = ThumbMetrics::of(&Theme::default());
        let rows = |scroll| {
            ScrollBar::new(
                ScrollTarget::View(ScrollAxis::Vertical),
                content,
                40,
                metrics,
                scroll,
                1000,
                ScrollBarContext::default(),
            )
            .unwrap()
        };
        let bar = rows(500);
        let before = bar.track.origin();
        let after = Point::new(before.x, bar.track.bottom() - 1);
        assert_eq!(bar.page_at(before), Some(300));
        assert_eq!(bar.page_at(after), Some(700));
        assert_eq!(bar.page_at(bar.thumb.center()), None);
        assert_eq!(rows(50).page_at(before), Some(0));
        assert_eq!(rows(950).page_at(after), Some(1000));
    }

    #[test]
    fn dragging_a_large_lens_preserves_the_grab_and_reaches_both_ends() {
        let max = 4_000_000;
        let columns = |scroll| {
            ScrollBar::new(
                ScrollTarget::DetailsColumns,
                Rect::new(-300, 30, 1600, 400),
                0,
                ThumbMetrics::of(&Theme::default()),
                scroll,
                max,
                ScrollBarContext::default(),
            )
            .unwrap()
        };
        let bar = columns(2_000_123);
        let grab = bar.thumb.origin();
        let moved = |dx| bar.drag_to(grab, Point::new(grab.x + dx, -100));
        assert_eq!(moved(0), 2_000_123);
        assert_eq!(columns(moved(50)).thumb.x, grab.x + 50);
        assert_eq!(moved(-2000), 0);
        assert_eq!(moved(2000), max);
        assert_eq!(bar.page_at(bar.track.origin()), Some(2_000_123 - 1600));
    }

    #[test]
    fn a_short_track_still_leaves_room_to_drag() {
        let bar = ScrollBar::new(
            ScrollTarget::View(ScrollAxis::Vertical),
            Rect::new(0, 0, 100, 32),
            0,
            ThumbMetrics::of(&Theme::default()),
            15,
            200,
            ScrollBarContext::default(),
        )
        .unwrap();
        assert!(bar.thumb.height < bar.track.height);
        assert_eq!(bar.drag_to(bar.thumb.center(), Point::ZERO), 0);
        assert_eq!(bar.drag_to(bar.thumb.center(), Point::new(0, 100)), 200);
    }

    #[test]
    fn a_lens_title_tip_names_its_folder_and_a_normal_space_shows_none() {
        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        let lens = desktop.space(lens).unwrap();
        let shown = Path::new(r"C:\Users\me\Downloads\Photos");
        assert_eq!(
            title_tip(lens, shown, None).as_deref(),
            Some(r"C:\Users\me\Downloads\Photos"),
            "an available lens names the folder it displays"
        );
        assert_eq!(
            title_tip(lens, shown, Some(UnavailableReason::Missing)).as_deref(),
            Some(concat!(
                "Folder not found\n",
                r"C:\Users\me\Downloads\Photos"
            )),
            "a missing lens says so first"
        );
        assert_eq!(
            title_tip(lens, shown, Some(UnavailableReason::Network)).as_deref(),
            Some(concat!(
                "Network location not available\n",
                r"C:\Users\me\Downloads\Photos"
            )),
            "a disconnected network lens says so first"
        );
        assert_eq!(
            title_tip(lens, shown, Some(UnavailableReason::Other)).as_deref(),
            Some(concat!(
                "Folder not available\n",
                r"C:\Users\me\Downloads\Photos"
            )),
            "another unavailable lens says so first"
        );
        assert_eq!(title_tip(&space(), shown, None), None, "a normal space");
    }

    #[test]
    fn a_title_icon_is_a_scaled_square_inside_the_bar() {
        assert_eq!(title_icon_rect(28), Rect::new(10, 6, 16, 16));
        assert_eq!(title_icon_rect(42), Rect::new(15, 9, 24, 24), "scaled");
    }

    #[test]
    fn title_edit_rect_matches_left_inset_between_icon_and_field() {
        // Lone bar at 100% (title_height = 28): 10 px left of icon, 10 px after icon.
        let icon = title_icon_rect(28);
        let field = title_edit_rect(240, 28, icon, false, None);
        assert_eq!(icon.x, 10);
        assert_eq!(field.x - icon.right(), icon.x);
        assert_eq!(field.right(), 240 - icon.x);

        // Scaled 150% (title_height = 42): 15 px left of icon, 15 px after icon.
        let icon_150 = title_icon_rect(42);
        let field_150 = title_edit_rect(360, 42, icon_150, false, None);
        assert_eq!(icon_150.x, 15);
        assert_eq!(field_150.x - icon_150.right(), icon_150.x);

        // Locked space stops left of the lock square with the same gap.
        let locked = title_edit_rect(240, 28, icon, true, None);
        assert_eq!(locked.right(), 240 - LOCK_MARGIN_PX - 28 - 10);

        // Active tab pill keeps TAB_PADDING on both sides of the icon and stays inside the pill.
        let pill = Rect::new(4, 3, 180, 22);
        let tab_icon = Rect::new(pill.x + TAB_PADDING, 6, 16, 16);
        let tab_field = title_edit_rect(400, 28, tab_icon, false, Some(pill));
        assert_eq!(tab_field.x - tab_icon.right(), tab_icon.x - pill.x);
        assert_eq!(tab_field.right(), pill.right() - TAB_PADDING);
        assert!(tab_field.y > pill.y && tab_field.bottom() < pill.bottom());
    }

    #[test]
    fn a_lens_that_shows_only_some_files_shows_a_magnifier_unless_it_has_an_icon() {
        use plinth_core::Command;
        use plinth_core::source::FolderView;

        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Pictures",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        let picture = |desktop: &Desktop, glyph: Option<Icon>, unavailable| {
            let folder = Icon::new(1, 1, vec![1, 2, 3, 255].into_boxed_slice());
            title_picture(desktop.space(lens).unwrap(), glyph, unavailable, || {
                Some(folder)
            })
        };
        assert!(
            matches!(picture(&desktop, None, None), Some(TitlePicture::Image(_))),
            "a plain lens shows its folder"
        );
        let view = FolderView {
            include: vec!["*.jpg".to_owned()],
            ..desktop.space(lens).unwrap().folder_view().unwrap().clone()
        };
        crate::fixtures::apply(&mut desktop, Command::SetLensView { id: lens, view });
        assert_eq!(
            picture(&desktop, None, None),
            Some(TitlePicture::Symbol(FILTER_SYMBOL))
        );
        let own = Icon::new(1, 1, vec![9, 9, 9, 255].into_boxed_slice());
        assert_eq!(
            picture(&desktop, Some(own.clone()), None),
            Some(TitlePicture::Image(own)),
            "its own icon wins"
        );
        assert!(
            matches!(
                picture(&desktop, None, Some(UnavailableReason::Missing)),
                Some(TitlePicture::Image(_))
            ),
            "a missing folder says so"
        );
        let plain = space();
        assert_eq!(title_picture(&plain, None, None, || None), None);
    }

    #[test]
    fn fold_button_sits_at_right_and_shifts_left_of_lock() {
        let unlocked = fold_button_rect(240, 28, false);
        let locked = fold_button_rect(240, 28, true);
        assert_eq!(unlocked, Rect::new(240 - 4 - 22, 3, 22, 22));
        assert!(locked.right() < unlocked.right());
        let visible = Rect::new(100, 50, 240, 28);
        assert!(fold_button_at(
            visible,
            28,
            false,
            true,
            Point::new(100 + unlocked.x + 2, 50 + unlocked.y + 2)
        ));
        assert!(!fold_button_at(
            visible,
            28,
            false,
            false,
            Point::new(100 + unlocked.x + 2, 50 + unlocked.y + 2)
        ));
    }

    #[test]
    fn fold_button_visibility_modes() {
        let space = space();
        assert!(
            fold_button_for(
                FoldButtonVisibility::OnHover,
                &space,
                200,
                true,
                false,
                false
            )
            .is_none()
        );
        let hovered = fold_button_for(
            FoldButtonVisibility::OnHover,
            &space,
            200,
            true,
            true,
            false,
        )
        .expect("visible when title hovered");
        assert!(hovered.folded);
        assert!(
            fold_button_for(
                FoldButtonVisibility::Always,
                &space,
                200,
                false,
                false,
                false
            )
            .is_some()
        );
        assert!(
            fold_button_for(FoldButtonVisibility::Hidden, &space, 200, false, true, true).is_none()
        );
    }

    #[test]
    fn compact_folded_width_accounts_for_chrome_and_lock() {
        let bare = compact_folded_width(80, 28, false, false, FoldButtonVisibility::Hidden, false);
        let with_icon =
            compact_folded_width(80, 28, false, true, FoldButtonVisibility::Hidden, false);
        let with_fold =
            compact_folded_width(80, 28, false, true, FoldButtonVisibility::OnHover, false);
        let with_lock =
            compact_folded_width(80, 28, false, true, FoldButtonVisibility::OnHover, true);
        assert!(with_icon > bare);
        assert!(with_fold > with_icon);
        assert!(with_lock > with_fold);
    }

    #[test]
    fn classic_scroll_bar_carves_arrow_buttons_and_steps_on_click() {
        let content = Rect::new(100, 100, 320, 240);
        let classic = Theme {
            scroll_bar_style: ScrollBarStyle::Classic3D,
            scroll_bar_width: plinth_core::ScrollBarWidth::Classic,
            scroll_bar_arrows: true,
            ..Theme::default()
        };
        let bar = ScrollBar::new(
            ScrollTarget::View(ScrollAxis::Vertical),
            content,
            0,
            ThumbMetrics::of(&classic),
            120,
            1000,
            ScrollBarContext::default(),
        )
        .expect("classic scrollbar fits");
        let dec = bar.dec_button.expect("dec arrow button");
        let inc = bar.inc_button.expect("inc arrow button");
        assert_eq!(dec.width, classic.scroll_bar_width.px());
        assert_eq!(dec.height, classic.scroll_bar_width.px());
        assert_eq!(bar.hit(dec.center()), Some(ScrollBarHit::DecArrow));
        assert_eq!(bar.hit(inc.center()), Some(ScrollBarHit::IncArrow));
        let stepped_up = bar.click_at(dec.center()).unwrap();
        let stepped_down = bar.click_at(inc.center()).unwrap();
        assert!(stepped_up < 120);
        assert!(stepped_down > 120);
        assert_eq!(bar.click_at(bar.thumb.center()), None);
    }

    #[test]
    fn classic_well_scroll_bars_sit_flush_inside_well_and_meet_at_corner_square() {
        let win98 = plinth_core::builtin_theme("Windows 95-98")
            .unwrap()
            .look()
            .theme;
        let metrics = ThumbMetrics::of(&win98);
        let content = Rect::new(0, 24, 400, 240);
        let header = 24;

        // Vertical-only inside Details: flush inside right bevel (6), under header (0), and above bottom bevel (4).
        let v_only = ScrollBar::new(
            ScrollTarget::View(ScrollAxis::Vertical),
            content,
            header,
            metrics,
            0,
            500,
            ScrollBarContext::default(),
        )
        .unwrap();
        assert_eq!(v_only.dec_button.unwrap().right(), content.right() - 6);
        assert_eq!(v_only.dec_button.unwrap().y, content.y + header);
        assert_eq!(v_only.inc_button.unwrap().bottom(), content.bottom() - 4);

        // Both vertical and horizontal: each stops flush at the 16x16 corner square inside the well.
        let both = ScrollBarContext {
            has_other_bar: true,
            has_status_bar: true,
        };
        let v_both = ScrollBar::new(
            ScrollTarget::View(ScrollAxis::Vertical),
            content,
            header,
            metrics,
            0,
            500,
            both,
        )
        .unwrap();
        let h_both = ScrollBar::new(
            ScrollTarget::DetailsColumns,
            content,
            0,
            metrics,
            0,
            200,
            both,
        )
        .unwrap();
        assert_eq!(h_both.dec_button.unwrap().x, content.x + 6);
        assert_eq!(h_both.dec_button.unwrap().bottom(), content.bottom() - 4);
        assert_eq!(
            v_both.inc_button.unwrap().bottom(),
            h_both.dec_button.unwrap().y
        );
        assert_eq!(
            h_both.inc_button.unwrap().right(),
            v_both.dec_button.unwrap().x
        );
    }

    #[test]
    fn vista_tracked_scroll_bar_respects_status_bar_and_rounded_corners() {
        let vista = plinth_core::builtin_theme("Windows Vista")
            .unwrap()
            .look()
            .theme;
        let metrics = ThumbMetrics::of(&vista);
        let content = Rect::new(0, 30, 400, 240);

        let with_status = ScrollBar::new(
            ScrollTarget::View(ScrollAxis::Vertical),
            content,
            24,
            metrics,
            0,
            500,
            ScrollBarContext {
                has_other_bar: false,
                has_status_bar: true,
            },
        )
        .unwrap();
        assert_eq!(with_status.dec_button.unwrap().y, content.y + 24);
        assert_eq!(
            with_status.inc_button.unwrap().bottom(),
            content.bottom() - 2
        );

        let without_status = ScrollBar::new(
            ScrollTarget::View(ScrollAxis::Vertical),
            content,
            24,
            metrics,
            0,
            500,
            ScrollBarContext {
                has_other_bar: false,
                has_status_bar: false,
            },
        )
        .unwrap();
        assert_eq!(
            without_status.inc_button.unwrap().bottom(),
            content.bottom() - (vista.effective_corner_radius() as i32 / 2)
        );
    }
}
