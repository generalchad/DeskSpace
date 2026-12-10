//! Draws one item cell (highlight, icon, label, and check box) and the
//! rubber-band marquee.

use super::edit::{EDIT_MAX_HEIGHT, EditArea, draw_edit_buffer};
use super::geometry::{color_f, draw_text, rect_f, to_rect_f};
use super::*;
use crate::render::{DetailsColumnKind, DetailsView, ItemLayout, ItemMetrics, item_check_box};
use deskspace_core::CloudStatus;

/// The selection box fill's alpha, a translucent shade of its color like
/// Explorer's rubber band.
const MARQUEE_FILL_ALPHA: u8 = 70;
/// The selection box border's alpha, close to solid.
const MARQUEE_BORDER_ALPHA: u8 = 200;
const CELL_INSET: f32 = crate::render::ITEM_FRAME_INSET as f32;
const FRAME_GAP: f32 = crate::render::ITEM_FRAME_GAP as f32;
const HIGHLIGHT_RADIUS: f32 = 4.0;
/// The space between an icon cell's label and its highlight's sides.
const LABEL_INSET: f32 = 4.0;

/// How wide the label's box is in an icon cell `cell_width` wide: the
/// highlight's width less the inset at each side. A label's line count is
/// measured in this width, so it must be the one the label is drawn in.
pub(super) fn grid_label_width(cell_width: f32) -> f32 {
    cell_width - FRAME_GAP - 2.0 * LABEL_INSET
}

/// One item's strings, as the painter draws them.
#[derive(Clone, Copy)]
pub(super) struct ItemText<'a> {
    pub(super) label: &'a [u16],
    /// How many lines the label takes in an icon cell: one or two.
    pub(super) lines: u8,
    /// The Details cells after Name.
    pub(super) cells: &'a [Vec<u16>],
}
/// The focus rectangle's alpha.
const FOCUS_ALPHA: u8 = 220;
/// The check box's corner radius and tick width, as shares of its side.
const CHECK_RADIUS_SHARE: f32 = 0.19;
const CHECK_STROKE_SHARE: f32 = 0.12;
/// The tick's three points, as shares of the box's side from its top-left.
const TICK: [(f32, f32); 3] = [(0.22, 0.52), (0.43, 0.74), (0.80, 0.26)];
const TICK_COLOR: Color = Color::rgb(255, 255, 255);
/// An unchecked box: light, with a dark border that shows on any backdrop.
const UNCHECKED_FILL: Color = Color::rgba(255, 255, 255, 210);
const UNCHECKED_BORDER: Color = Color::rgba(0, 0, 0, 150);
/// The opacity of a tile's type and size lines, dimmed under its name.
const TILE_META_ALPHA: u8 = 150;
/// The opacity of a Content row's labelled details.
const CONTENT_META_ALPHA: u8 = 170;
/// The opacity of the subtle 1 px border drawn around opaque thumbnails.
const THUMBNAIL_BORDER_ALPHA: u8 = 45;
/// The opacity of the separator under a Content row.
const CONTENT_SEPARATOR_ALPHA: u8 = 40;
/// Segoe Fluent Icons / Segoe MDL2 Assets code points for OneDrive Status
/// cells, chosen because both fonts carry them:
/// - `0xE753` ("Cloud") for online-only placeholders
/// - `0xE930` ("Completed") for locally available items
/// - `0xF137` ("StatusCircleInner") + `0xF13E` ("StatusCircleCheckmark")
///   layered for pinned always-available items.
const CLOUD_GLYPH: &[u16] = &[0xE753];
const COMPLETED_GLYPH: &[u16] = &[0xE930];
const STATUS_CIRCLE_INNER_GLYPH: &[u16] = &[0xF137];
const STATUS_CIRCLE_CHECKMARK_GLYPH: &[u16] = &[0xF13E];
/// Fluent OneDrive cloud/status colors (provisional until measured on screen
/// against Explorer in light and dark mode).
const STATUS_CLOUD_LIGHT: Color = Color::rgb(0x00, 0x78, 0xD4);
const STATUS_CLOUD_DARK: Color = Color::rgb(0x4C, 0xC2, 0xFF);
const STATUS_GREEN_LIGHT: Color = Color::rgb(0x10, 0x7C, 0x10);
const STATUS_GREEN_DARK: Color = Color::rgb(0x6C, 0xCB, 0x5F);
const STATUS_CHECKMARK_FILL: Color = Color::rgb(255, 255, 255);
/// Measured 96-DPI size and trailing gap for inline OneDrive status glyphs
/// beside item labels in non-Details views.
const STATUS_GLYPH_SIZE: f32 = 12.0;
const STATUS_GLYPH_GAP: f32 = 3.0;

/// Horizontal width reserved before line 1 of an item label for an inline
/// OneDrive status glyph at `metrics.text_dpi`, or `0.0` when `status` is
/// `None`.
pub(super) fn inline_status_prefix(status: CloudStatus, metrics: ItemMetrics) -> f32 {
    if status == CloudStatus::None {
        return 0.0;
    }
    let display = metrics.text_dpi as f32 / crate::render::BASE_DPI as f32;
    ((STATUS_GLYPH_SIZE + STATUS_GLYPH_GAP) * display).round()
}

/// Draws the rubber-band selection rectangle over empty space.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `target`.
pub(super) unsafe fn draw_marquee(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    marquee: Rect,
    color: Color,
    border: bool,
) {
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        let rect = to_rect_f(marquee);
        brush.SetColor(&color_f(color.with_alpha(MARQUEE_FILL_ALPHA)));
        target.FillRectangle(&rect, brush);
        if border {
            brush.SetColor(&color_f(color.with_alpha(MARQUEE_BORDER_ALPHA)));
            target.DrawRectangle(&rect, brush, 1.0, None);
        }
    }
}

/// Draws one item cell: highlight, icon, and label. Shared by the space
/// painter and `render_items`, so a drag image is exactly what the space shows.
pub(super) unsafe fn draw_item(
    ctx: DrawContext,
    scene: &SpaceScene,
    item: &ItemVisual,
    text: ItemText,
    icon: Option<&ID2D1Bitmap>,
    edit: Option<&[u16]>,
) {
    let DrawContext {
        graphics,
        target,
        brush,
        ..
    } = ctx;
    let ItemText {
        label,
        lines,
        cells,
    } = text;
    let cell = to_rect_f(item.rect);
    let metrics = scene.metrics;
    let layout = CellLayout::new(
        cell,
        metrics,
        scene.label_size,
        lines,
        scene.item_layout,
        scene.details.as_ref(),
        item.cloud_status,
    );
    let highlight = match item.state {
        ItemState::Normal | ItemState::Dragged => None,
        ItemState::Hovered => Some(scene.hover_fill),
        ItemState::Selected => Some(scene.selected_fill),
    };
    let alpha = if item.state == ItemState::Dragged {
        DRAGGED_ALPHA
    } else if item.cut {
        CUT_ALPHA
    } else {
        255
    };
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        if let Some(color) = highlight {
            brush.SetColor(&color_f(color));
            target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: layout.frame,
                    radiusX: HIGHLIGHT_RADIUS,
                    radiusY: HIGHLIGHT_RADIUS,
                },
                brush,
            );
        }

        if let Some(bitmap) = icon {
            let draw_rect = item.icon.as_ref().map_or(layout.icon, |meta| {
                fit_icon_rect(
                    layout.icon,
                    meta.width(),
                    meta.height(),
                    meta.is_thumbnail(),
                    scene.item_layout,
                )
            });
            target.DrawBitmap(
                bitmap,
                Some(&draw_rect),
                alpha as f32 / 255.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
            if item
                .icon
                .as_ref()
                .is_some_and(|meta| meta.is_thumbnail() && meta.is_opaque())
            {
                let border = super::geometry::inset(draw_rect, 0.5);
                if border.right > border.left && border.bottom > border.top {
                    brush.SetColor(&color_f(
                        scene
                            .item_text
                            .with_alpha(THUMBNAIL_BORDER_ALPHA)
                            .fade(alpha),
                    ));
                    target.DrawRectangle(&border, brush, 1.0, None);
                }
            }
        }
        // Explorer shows a check box while pointing at the item, and keeps it
        // while the item stays selected (independent item check boxes are
        // shown always); a dragged slot is faded and shows no box.
        let show_box = item.state != ItemState::Dragged
            && (scene.check_boxes_persistent || item.checked || item.hovered);
        if scene.show_check_boxes && show_box {
            draw_check_box(ctx, layout.check_box, item.checked, scene.check_fill);
        }
        if edit.is_none()
            && let Some(status_rect) = layout.status_icon
        {
            draw_cloud_status(ctx, scene, item.cloud_status, status_rect, alpha);
        }
        draw_item_label(ctx, scene, item, label, edit, layout, alpha);

        match scene.item_layout {
            ItemLayout::Details => draw_details_cells(ctx, scene, item, cells, cell, alpha),
            ItemLayout::Tiles => draw_tile_lines(ctx, scene, cells, layout, cell, alpha),
            ItemLayout::Content => draw_content_meta(ctx, scene, cells, layout, cell, alpha),
            ItemLayout::Grid => {}
            ItemLayout::Inline => {}
        }

        // A dotted rectangle marks the item with keyboard focus, as Explorer
        // draws on a focused view item. A faded dragged slot keeps none.
        if scene.focused_item == Some(item.id) && item.state != ItemState::Dragged {
            brush.SetColor(&color_f(scene.item_text.with_alpha(FOCUS_ALPHA)));
            target.DrawRectangle(&layout.frame, brush, 1.0, Some(&graphics.focus_stroke));
        }
    }
}

/// Draws an item's label, or the open rename box over it.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
unsafe fn draw_item_label(
    ctx: DrawContext,
    scene: &SpaceScene,
    item: &ItemVisual,
    label: &[u16],
    edit: Option<&[u16]>,
    layout: CellLayout,
    alpha: u8,
) {
    let DrawContext {
        text: formats,
        target,
        brush,
        ..
    } = ctx;
    let Some(label_rect) = layout.label else {
        return;
    };
    // The format a name is measured in too (`label_widths`).
    let format = if scene.item_layout == ItemLayout::Grid
        && layout.status_icon.is_some()
        && edit.is_none()
    {
        formats.grid_leading_label_format_for(scene.label_size)
    } else {
        formats.item_label_format_for(scene.label_size, scene.item_layout)
    };
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        if let (Some(buffer), Some((_, text_edit))) = (edit, &scene.editing_item) {
            // Explorer's rename box wraps the whole name and grows downward
            // over the items below it, so lay it out in the label's width
            // but a tall box; in an icon cell the box spans that width with
            // the name centred, while a row's box hugs the name.
            draw_edit_buffer(
                ctx,
                text_edit,
                buffer,
                format,
                layout.edit,
                scene.edit,
                scene.caret_visible,
            );
        } else {
            draw_text(
                target,
                brush,
                label,
                format,
                label_rect,
                item.label_color.unwrap_or(scene.item_text).fade(alpha),
                scene.text_shadow.map(|shadow| shadow.fade(alpha)),
            );
        }
    }
}

/// Draws the other columns' text or status glyph under a Details row's name.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
unsafe fn draw_details_cells(
    ctx: DrawContext,
    scene: &SpaceScene,
    item: &ItemVisual,
    cells: &[Vec<u16>],
    cell: D2D_RECT_F,
    alpha: u8,
) {
    let DrawContext {
        text: formats,
        target,
        brush,
        ..
    } = ctx;
    let Some(details_view) = &scene.details else {
        return;
    };
    let pad = details_view.cell_pad as f32;
    let content_left = scene.content_left();
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        for (column, text) in details_view.columns.iter().skip(1).zip(cells) {
            let cell_rect = rect_f(
                content_left + column.rect.x as f32 + pad,
                cell.top,
                content_left + column.rect.right() as f32 - pad,
                cell.bottom,
            );
            match column.kind {
                DetailsColumnKind::Text => {
                    let format = match column.align {
                        ColumnAlign::Left => &formats.details_format,
                        ColumnAlign::Right => &formats.details_right_format,
                    };
                    draw_text(
                        target,
                        brush,
                        text,
                        format,
                        cell_rect,
                        item.label_color.unwrap_or(scene.item_text).fade(alpha),
                        scene.text_shadow.map(|shadow| shadow.fade(alpha)),
                    );
                }
                DetailsColumnKind::CloudStatus => {
                    draw_cloud_status(ctx, scene, item.cloud_status, cell_rect, alpha);
                }
            }
        }
    }
}

/// Draws the OneDrive availability glyph for `status` inside `cell_rect`.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
unsafe fn draw_cloud_status(
    ctx: DrawContext,
    scene: &SpaceScene,
    status: CloudStatus,
    cell_rect: D2D_RECT_F,
    alpha: u8,
) {
    if status == CloudStatus::None || cell_rect.right <= cell_rect.left {
        return;
    }
    let Some(format) = &ctx.text.glyph_format else {
        return;
    };
    let dark = scene.item_text.luminance() > 0.5;
    let blue = if dark {
        STATUS_CLOUD_DARK
    } else {
        STATUS_CLOUD_LIGHT
    };
    let green = if dark {
        STATUS_GREEN_DARK
    } else {
        STATUS_GREEN_LIGHT
    };
    let width = (cell_rect.right - cell_rect.left).min(scene.metrics.icon_size as f32);
    let glyph_rect = rect_f(
        cell_rect.left,
        cell_rect.top,
        cell_rect.left + width,
        cell_rect.bottom,
    );
    // SAFETY: caller is inside BeginDraw/EndDraw; `format` is a live text format.
    unsafe {
        let draw_glyph = |glyph: &[u16], color: Color| {
            ctx.brush.SetColor(&color_f(color.fade(alpha)));
            ctx.target.DrawText(
                glyph,
                format,
                &glyph_rect,
                ctx.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        };
        match status {
            CloudStatus::None => {}
            CloudStatus::OnlineOnly => draw_glyph(CLOUD_GLYPH, blue),
            CloudStatus::Available => draw_glyph(COMPLETED_GLYPH, green),
            CloudStatus::AlwaysAvailable => {
                draw_glyph(STATUS_CIRCLE_INNER_GLYPH, green);
                draw_glyph(STATUS_CIRCLE_CHECKMARK_GLYPH, STATUS_CHECKMARK_FILL);
            }
        }
    }
}

/// Draws a tile's type and size, dimmed under its name.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
unsafe fn draw_tile_lines(
    ctx: DrawContext,
    scene: &SpaceScene,
    cells: &[Vec<u16>],
    layout: CellLayout,
    cell: D2D_RECT_F,
    alpha: u8,
) {
    let DrawContext {
        text: formats,
        target,
        brush,
        ..
    } = ctx;
    let metrics = scene.metrics;
    let line_height = layout.line_height;
    let label_top = layout.label_top;
    let name_left = layout.name_left;
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        for (index, text) in cells.iter().enumerate().take(2) {
            let top = label_top + (index as f32 + 1.0) * line_height;
            draw_text(
                target,
                brush,
                text,
                &formats.details_format,
                rect_f(
                    name_left,
                    top,
                    cell.right - metrics.inline_inset as f32,
                    top + line_height,
                ),
                scene.item_text.fade(TILE_META_ALPHA),
                scene.text_shadow.map(|shadow| shadow.fade(alpha)),
            );
        }
    }
}

/// Draws a Content row's labelled details and the separator under it.
///
/// # Safety
/// Call between `BeginDraw` and `EndDraw` on `ctx.target`.
unsafe fn draw_content_meta(
    ctx: DrawContext,
    scene: &SpaceScene,
    cells: &[Vec<u16>],
    layout: CellLayout,
    cell: D2D_RECT_F,
    alpha: u8,
) {
    let DrawContext {
        text: formats,
        target,
        brush,
        ..
    } = ctx;
    let metrics = scene.metrics;
    let meta_left = layout.meta_left;
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        let mid = meta_left + (cell.right - meta_left) / 2.0;
        let inset = metrics.inline_inset as f32;
        for (index, text) in cells.iter().enumerate().take(2) {
            let (left, right) = if index == 0 {
                (meta_left, mid - inset)
            } else {
                (mid, cell.right - inset)
            };
            draw_text(
                target,
                brush,
                text,
                &formats.details_right_format,
                rect_f(left, cell.top, right, cell.bottom),
                scene.item_text.fade(CONTENT_META_ALPHA),
                scene.text_shadow.map(|shadow| shadow.fade(alpha)),
            );
        }
        brush.SetColor(&color_f(scene.item_text.fade(CONTENT_SEPARATOR_ALPHA)));
        target.DrawLine(
            Vector2::new(cell.left, cell.bottom - 0.5),
            Vector2::new(cell.right, cell.bottom - 0.5),
            brush,
            1.0,
            None,
        );
    }
}

/// Where an item cell's parts go, in the scene's coordinates. Pure, so the
/// layout is tested apart from the drawing. The cell's shape follows the
/// space's view (`ItemLayout`): a grid centers the icon over its label, with a
/// highlight that hugs the two as Explorer's does, while Small, List, Details,
/// Tiles, and Content put the icon beside the name in a highlight as large as
/// the cell.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CellLayout {
    /// Where the highlight and the focus rectangle go.
    frame: D2D_RECT_F,
    /// The icon, centred on whole pixels.
    icon: D2D_RECT_F,
    check_box: CheckBoxRect,
    /// Inline cloud status glyph rect before line 1 in non-Details views.
    status_icon: Option<D2D_RECT_F>,
    /// The label's box; `None` when the cell has no room below the icon.
    label: Option<D2D_RECT_F>,
    /// The rename box's: the label's width, and tall enough to grow over
    /// the items below. Explorer spans an icon cell's label, and a row's box
    /// hugs its name.
    edit: EditArea,
    /// The first label line's top and its height, for the extra rows Details,
    /// Tiles, and Content draw below the name.
    label_top: f32,
    line_height: f32,
    /// The name's left edge, and where a Content row's details begin.
    name_left: f32,
    meta_left: f32,
}

impl CellLayout {
    /// The layout of `row`, an item's cell, at `metrics` in `mode`, with its
    /// label at `label_size` percent (`LABEL_SIZE_RANGE`) taking
    /// `label_lines` lines (one or two; only a grid's label wraps). `details`
    /// gives Details view's name column and how far it is scrolled sideways.
    fn new(
        row: D2D_RECT_F,
        metrics: ItemMetrics,
        label_size: u8,
        label_lines: u8,
        mode: ItemLayout,
        details: Option<&DetailsView>,
        cloud_status: CloudStatus,
    ) -> Self {
        // A Details row's check box, icon, and name move with Name's column
        // as the columns scroll sideways, as `DetailsView::row_contents`
        // moves them for the hit tests; its highlight stays on the row.
        let shift = details.map_or(0.0, |details| details.scroll_x as f32);
        let cell = rect_f(row.left - shift, row.top, row.right - shift, row.bottom);
        let icon_size = metrics.icon_size as f32;
        // A grid centers the icon over its label; every other view puts the
        // check box, then the icon, then the name on one line, vertically
        // centered.
        let beside_icon = !matches!(mode, ItemLayout::Grid);
        let (icon_left, icon_top) = if beside_icon {
            let left = cell.left
                + (metrics.inline_inset + metrics.check_box_size + metrics.inline_gap) as f32;
            let top = cell.top + ((cell.bottom - cell.top - icon_size) / 2.0).round();
            (left, top)
        } else {
            let width = (cell.right - cell.left) as i32;
            (
                cell.left + metrics.grid_icon_left(width) as f32,
                cell.top + metrics.icon_top as f32,
            )
        };
        let line_height = metrics.label_line_height(label_size);
        let inset = metrics.inline_inset as f32;
        let center_y = (cell.top + cell.bottom) / 2.0;
        let name_left = icon_left + icon_size + metrics.inline_gap as f32;
        // A content row keeps a right-hand area for its labelled details; the
        // width follows the icon size, so it scales with the display.
        let meta_left = if mode == ItemLayout::Content {
            (cell.right - (360.0 * icon_size / 16.0))
                .max(cell.left + (cell.right - cell.left) * 0.4)
        } else {
            cell.right
        };
        let (mut label_left, label_top, label_right, lines) = match mode {
            ItemLayout::Details => {
                let name = details.and_then(|details| details.columns.first());
                let right = name.map_or(cell.right - inset, |column| {
                    column.rect.right() as f32 - details.map_or(0, |d| d.cell_pad) as f32
                });
                (
                    name_left,
                    (center_y - line_height / 2.0).round(),
                    right,
                    1.0,
                )
            }
            ItemLayout::Tiles => (
                name_left,
                (center_y - line_height * 1.5).round(),
                cell.right - inset,
                1.0,
            ),
            ItemLayout::Content => (
                name_left,
                (center_y - line_height / 2.0).round(),
                meta_left - metrics.inline_gap as f32,
                1.0,
            ),
            ItemLayout::Inline => (
                name_left,
                (center_y - line_height / 2.0).round(),
                cell.right - inset,
                1.0,
            ),
            ItemLayout::Grid => (
                cell.left + LABEL_INSET,
                icon_top + icon_size + metrics.label_gap as f32,
                cell.left + LABEL_INSET + grid_label_width(cell.right - cell.left),
                label_lines.clamp(1, 2) as f32,
            ),
        };
        let label_bottom = (label_top + lines * line_height).min(cell.bottom);
        let edit_rect = rect_f(
            label_left,
            label_top,
            label_right,
            label_top + EDIT_MAX_HEIGHT,
        );
        let status_icon = if cloud_status != CloudStatus::None
            && mode != ItemLayout::Details
            && label_bottom > label_top
        {
            let display = metrics.text_dpi as f32 / crate::render::BASE_DPI as f32;
            let glyph_w = (STATUS_GLYPH_SIZE * display).round();
            let prefix = inline_status_prefix(cloud_status, metrics);
            if label_right - label_left > prefix + glyph_w {
                let rect = rect_f(
                    label_left,
                    label_top,
                    label_left + glyph_w,
                    (label_top + line_height).min(label_bottom),
                );
                label_left += prefix;
                Some(rect)
            } else {
                None
            }
        } else {
            None
        };
        // A grid's highlight hugs the icon and the lines its own label takes,
        // and stops short of the next cell; a row's or a tile's sits evenly
        // inside its cell.
        let frame = if beside_icon {
            super::geometry::inset(row, CELL_INSET)
        } else {
            let height = metrics.grid_frame_height(label_lines, label_size) as f32;
            rect_f(
                row.left,
                row.top,
                row.right - FRAME_GAP,
                (row.top + height).min(row.bottom - FRAME_GAP),
            )
        };
        let in_cell = Rect::new(
            0,
            0,
            (cell.right - cell.left) as i32,
            (cell.bottom - cell.top) as i32,
        );
        let check_box = item_check_box(in_cell, metrics, mode);
        let check_box = CheckBoxRect {
            left: cell.left + check_box.x as f32,
            top: cell.top + check_box.y as f32,
            size: check_box.width as f32,
        };
        Self {
            frame,
            icon: rect_f(
                icon_left,
                icon_top,
                icon_left + icon_size,
                icon_top + icon_size,
            ),
            check_box,
            status_icon,
            label: (label_bottom > label_top)
                .then(|| rect_f(label_left, label_top, label_right, label_bottom)),
            edit: if beside_icon {
                EditArea::text(edit_rect)
            } else {
                EditArea::label(edit_rect)
            },
            label_top,
            line_height,
            name_left,
            meta_left,
        }
    }
}

/// Where an item's check box is drawn: its top-left corner and side length,
/// from `item_check_box`, which the hit tests use too.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CheckBoxRect {
    left: f32,
    top: f32,
    size: f32,
}

/// Draws Explorer's item check box. Checked, it is
/// filled with the accent (`check_fill`) and shows a white tick, as Windows
/// draws a checked box; unchecked, it is a light box with a dark border that
/// stays visible on any backdrop.
unsafe fn draw_check_box(
    ctx: DrawContext,
    check_box: CheckBoxRect,
    checked: bool,
    check_fill: Color,
) {
    let DrawContext { target, brush, .. } = ctx;
    let CheckBoxRect { left, top, size } = check_box;
    let rect = rect_f(left, top, left + size, top + size);
    let radius = (size * CHECK_RADIUS_SHARE).max(1.0);
    let rounded = D2D1_ROUNDED_RECT {
        rect,
        radiusX: radius,
        radiusY: radius,
    };
    let point = |(x, y): (f32, f32)| Vector2::new(left + size * x, top + size * y);
    // SAFETY: caller is inside BeginDraw/EndDraw.
    unsafe {
        if checked {
            // Explorer fills a checked box with the accent and no border.
            brush.SetColor(&color_f(check_fill.with_alpha(255)));
            target.FillRoundedRectangle(&rounded, brush);
            brush.SetColor(&color_f(TICK_COLOR));
            let stroke = (size * CHECK_STROKE_SHARE).max(1.0);
            for [from, to] in [[TICK[0], TICK[1]], [TICK[1], TICK[2]]] {
                target.DrawLine(point(from), point(to), brush, stroke, None);
            }
        } else {
            brush.SetColor(&color_f(UNCHECKED_FILL));
            target.FillRoundedRectangle(&rounded, brush);
            brush.SetColor(&color_f(UNCHECKED_BORDER));
            // A stroke is centered on its outline, so this one runs half a
            // pixel in: the border is the box's outermost pixel, as
            // Explorer's is, and an unchecked box is as large as a checked one.
            let border = D2D1_ROUNDED_RECT {
                rect: super::geometry::inset(rect, 0.5),
                radiusX: radius - 0.5,
                radiusY: radius - 0.5,
            };
            target.DrawRoundedRectangle(&border, brush, 1.0, None);
        }
    }
}

/// Places an icon or thumbnail inside `icon_box`, preserving thumbnail aspect
/// ratio without upscaling past native pixels (centered horizontally,
/// bottom-aligned in grid cells and vertically centered elsewhere).
fn fit_icon_rect(
    icon_box: D2D_RECT_F,
    width: u32,
    height: u32,
    is_thumbnail: bool,
    mode: ItemLayout,
) -> D2D_RECT_F {
    if !is_thumbnail || width == 0 || height == 0 {
        return icon_box;
    }
    let box_w = (icon_box.right - icon_box.left).max(0.0);
    let box_h = (icon_box.bottom - icon_box.top).max(0.0);
    if box_w <= 0.0 || box_h <= 0.0 {
        return icon_box;
    }
    let scale = (box_w / width as f32).min(box_h / height as f32).min(1.0);
    let draw_w = (width as f32 * scale).round().max(1.0);
    let draw_h = (height as f32 * scale).round().max(1.0);
    let left = icon_box.left + ((box_w - draw_w) * 0.5).floor();
    let top = match mode {
        ItemLayout::Grid => icon_box.bottom - draw_h,
        _ => icon_box.top + ((box_h - draw_h) * 0.5).floor(),
    };
    rect_f(left, top, left + draw_w, top + draw_h)
}

#[cfg(test)]
mod tests {
    use super::edit::EditWidth;
    use super::*;

    fn layout(cell: D2D_RECT_F) -> CellLayout {
        CellLayout::new(
            cell,
            ItemMetrics::for_scale(1.0),
            100,
            2,
            ItemLayout::Grid,
            None,
            CloudStatus::None,
        )
    }

    #[test]
    fn the_icon_is_centred_on_whole_pixels() {
        let metrics = ItemMetrics::for_scale(1.0);
        let cell = rect_f(100.0, 200.0, 197.0, 304.0);
        let layout = layout(cell);
        let size = metrics.icon_size as f32;
        assert_eq!(layout.icon.left, layout.icon.left.round());
        // Centered in the highlight, which is the cell less a pixel's gap.
        let middle = (layout.frame.left + layout.frame.right) / 2.0;
        assert_eq!(layout.icon.left + size / 2.0, middle);
        assert_eq!(layout.icon.top, cell.top + metrics.icon_top as f32);
        assert_eq!(layout.icon.right - layout.icon.left, size);
    }

    #[test]
    fn the_check_box_is_drawn_where_it_is_hit() {
        let cell = Rect::new(100, 200, 97, 104);
        for mode in [
            ItemLayout::Grid,
            ItemLayout::Inline,
            ItemLayout::Details,
            ItemLayout::Tiles,
            ItemLayout::Content,
        ] {
            let metrics = ItemMetrics::for_scale(1.25).on_display(1.25);
            let hit = item_check_box(cell, metrics, mode);
            let drawn = CellLayout::new(
                to_rect_f(cell),
                metrics,
                100,
                1,
                mode,
                None,
                CloudStatus::None,
            )
            .check_box;
            assert_eq!(
                (drawn.left, drawn.top, drawn.size),
                (hit.x as f32, hit.y as f32, hit.width as f32),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn a_rows_check_box_sits_between_its_highlights_edge_and_its_icon() {
        // Explorer's Details row at 125 %: the box 5 px inside the highlight
        // and the icon 24 px, 3 px after the box.
        let cell = rect_f(100.0, 200.0, 400.0, 237.0);
        let metrics = ItemMetrics {
            icon_size: 20,
            ..ItemMetrics::for_scale(1.25).on_display(1.25)
        };
        let layout = CellLayout::new(
            cell,
            metrics,
            100,
            1,
            ItemLayout::Details,
            None,
            CloudStatus::None,
        );
        assert_eq!(layout.check_box.left - layout.frame.left, 5.0);
        assert_eq!(layout.icon.left - layout.frame.left, 24.0);
    }

    #[test]
    fn the_label_sits_below_the_icon_inside_the_cell() {
        let metrics = ItemMetrics::for_scale(1.0);
        let cell = rect_f(0.0, 0.0, 96.0, 400.0);
        let layout = layout(cell);
        let label = layout.label.expect("room for a label");
        assert_eq!(label.top, layout.icon.bottom + metrics.label_gap as f32);
        assert_eq!(
            (label.left, label.right),
            (LABEL_INSET, layout.frame.right - LABEL_INSET),
            "inset evenly from the highlight's sides"
        );
        assert_eq!(label.right - label.left, grid_label_width(96.0));
        assert_eq!(
            label.bottom - label.top,
            2.0 * ItemMetrics::for_scale(1.0).label_line_height(100),
            "two lines"
        );
        assert!(
            layout.edit.rect.bottom > label.bottom,
            "the rename box can grow"
        );
    }

    /// A grid cell's layout at `metrics` for a label taking `lines` lines.
    fn grid(cell: D2D_RECT_F, metrics: ItemMetrics, lines: u8) -> CellLayout {
        CellLayout::new(
            cell,
            metrics,
            100,
            lines,
            ItemLayout::Grid,
            None,
            CloudStatus::None,
        )
    }

    #[test]
    fn a_grid_highlight_hugs_the_lines_its_own_label_takes() {
        // Explorer's desktop at 100 % with a 40 px icon, as measured: a
        // 75 px step, and a 74 x 62 highlight around a one-line name.
        let metrics = ItemMetrics::for_scale(40.0 / 48.0);
        let cell = rect_f(
            300.0,
            100.0,
            375.0,
            100.0 + metrics.grid_cell_height(2, 100) as f32,
        );
        let one = grid(cell, metrics, 1).frame;
        assert_eq!((one.left, one.top), (cell.left, cell.top));
        assert_eq!((one.right - one.left, one.bottom - one.top), (74.0, 62.0));
        // A name that wraps gets one more line, which fills the row.
        let two = grid(cell, metrics, 2).frame;
        assert_eq!(two.bottom - two.top, 62.0 + metrics.label_line_height(100));
        assert_eq!(
            two.bottom,
            cell.bottom - FRAME_GAP,
            "a gap to the row below"
        );
        assert_eq!(
            (two.left, two.top, two.right),
            (one.left, one.top, one.right)
        );
    }

    #[test]
    fn a_taller_cell_does_not_stretch_a_grid_highlight() {
        // The desktop layer keeps Explorer's own 92 px row.
        let metrics = ItemMetrics::for_scale(40.0 / 48.0);
        let frame = grid(rect_f(0.0, 0.0, 75.0, 92.0), metrics, 1).frame;
        assert_eq!(frame.bottom - frame.top, 62.0);
        // A cell too short for the highlight still keeps it inside.
        let short = grid(rect_f(0.0, 0.0, 75.0, 40.0), metrics, 2).frame;
        assert_eq!(short.bottom, 40.0 - FRAME_GAP);
    }

    #[test]
    fn a_row_highlight_sits_evenly_inside_its_cell() {
        let cell = rect_f(10.0, 20.0, 210.0, 42.0);
        for mode in [
            ItemLayout::Inline,
            ItemLayout::Details,
            ItemLayout::Tiles,
            ItemLayout::Content,
        ] {
            let layout = CellLayout::new(
                cell,
                ItemMetrics::for_scale(1.0),
                100,
                1,
                mode,
                None,
                CloudStatus::None,
            );
            assert_eq!(
                layout.frame,
                super::geometry::inset(cell, CELL_INSET),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn a_scrolled_details_row_moves_its_name_and_keeps_its_highlight() {
        use crate::render::{ColumnAlign, DetailsColumnVisual};
        let row = rect_f(10.0, 20.0, 410.0, 42.0);
        let details = |scroll_x: i32| DetailsView {
            header_height: 24,
            cell_pad: 4,
            columns: vec![DetailsColumnVisual {
                rect: deskspace_core::geometry::Rect::new(10 - scroll_x, 0, 300, 24),
                label: "Name".into(),
                align: ColumnAlign::Left,
                kind: DetailsColumnKind::Text,
            }],
            sorted: None,
            drop_mark: None,
            scroll_x,
            visible: (10, 410),
        };
        let at = |scroll_x| {
            CellLayout::new(
                row,
                ItemMetrics::for_scale(1.0),
                100,
                1,
                ItemLayout::Details,
                Some(&details(scroll_x)),
                CloudStatus::None,
            )
        };
        let (still, moved) = (at(0), at(120));
        assert_eq!(moved.frame, still.frame, "the highlight stays on the row");
        assert_eq!(moved.icon.left, still.icon.left - 120.0);
        assert_eq!(moved.check_box.left, still.check_box.left - 120.0);
        let (name, moved_name) = (still.label.unwrap(), moved.label.unwrap());
        assert_eq!(
            (moved_name.left, moved_name.right),
            (name.left - 120.0, name.right - 120.0),
            "the name moves with its column and keeps its width"
        );
        assert_eq!(moved.edit.rect.left, still.edit.rect.left - 120.0);
    }

    #[test]
    fn only_an_icon_cell_spans_its_rename_box() {
        let cell = rect_f(10.0, 20.0, 210.0, 300.0);
        for mode in [
            ItemLayout::Inline,
            ItemLayout::Details,
            ItemLayout::Tiles,
            ItemLayout::Content,
        ] {
            let layout = CellLayout::new(
                cell,
                ItemMetrics::for_scale(1.0),
                100,
                1,
                mode,
                None,
                CloudStatus::None,
            );
            assert_eq!(layout.edit.extent, EditWidth::Text, "{mode:?}");
        }
        assert_eq!(
            grid(cell, ItemMetrics::for_scale(1.0), 1).edit.extent,
            EditWidth::Label
        );
    }

    #[test]
    fn a_short_cell_clips_the_label_or_leaves_none() {
        let short = layout(rect_f(0.0, 0.0, 96.0, 80.0));
        assert_eq!(short.label.map(|label| label.bottom), Some(80.0));
        assert_eq!(layout(rect_f(0.0, 0.0, 96.0, 50.0)).label, None);
    }

    #[test]
    fn the_label_follows_its_size_and_lines_within_their_ranges() {
        let cell = rect_f(0.0, 0.0, 96.0, 400.0);
        let height = |size, lines| {
            let label = CellLayout::new(
                cell,
                ItemMetrics::for_scale(1.0),
                size,
                lines,
                ItemLayout::Grid,
                None,
                CloudStatus::None,
            )
            .label
            .unwrap();
            label.bottom - label.top
        };
        assert_eq!(
            height(100, 1),
            ItemMetrics::for_scale(1.0).label_line_height(100)
        );
        assert_eq!(height(100, 9), height(100, 2), "two lines at most");
        assert_eq!(height(255, 1), height(LABEL_SIZE_RANGE.1, 1));
    }

    #[test]
    fn a_cell_of_the_grid_height_holds_the_whole_label_inside_the_highlight() {
        for scale in [1.0, 1.5, 2.0] {
            for icon_size in [48, 144, 256] {
                for (lines, size) in [(1, 100), (2, 100), (2, LABEL_SIZE_RANGE.1)] {
                    let metrics = ItemMetrics {
                        icon_size,
                        ..ItemMetrics::for_scale(scale)
                    };
                    let height = metrics.grid_cell_height(lines, size);
                    let cell = rect_f(0.0, 0.0, 300.0, height as f32);
                    let layout = CellLayout::new(
                        cell,
                        metrics,
                        size,
                        lines,
                        ItemLayout::Grid,
                        None,
                        CloudStatus::None,
                    );
                    let label = layout.label.expect("room for a label");
                    let whole = label.top + lines as f32 * layout.line_height;
                    let case = format!("scale {scale}, icon {icon_size}, {lines} x {size} %");
                    assert!(label.bottom >= whole, "{case}: clipped");
                    assert!(whole <= layout.frame.bottom, "{case}: past the highlight");
                }
            }
        }
    }

    #[test]
    fn inline_status_icon_reserves_prefix_outside_details_and_keeps_edit_full_width() {
        let cell = rect_f(0.0, 0.0, 460.0, 140.0);
        let metrics = ItemMetrics::for_scale(1.0);
        for mode in [
            ItemLayout::Grid,
            ItemLayout::Inline,
            ItemLayout::Details,
            ItemLayout::Tiles,
            ItemLayout::Content,
        ] {
            let plain = CellLayout::new(cell, metrics, 100, 1, mode, None, CloudStatus::None);
            assert_eq!(plain.status_icon, None, "{mode:?} plain");

            let cloud = CellLayout::new(cell, metrics, 100, 1, mode, None, CloudStatus::OnlineOnly);
            if mode == ItemLayout::Details {
                assert_eq!(cloud.status_icon, None, "Details uses the Status column");
                assert_eq!(cloud.label, plain.label);
            } else {
                let status = cloud.status_icon.expect("inline status icon");
                let label = cloud.label.expect("label");
                let plain_label = plain.label.expect("plain label");
                assert_eq!(status.left, plain_label.left, "{mode:?}");
                assert_eq!(
                    label.left,
                    plain_label.left + inline_status_prefix(CloudStatus::OnlineOnly, metrics),
                    "{mode:?}"
                );
                assert_eq!(cloud.edit.rect, plain.edit.rect, "{mode:?} rename box");
            }
        }

        let metrics_150 = ItemMetrics::for_scale(1.5).on_display(1.5);
        let scaled = CellLayout::new(
            cell,
            metrics_150,
            100,
            1,
            ItemLayout::Grid,
            None,
            CloudStatus::Available,
        )
        .status_icon
        .expect("scaled status icon");
        assert_eq!(scaled.right - scaled.left, 18.0);
    }

    #[test]
    fn non_thumbnail_keeps_full_icon_box() {
        let box_rect = rect_f(10.0, 20.0, 106.0, 116.0);
        let fitted = fit_icon_rect(box_rect, 48, 32, false, ItemLayout::Grid);
        assert_eq!(
            (fitted.left, fitted.top, fitted.right, fitted.bottom),
            (box_rect.left, box_rect.top, box_rect.right, box_rect.bottom)
        );
    }

    #[test]
    fn landscape_and_portrait_thumbnails_center_and_bottom_align_in_grid() {
        let box_rect = rect_f(10.0, 20.0, 106.0, 116.0);

        let wide = fit_icon_rect(box_rect, 96, 64, true, ItemLayout::Grid);
        assert_eq!(
            (wide.left, wide.top, wide.right, wide.bottom),
            (10.0, 52.0, 106.0, 116.0)
        );

        let tall = fit_icon_rect(box_rect, 48, 96, true, ItemLayout::Grid);
        assert_eq!(
            (tall.left, tall.top, tall.right, tall.bottom),
            (34.0, 20.0, 82.0, 116.0)
        );
    }

    #[test]
    fn small_thumbnail_is_not_upscaled_and_tiles_centers_vertically() {
        let grid_box = rect_f(0.0, 0.0, 96.0, 96.0);
        let small = fit_icon_rect(grid_box, 24, 16, true, ItemLayout::Grid);
        assert_eq!(
            (small.left, small.top, small.right, small.bottom),
            (36.0, 80.0, 60.0, 96.0)
        );

        let tile_box = rect_f(8.0, 12.0, 56.0, 60.0);
        let tile = fit_icon_rect(tile_box, 48, 32, true, ItemLayout::Tiles);
        assert_eq!(
            (tile.left, tile.top, tile.right, tile.bottom),
            (8.0, 20.0, 56.0, 52.0)
        );
    }
}
