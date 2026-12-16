//! Desktop-layer and drag-image scenes, separated from `scene/mod.rs` to keep
//! each module concise and under the size guideline.

use plinth_core::theme::LABEL_SIZE_RANGE;
use plinth_core::view_layout::{ViewLayout, ViewMetrics};
use plinth_core::{
    CloudStatus, Color, DesktopLayer, ItemId, LabelShadow, Point, Rect, Space, ViewMode,
};
use plinth_platform::{
    DropInto, IconCache, ItemLayout, ItemState, ItemVisual, Masking, ScrollThumbStyle, SpaceScene,
    SpaceStyle,
};

use super::{
    SurfaceLook, ViewState, compressed_label, contrast_shadow, item_label, shows_cloud_status,
    space_scene, thumbnails,
};

/// Builds the draw list for the chrome-less desktop layer (ROADMAP D7). A
/// layer item's position is absolute, in virtual-desktop coordinates, so
/// `origin` (the layer window's top-left) is subtracted for window-local
/// rects. It has no title, border, or scroll.
pub fn desktop_layer_scene(
    layer: &DesktopLayer,
    origin: Point,
    look: SurfaceLook,
    view: ViewState,
    icons: &mut IconCache,
) -> SpaceScene {
    let SurfaceLook {
        theme,
        palette,
        layout,
        metrics,
        ..
    } = look;
    let cell = layout.cell();
    let items = layer
        .items()
        .iter()
        .map(|item| ItemVisual {
            id: item.id.0,
            rect: Rect::new(
                item.position.x - origin.x,
                item.position.y - origin.y,
                cell.width,
                cell.height,
            ),
            label: item_label(item, view.show_extensions),
            icon: icons.icon_for(
                &item.path,
                item.kind,
                metrics.icon_size,
                theme.overlay_size,
                thumbnails::mode_for(&view, ViewMode::Icons, metrics, item.cloud_status),
            ),
            state: if view.dragged.contains(&item.id) {
                ItemState::Dragged
            } else if view.selected.contains(&item.id) {
                ItemState::Selected
            } else if view.hovered == Some(item.id) {
                ItemState::Hovered
            } else {
                ItemState::Normal
            },
            hovered: view.hovered == Some(item.id),
            checked: view.checked.contains(&item.id),
            cut: view.cut.contains(&item.id),
            label_color: compressed_label(item, view.show_compressed_color),
            cloud_status: CloudStatus::None,
            cells: Vec::new(),
        })
        .collect();

    // The layer is transparent, so its labels always carry Explorer's desktop
    // shadow to stay readable over the wallpaper, unless shadows are off.
    let text_shadow = match theme.label_shadow {
        LabelShadow::Off => None,
        LabelShadow::Auto | LabelShadow::On => Some(contrast_shadow(palette.item_text)),
    };

    SpaceScene {
        chrome: false,
        title: String::new(),
        title_keeps_end: false,
        back_button: None,
        fold_button: None,
        title_icon: None,
        title_height: 0,
        style: SpaceStyle {
            chrome: false,
            border: false,
            border_width: 0,
            backdrop: plinth_core::Backdrop::Clear,
            corner_radius: 0,
            ..SpaceStyle::default()
        },
        tint: Color::TRANSPARENT,
        title_fill: Color::TRANSPARENT,
        title_fill_end: Color::TRANSPARENT,
        title_text: palette.title_text,
        item_text: palette.item_text,
        hover_fill: palette.hover_fill,
        selected_fill: palette.selected_fill,
        selected_text: palette.selected_text.unwrap_or(palette.item_text),
        content_well: None,
        typography: None,
        marquee_color: palette.marquee,
        show_marquee_border: theme.show_marquee_border,
        check_fill: palette.check_fill,
        border: Color::TRANSPARENT,
        text_shadow,
        label_lines: theme.label_lines.clamp(1, 2),
        label_size: theme
            .label_size
            .clamp(LABEL_SIZE_RANGE.0, LABEL_SIZE_RANGE.1),
        locked: false,
        folded: false,
        highlight: false,
        highlight_fades: false,
        masked: Masking::default(),
        exclude_capture: false,
        drop_into: DropInto::Space,
        placeholder: None,
        notice: None,
        group_headers: Vec::new(),
        focused_item: view.focused.map(|id| id.0),
        details: None,
        status: None,
        tab_strip: None,
        title_tabs: None,
        title_drop: None,
        filter_bar: None,
        editing: None,
        editing_item: None,
        edit: palette.edit,
        caret_visible: true,
        metrics,
        item_layout: ItemLayout::Grid,
        items,
        show_check_boxes: view.show_check_boxes,
        check_boxes_persistent: view.check_boxes_persistent,
        marquee: view.marquee,
        scroll_thumb: None,
        scroll_thumb_x: None,
        // The layer has no chrome, so no scroll bar.
        scroll_thumb_style: ScrollThumbStyle {
            color: Color::TRANSPARENT,
            rounded: true,
        },
        scroll_bar_v: None,
        scroll_bar_h: None,
    }
}

/// Builds the scene used to render a drag image from the loose desktop layer:
/// the layer's draw list reduced to the dragged `ids`, at their absolute
/// positions. Mirrors `drag_scene` for spaces.
pub fn desktop_layer_drag_scene(
    layer: &DesktopLayer,
    origin: Point,
    ids: &[ItemId],
    look: SurfaceLook,
    view: ViewState,
    icons: &mut IconCache,
) -> SpaceScene {
    let show_extensions = view.show_extensions;
    let cell = look.layout.cell();
    let (icon_size, overlay_size) = (look.metrics.icon_size, look.theme.overlay_size);
    let mut scene = desktop_layer_scene(layer, origin, look, view, icons);
    scene.items = ids
        .iter()
        .filter_map(|id| {
            let item = layer.items().iter().find(|item| item.id == *id)?;
            Some(ItemVisual {
                id: item.id.0,
                rect: Rect::new(
                    item.position.x - origin.x,
                    item.position.y - origin.y,
                    cell.width,
                    cell.height,
                ),
                label: item_label(item, show_extensions),
                icon: icons.icon_now(&item.path, icon_size, overlay_size),
                state: ItemState::Normal,
                hovered: false,
                checked: false,
                cut: false,
                label_color: None,
                cloud_status: CloudStatus::None,
                cells: Vec::new(),
            })
        })
        .collect();
    scene
}

/// Builds the scene used to render a drag image: the space's draw list reduced
/// to the dragged `ids`. A selected item scrolled out of view is included too,
/// at the grid position it would occupy, so a group drag shows the whole
/// selection exactly where Explorer would.
pub fn drag_scene(
    space: &Space,
    ids: &[ItemId],
    look: SurfaceLook,
    view: ViewState,
    icons: &mut IconCache,
) -> SpaceScene {
    let scroll = view.scroll;
    let show_extensions = view.show_extensions;
    let show_cloud_status = shows_cloud_status(space, view.is_onedrive);
    let (icon_size, overlay_size) = (look.metrics.icon_size, look.theme.overlay_size);
    let view_layout = ViewLayout::for_space(
        space,
        ViewMetrics::for_view(space.view(), look.layout, look.scale, look.theme.label_size),
    );
    let folded = space.folded() && !view.temp_unfolded;
    let mut scene = space_scene(space, look, view, icons);
    let raw = space.content_rect_when(folded);
    let origin = space.rect().origin();
    let (content_left, content_top) = (raw.x - origin.x, raw.y - origin.y);
    scene.items = ids
        .iter()
        .filter_map(|id| {
            let index = space.items().iter().position(|item| item.id == *id)?;
            let item = &space.items()[index];
            let cell = view_layout.scrolled(index, scroll);
            Some(ItemVisual {
                id: item.id.0,
                rect: Rect::new(
                    content_left + cell.x,
                    content_top + cell.y,
                    cell.width,
                    cell.height,
                ),
                label: item_label(item, show_extensions),
                icon: icons.icon_now(&item.path, icon_size, overlay_size),
                state: ItemState::Normal,
                hovered: false,
                checked: false,
                cut: false,
                label_color: None,
                cloud_status: if show_cloud_status {
                    item.cloud_status
                } else {
                    CloudStatus::None
                },
                cells: Vec::new(),
            })
        })
        .collect();
    scene
}
