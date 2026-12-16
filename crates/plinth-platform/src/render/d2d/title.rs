//! The title bar's drawing: the icon, the title text or rename box, a
//! grouped space's tabs, and the lock glyph at the right.

use plinth_core::Rect;
use plinth_core::space::DEFAULT_TITLE_HEIGHT;
use plinth_core::theme::{
    Color, ControlStyle, FrameStyle, TitleAlignment, TitleBarStyle, TitleTextEffect,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_CLUSTER_METRICS, DWRITE_MEASURING_MODE_NATURAL, IDWriteFactory, IDWriteTextFormat,
    IDWriteTextLayout,
};
use windows_numerics::Vector2;

use super::edit::draw_edit_title;
use super::frame::{draw_aero_glass_title, draw_bevel_3d, fill_body_shape, fill_linear_gradient};
use super::geometry::{color_f, draw_text, fill_rounded, inset, rect_f, to_rect_f};
use super::privacy::draw_name;
use super::{DrawContext, Painter, PreparedScene};
use crate::render::{SpaceScene, TitlePicture};

/// The ellipsis a title cut from its start begins with.
const ELLIPSIS: &[u16] = &[0x2026];

/// One DirectWrite cluster of a title: the UTF-16 units it spans and its
/// width. A cluster is what a cut may not split: a surrogate pair, a letter
/// with its accents, an emoji sequence.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cluster {
    length: usize,
    width: f32,
}

/// A title measured once, and its last cut. A width change recuts it from
/// the kept clusters without DirectWrite; only a new title measures again.
pub(super) struct TitleCut {
    full: Vec<u16>,
    /// The font size it was measured at, which follows the display.
    size: f32,
    clusters: Vec<Cluster>,
    ellipsis: f32,
    width: f32,
    text: Vec<u16>,
}

/// Where the kept end of a title of `clusters` starts, in UTF-16 units, so
/// it fits `room` after an ellipsis `ellipsis` wide: 0 when the whole title
/// fits, and the title's length (the ellipsis alone) when no cluster does.
/// Pure, so the cut is tested without DirectWrite.
fn keep_end_start(clusters: &[Cluster], ellipsis: f32, room: f32) -> usize {
    if clusters.iter().map(|cluster| cluster.width).sum::<f32>() <= room {
        return 0;
    }
    let mut start: usize = clusters.iter().map(|cluster| cluster.length).sum();
    let mut kept = ellipsis;
    for cluster in clusters.iter().rev() {
        if kept + cluster.width > room {
            break;
        }
        kept += cluster.width;
        start -= cluster.length;
    }
    start
}

/// `title` from `start` on, after an ellipsis; the whole title at 0.
fn cut_title(title: &[u16], start: usize) -> Vec<u16> {
    if start == 0 {
        return title.to_vec();
    }
    [ELLIPSIS, &title[start..]].concat()
}

/// `text` laid out on one line in `format`, wide enough never to trim.
fn one_line(
    dwrite: &IDWriteFactory,
    format: &IDWriteTextFormat,
    text: &[u16],
    height: f32,
) -> Option<IDWriteTextLayout> {
    // SAFETY: `text` and `format` are live for the call.
    unsafe { dwrite.CreateTextLayout(text, format, f32::MAX, height) }.ok()
}

/// The clusters of `text` in `format`, or `None` when DirectWrite cannot lay
/// it out.
fn clusters(
    dwrite: &IDWriteFactory,
    format: &IDWriteTextFormat,
    text: &[u16],
    height: f32,
) -> Option<Vec<Cluster>> {
    let layout = one_line(dwrite, format, text, height)?;
    let mut count = 0u32;
    // SAFETY: a null array asks only for the count; the call then fails with
    // "not sufficient buffer", which is expected.
    unsafe {
        let _ = layout.GetClusterMetrics(None, &mut count);
    }
    let mut metrics = vec![DWRITE_CLUSTER_METRICS::default(); count as usize];
    // SAFETY: the slice is sized to the count just reported.
    unsafe { layout.GetClusterMetrics(Some(&mut metrics), &mut count) }.ok()?;
    Some(
        metrics
            .iter()
            .map(|cluster| Cluster {
                length: usize::from(cluster.length),
                width: cluster.width,
            })
            .collect(),
    )
}

impl Painter {
    /// `title` cut from its start to fit `width`. A title is measured once,
    /// in its own `format` (laid out wide, so its trimming never applies),
    /// and recut by arithmetic as the width changes, so a resize lays
    /// nothing out. A title DirectWrite cannot measure is drawn whole, and
    /// the format trims it at the end as before.
    fn title_keeping_end<'a>(
        &'a mut self,
        dwrite: &IDWriteFactory,
        format: &IDWriteTextFormat,
        title: &'a [u16],
        width: f32,
        height: f32,
    ) -> &'a [u16] {
        // SAFETY: a live format of this thread.
        let size = unsafe { format.GetFontSize() };
        if self
            .title_cut
            .as_ref()
            .is_none_or(|cut| cut.full != title || cut.size != size)
        {
            let measured = clusters(dwrite, format, title, height).zip(
                clusters(dwrite, format, ELLIPSIS, height)
                    .map(|marks| marks.iter().map(|mark| mark.width).sum()),
            );
            let (clusters, ellipsis) = measured.unwrap_or_default();
            self.title_cut = Some(TitleCut {
                full: title.to_vec(),
                size,
                clusters,
                ellipsis,
                width: f32::NAN,
                text: Vec::new(),
            });
        }
        let Some(cut) = self.title_cut.as_mut() else {
            return title;
        };
        if cut.width != width {
            cut.width = width;
            cut.text = cut_title(title, keep_end_start(&cut.clusters, cut.ellipsis, width));
        }
        &cut.text
    }
}

/// The title text's inset from the left edge, at 96 DPI, when the space has
/// no icon.
const TITLE_INSET: f32 = 12.0;
/// The gap between the title icon and the text, at 96 DPI: 6 px at the 28 px
/// title, so it scales with the bar like the icon does.
const TITLE_ICON_GAP: f32 = 6.0;
/// Segoe Fluent Icons / Segoe MDL2 Assets "Lock" glyph.
/// https://learn.microsoft.com/en-us/windows/apps/design/style/segoe-fluent-icons-font
const LOCK_GLYPH: &[u16] = &[0xE72E];
/// Segoe Fluent Icons / Segoe MDL2 Assets "Back" glyph, in both fonts.
const BACK_GLYPH: &[u16] = &[0xE72B];
/// Segoe Fluent Icons / Segoe MDL2 Assets "Add" glyph, in both fonts: the
/// placeholder of a space with no icon while its title is renamed.
const ADD_GLYPH: &[u16] = &[0xE710];
/// Segoe Fluent Icons / Segoe MDL2 Assets chevron glyphs for the fold button.
const FOLD_UP_GLYPH: &[u16] = &[0xE70E];
const FOLD_DOWN_GLYPH: &[u16] = &[0xE70D];
/// The mark where a dragged title would land, at 96 DPI on the default bar:
/// its width, and its gap from the bar's top and bottom.
const DROP_MARK_WIDTH: f32 = 2.0;
const DROP_MARK_INSET: f32 = 4.0;
/// A title tab's pill corners, as a share of its height.
const TAB_PILL_ROUNDING: f32 = 0.3;
/// The lock glyph's alpha, and its gap from the title bar's right edge.
const LOCK_ALPHA: u8 = 170;
const LOCK_MARGIN: f32 = 4.0;
const FOLD_IDLE_ALPHA: u8 = 210;

/// Where a title bar's parts go, in the space's coordinates. Pure, so the
/// layout is tested apart from the drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TitleLayout {
    /// The title text's box, or the rename box's.
    text: D2D_RECT_F,
    /// The lock glyph's square at the right, when the space is locked.
    lock: Option<D2D_RECT_F>,
}

impl TitleLayout {
    /// The layout of a title bar `width` by `height`, with a fold chevron
    /// starting at `fold_left` (`None` when hidden), a title icon or Back
    /// button ending at `icon_right` (`None` when the space has neither), and
    /// an inline filter box starting at `filter_left` (`None` when absent or
    /// replacing the title).
    fn new(
        width: f32,
        height: f32,
        locked: bool,
        fold_left: Option<f32>,
        icon_right: Option<f32>,
        filter_left: Option<f32>,
    ) -> Self {
        let scale = height / DEFAULT_TITLE_HEIGHT as f32;
        let lock_width = if locked { height } else { 0.0 };
        let left = match icon_right {
            Some(right) => right + TITLE_ICON_GAP * scale,
            None => TITLE_INSET,
        };
        let mut right_limit = fold_left.map_or(width - TITLE_INSET - lock_width, |fl| {
            fl - TITLE_INSET * 0.5
        });
        if let Some(filter_x) = filter_left {
            right_limit = right_limit.min(filter_x - TITLE_ICON_GAP * scale);
        }
        let text_right = right_limit.max(left);
        let lock_right = width - LOCK_MARGIN;
        Self {
            text: rect_f(left, 0.0, text_right, height),
            lock: locked.then(|| rect_f(lock_right - lock_width, 0.0, lock_right, height)),
        }
    }
}

/// Paints the title bar backdrop (solid, flat, gradient, or Aero glass) clipped
/// to the space's top corners, plus an optional 1 px bottom divider.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
pub(super) unsafe fn draw_title_background(
    ctx: DrawContext,
    scene: &SpaceScene,
    whole: D2D_RECT_F,
    radius: f32,
    title_height: f32,
) {
    let DrawContext { target, brush, .. } = ctx;
    let width = whole.right - whole.left;
    let bar_h = title_height.min(whole.bottom - whole.top).max(0.0);
    if bar_h <= 0.0 || width <= 0.0 {
        return;
    }
    let bar_rect = if scene.style.frame_style == FrameStyle::Bevel3D {
        rect_f(
            whole.left + 3.0,
            whole.top + 3.0,
            (whole.right - 3.0).max(whole.left + 3.0),
            (whole.top + bar_h - 2.0).max(whole.top + 3.0),
        )
    } else {
        rect_f(whole.left, whole.top, whole.right, whole.top + bar_h)
    };
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        target.PushAxisAlignedClip(&bar_rect, D2D1_ANTIALIAS_MODE_ALIASED);
        match scene.style.title_bar_style {
            TitleBarStyle::Shaded | TitleBarStyle::Solid => {
                fill_body_shape(
                    target,
                    brush,
                    whole,
                    radius,
                    scene.style.corner_rounding,
                    scene.title_fill,
                );
            }
            TitleBarStyle::HorizontalGradient => {
                fill_linear_gradient(
                    target,
                    brush,
                    Vector2::new(bar_rect.left, bar_rect.top),
                    Vector2::new(bar_rect.right, bar_rect.top),
                    &[(0.0, scene.title_fill), (1.0, scene.title_fill_end)],
                    bar_rect,
                );
            }
            TitleBarStyle::VerticalGradient => {
                let top_highlight = scene.title_fill.mix_rgb(Color::rgb(255, 255, 255), 55);
                fill_linear_gradient(
                    target,
                    brush,
                    Vector2::new(bar_rect.left, bar_rect.top),
                    Vector2::new(bar_rect.left, bar_rect.bottom),
                    &[
                        (0.0, top_highlight),
                        (0.16, scene.title_fill),
                        (0.85, scene.title_fill_end),
                        (1.0, scene.title_fill),
                    ],
                    bar_rect,
                );
            }
            TitleBarStyle::AeroGlass => {
                draw_aero_glass_title(
                    target,
                    brush,
                    bar_rect,
                    scene.title_fill,
                    scene.title_fill_end,
                );
            }
        }
        target.PopAxisAlignedClip();
        if scene.style.title_divider && !scene.folded {
            let y = (whole.top + bar_h - 0.5).max(whole.top);
            brush.SetColor(&color_f(scene.border.with_alpha(140)));
            target.DrawLine(
                Vector2::new(whole.left, y),
                Vector2::new(whole.right, y),
                brush,
                1.0,
                None,
            );
        }
    }
}

/// Draws the title bar's icon (once its image is ready), the title text or
/// rename box, and the lock glyph. A grouped space draws its tabs, with its
/// own icon and title in the active one. A title Privacy mode hides is drawn
/// as bars.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
pub(super) unsafe fn draw_title(
    painter: &mut Painter,
    ctx: DrawContext,
    prepared: &PreparedScene,
    width: f32,
    title_height: f32,
) {
    let DrawContext {
        text: formats,
        target,
        brush,
        ..
    } = ctx;
    let scene = &prepared.scene;
    let title_icon = scene.title_icon.as_ref();
    let has_picture = title_icon.is_some_and(|title| title.picture.is_some());
    let active_filter = (!scene.folded && scene.editing.is_none())
        .then_some(scene.filter_bar.as_ref())
        .flatten();
    let layout = TitleLayout::new(
        width,
        title_height,
        scene.locked,
        scene.fold_button.map(|button| button.rect.x as f32),
        // The icon sits after the Back button, so the text follows whichever
        // is drawn last; an icon still loading leaves the button's edge.
        title_icon
            .map(|title| title.rect.right())
            .or(scene.back_button.map(Rect::right))
            .map(|right| right as f32),
        active_filter
            .filter(|bar| !bar.replaces_title)
            .map(|bar| bar.rect.x as f32),
    );
    let tabs = scene.title_tabs.as_ref();
    let active_tab = tabs.and_then(crate::render::TitleTabs::active);
    let active_text_color = active_tab.map_or(scene.title_text, |tab| tab.text_color);
    let text = active_tab.map_or(layout.text, |tab| to_rect_f(tab.text));
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        if scene.title_drop.is_some() {
            brush.SetColor(&color_f(scene.hover_fill));
            target.FillRectangle(&rect_f(0.0, 0.0, width, title_height), brush);
        }
        if let (Some(back), Some(format)) = (scene.back_button, &formats.glyph_format) {
            brush.SetColor(&color_f(scene.title_text));
            target.DrawText(
                BACK_GLYPH,
                format,
                &rect_f(
                    back.x as f32,
                    back.y as f32,
                    back.right() as f32,
                    back.bottom() as f32,
                ),
                brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        if let Some(tabs) = tabs {
            target.PushAxisAlignedClip(&to_rect_f(tabs.bar), D2D1_ANTIALIAS_MODE_ALIASED);
            draw_title_tabs(painter, ctx, prepared, tabs);
        }
        if let Some(title) = title_icon {
            draw_picture(
                painter,
                ctx,
                title.picture.as_ref(),
                title.rect,
                active_text_color,
            );
        }
        if let Some(title) = title_icon.filter(|title| title.button) {
            draw_title_icon_button(ctx, prepared, title, has_picture);
        }
        if scene.editing.is_some() {
            draw_edit_title(ctx, prepared);
        } else if !active_filter.is_some_and(|bar| bar.replaces_title) {
            let title_format = if scene.style.title_alignment == TitleAlignment::Center
                && tabs.is_none()
                && active_filter.is_none()
            {
                &formats.title_center_format
            } else {
                &formats.title_format
            };
            let title = if scene.title_keeps_end {
                painter.title_keeping_end(
                    &formats.dwrite,
                    title_format,
                    &prepared.title,
                    text.right - text.left,
                    title_height,
                )
            } else {
                &prepared.title
            };
            match scene.style.title_text_effect {
                TitleTextEffect::DropShadow => {
                    draw_text(
                        target,
                        brush,
                        title,
                        title_format,
                        rect_f(
                            text.left + 1.0,
                            text.top + 1.0,
                            text.right + 1.0,
                            text.bottom + 1.0,
                        ),
                        Color::rgba(0, 0, 0, 175),
                        None,
                    );
                }
                TitleTextEffect::GlassGlow => {
                    let outer = Color::rgba(255, 255, 255, 48);
                    for (dx, dy) in [(-2.0, -1.0), (2.0, -1.0), (-2.0, 1.0), (2.0, 1.0)] {
                        draw_text(
                            target,
                            brush,
                            title,
                            title_format,
                            rect_f(
                                text.left + dx,
                                text.top + dy,
                                text.right + dx,
                                text.bottom + dy,
                            ),
                            outer,
                            None,
                        );
                    }
                    let inner = Color::rgba(255, 255, 255, 115);
                    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                        draw_text(
                            target,
                            brush,
                            title,
                            title_format,
                            rect_f(
                                text.left + dx,
                                text.top + dy,
                                text.right + dx,
                                text.bottom + dy,
                            ),
                            inner,
                            None,
                        );
                    }
                }
                TitleTextEffect::None => {}
            }
            let fallback_shadow = if scene.style.title_text_effect == TitleTextEffect::None {
                scene.text_shadow
            } else {
                None
            };
            draw_name(
                ctx,
                scene.masked.titles,
                title,
                title_format,
                text,
                active_text_color,
                fallback_shadow,
            );
        }
        if tabs.is_some() {
            target.PopAxisAlignedClip();
        }
        if let Some(bar) = active_filter {
            painter.draw_filter_bar(ctx, prepared, bar);
        }
        if let (Some(button), Some(format)) = (scene.fold_button, &formats.glyph_format) {
            let rect = rect_f(
                button.rect.x as f32,
                button.rect.y as f32,
                button.rect.right() as f32,
                button.rect.bottom() as f32,
            );
            if button.hovered {
                let radius = (rect.bottom - rect.top) * 0.2;
                brush.SetColor(&color_f(scene.hover_fill));
                target.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect,
                        radiusX: radius,
                        radiusY: radius,
                    },
                    brush,
                );
            }
            let alpha = if button.hovered { 255 } else { FOLD_IDLE_ALPHA };
            let glyph = if button.folded {
                FOLD_DOWN_GLYPH
            } else {
                FOLD_UP_GLYPH
            };
            brush.SetColor(&color_f(scene.title_text.fade(alpha)));
            target.DrawText(
                glyph,
                format,
                &rect,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        if let (Some(lock), Some(format)) = (layout.lock, &formats.glyph_format) {
            brush.SetColor(&color_f(scene.title_text.fade(LOCK_ALPHA)));
            target.DrawText(
                LOCK_GLYPH,
                format,
                &lock,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        if let Some(mark) = scene.title_drop {
            let scale = title_height / DEFAULT_TITLE_HEIGHT as f32;
            let half = DROP_MARK_WIDTH * scale / 2.0;
            let inset = DROP_MARK_INSET * scale;
            let x = mark as f32;
            fill_rounded(
                target,
                brush,
                rect_f(x - half, inset, x + half, title_height - inset),
                half,
                scene.check_fill,
            );
        }
    }
}

/// Draws a title icon's `picture` in `rect`: an image's pixels, or a symbol
/// in the glyph font and `color`. Nothing while the picture is not ready.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
unsafe fn draw_picture(
    painter: &mut Painter,
    ctx: DrawContext,
    picture: Option<&TitlePicture>,
    rect: Rect,
    color: Color,
) {
    let DrawContext {
        text: formats,
        target,
        brush,
        ..
    } = ctx;
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        match picture {
            Some(TitlePicture::Image(icon)) => {
                if let Some(bitmap) = painter.bitmap_for(target, icon) {
                    target.DrawBitmap(
                        &bitmap,
                        Some(&to_rect_f(rect)),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }
            }
            Some(TitlePicture::Symbol(symbol)) => {
                if let Some(format) = &formats.glyph_format {
                    brush.SetColor(&color_f(color));
                    target.DrawText(
                        std::slice::from_ref(symbol),
                        format,
                        &to_rect_f(rect),
                        brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
            None => {}
        }
    }
}

/// Draws a grouped space's tabs: the active one's pill in its member's tint,
/// a hovered one's in the hover fill, and every other tab's icon and label.
/// The active tab's icon and label are the title's, drawn after under the
/// same `tabs.bar` clip.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`, with `tabs.bar`
/// clipped by the caller.
unsafe fn draw_title_tabs(
    painter: &mut Painter,
    ctx: DrawContext,
    prepared: &PreparedScene,
    tabs: &crate::render::TitleTabs,
) {
    let DrawContext {
        text: formats,
        target,
        brush,
        ..
    } = ctx;
    let scene = &prepared.scene;
    // SAFETY: caller is inside BeginDraw/EndDraw and clipped to `tabs.bar`.
    unsafe {
        for (tab, label) in tabs.tabs.iter().zip(&prepared.title_tab_labels) {
            let pill = to_rect_f(tab.rect);
            let control = scene.style.control_style;
            let radius = match control {
                ControlStyle::Classic | ControlStyle::Flat => 0.0,
                ControlStyle::Aero | ControlStyle::Luna => 2.5,
                ControlStyle::Fluent => (pill.bottom - pill.top) * TAB_PILL_ROUNDING,
            };
            if control == ControlStyle::Classic {
                brush.SetColor(&color_f(tab.fill));
                target.FillRectangle(&pill, brush);
                draw_bevel_3d(target, brush, pill, tab.active);
                if tab.active {
                    continue;
                }
            } else if tab.active {
                fill_rounded(target, brush, pill, radius, tab.fill);
                if tab.border.a > 0 {
                    brush.SetColor(&color_f(tab.border));
                    target.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: inset(pill, 0.5),
                            radiusX: (radius - 0.5).max(0.0),
                            radiusY: (radius - 0.5).max(0.0),
                        },
                        brush,
                        1.0,
                        None,
                    );
                }
                continue;
            } else if tab.hovered {
                fill_rounded(target, brush, pill, radius, scene.hover_fill);
            }
            draw_picture(
                painter,
                ctx,
                tab.icon.as_ref(),
                tab.icon_rect,
                tab.text_color,
            );
            draw_name(
                ctx,
                scene.masked.titles,
                label,
                &formats.title_format,
                to_rect_f(tab.text),
                tab.text_color,
                scene.text_shadow,
            );
        }
    }
}

/// Draws the title icon as a button while the title is renamed (D16): the
/// hover fill behind it, and, for a space with no icon, a rounded outline with
/// Segoe Fluent's "Add" glyph where the picture would be.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
unsafe fn draw_title_icon_button(
    ctx: DrawContext,
    prepared: &PreparedScene,
    title: &crate::render::TitleIcon,
    has_picture: bool,
) {
    let DrawContext {
        text: formats,
        target,
        brush,
        ..
    } = ctx;
    let scene = &prepared.scene;
    let icon = rect_f(
        title.rect.x as f32,
        title.rect.y as f32,
        title.rect.right() as f32,
        title.rect.bottom() as f32,
    );
    let radius = (icon.bottom - icon.top) * 0.2;
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        if title.hovered {
            brush.SetColor(&color_f(scene.hover_fill));
            target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: icon,
                    radiusX: radius,
                    radiusY: radius,
                },
                brush,
            );
        }
        if has_picture {
            return;
        }
        brush.SetColor(&color_f(scene.title_text.fade(90)));
        target.DrawRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: inset(icon, 0.5),
                radiusX: radius,
                radiusY: radius,
            },
            brush,
            1.0,
            None,
        );
        if let Some(format) = &formats.glyph_format {
            brush.SetColor(&color_f(scene.title_text.fade(160)));
            target.DrawText(
                ADD_GLYPH,
                format,
                &icon,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cuts `text` to `room` units with a measure of one unit per character
    /// and per ellipsis, each `char` being one cluster.
    fn cut_to(text: &str, room: f32) -> String {
        let title: Vec<u16> = text.encode_utf16().collect();
        let clusters: Vec<Cluster> = text
            .chars()
            .map(|ch| Cluster {
                length: ch.len_utf16(),
                width: 1.0,
            })
            .collect();
        String::from_utf16(&cut_title(&title, keep_end_start(&clusters, 1.0, room))).unwrap()
    }

    #[test]
    fn a_title_that_fits_is_kept_whole() {
        assert_eq!(cut_to("Downloads", 9.0), "Downloads");
        assert_eq!(cut_to("", 0.0), "", "an empty title");
    }

    #[test]
    fn a_long_title_keeps_its_end() {
        assert_eq!(cut_to("Downloads › 2026 › Invoices", 12.0), "… › Invoices");
        assert_eq!(cut_to("Downloads › Invoices", 1.0), "…");
        assert_eq!(
            cut_to("Downloads", 0.0),
            "…",
            "nothing fits but the ellipsis"
        );
    }

    #[test]
    fn a_cut_never_splits_a_cluster() {
        // "𝄞" is a surrogate pair, and "é" written as "e" and a combining
        // accent is one cluster of two units: a cut keeps either whole.
        assert_eq!(cut_to("ab𝄞cd", 4.0), "…𝄞cd");
        assert_eq!(cut_to("ab𝄞cd", 3.0), "…cd");
        let accented = [
            Cluster {
                length: 1,
                width: 1.0,
            },
            Cluster {
                length: 2,
                width: 1.0,
            },
            Cluster {
                length: 1,
                width: 1.0,
            },
        ];
        let title: Vec<u16> = "ae\u{301}x".encode_utf16().collect();
        // A half-wide ellipsis leaves room for "é" and "x" but not "a".
        assert_eq!(
            cut_title(&title, keep_end_start(&accented, 0.5, 2.6)),
            "…e\u{301}x".encode_utf16().collect::<Vec<_>>()
        );
    }

    #[test]
    fn an_unlocked_title_spans_the_bar_inside_its_insets() {
        let layout = TitleLayout::new(240.0, 28.0, false, None, None, None);
        assert_eq!(
            layout.text,
            rect_f(TITLE_INSET, 0.0, 240.0 - TITLE_INSET, 28.0)
        );
        assert_eq!(layout.lock, None);
    }

    #[test]
    fn an_icon_pushes_the_title_past_its_gap() {
        // A 10 px inset and a 16 px icon: the text starts at 10 + 16 + 6.
        let layout = TitleLayout::new(240.0, 28.0, false, None, Some(26.0), None);
        assert_eq!(layout.text.left, 32.0);
        // A 42 px bar scales the gap like the icon.
        let scaled = TitleLayout::new(240.0, 42.0, false, None, Some(39.0), None);
        assert_eq!(scaled.text.left, 48.0);
    }

    #[test]
    fn a_locked_title_leaves_a_square_for_the_lock_at_the_right() {
        let layout = TitleLayout::new(240.0, 28.0, true, None, None, None);
        let lock = layout.lock.expect("a lock");
        assert_eq!(lock.right, 240.0 - LOCK_MARGIN);
        assert_eq!(lock.right - lock.left, 28.0, "square");
        assert_eq!(layout.text.right, 240.0 - TITLE_INSET - 28.0);
    }

    #[test]
    fn a_fold_button_reserves_space_and_never_inverts_narrow_bars() {
        let layout = TitleLayout::new(240.0, 28.0, false, Some(212.0), None, None);
        assert_eq!(layout.text.right, 212.0 - TITLE_INSET * 0.5);
        let narrow = TitleLayout::new(24.0, 28.0, true, Some(4.0), Some(18.0), None);
        assert!(narrow.text.right >= narrow.text.left);
    }

    #[test]
    fn a_narrow_title_never_turns_inside_out() {
        let layout = TitleLayout::new(20.0, 28.0, true, None, None, None);
        assert!(layout.text.right >= layout.text.left);
    }

    #[test]
    fn an_inline_filter_box_bounds_title_text_without_inverting() {
        let layout = TitleLayout::new(360.0, 28.0, false, Some(334.0), Some(26.0), Some(190.0));
        assert_eq!(layout.text.left, 32.0);
        assert_eq!(layout.text.right, 190.0 - TITLE_ICON_GAP);

        let tight = TitleLayout::new(100.0, 28.0, true, Some(40.0), Some(32.0), Some(20.0));
        assert!(tight.text.right >= tight.text.left);
    }
}
