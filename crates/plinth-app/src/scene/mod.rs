mod chrome;
mod details;
mod layer;
mod privacy;
mod status;
mod tabs;
mod thumbnails;
mod title_tabs;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use plinth_core::item::ItemKind;
use plinth_core::theme::LABEL_SIZE_RANGE;
use plinth_core::view_layout::{ScrollAxis, ViewLayout, ViewMetrics};
use plinth_core::{
    Backdrop, CloudStatus, Color, FilterProjection, GridSpec, Item, ItemId, LabelShadow, Palette,
    Rect, ScrollBarShape, Space, SpaceView, Theme, UnavailableReason, ViewMode,
};
use plinth_platform::{
    DropInto, FilterBarVisual, Icon, IconCache, ItemLayout, ItemMetrics, ItemState, ItemVisual,
    Masking, ScrollThumbStyle, ShadowStyle, SpaceScene, SpaceStyle, TabStripVisual, TitleIcon,
    format_date, format_kb, type_name,
};

pub(crate) use chrome::{ScrollBar, ScrollBars, ScrollTarget};
use chrome::{ScrollBarContext, ThumbMetrics, fold_button_for, group_headers, title_icon_request};
pub(crate) use chrome::{title_icon_rect_after, title_picture, title_right_limit};
use details::{details_columns_max_scroll, details_scroll_bar};
pub use layer::{desktop_layer_drag_scene, desktop_layer_scene, drag_scene};
use status::status_bar;

pub(crate) use chrome::title_tip;
pub use chrome::{
    back_button_at, back_button_rect, compact_folded_width, fold_button_at, title_edit_rect,
    title_icon_button, title_icon_rect, title_icon_rect_of,
};
pub use details::DetailsCellText;
pub(crate) use details::{
    DETAILS_CELL_PAD, details_cells, details_columns, details_header_column_at, details_max_scroll,
    details_rule_after, details_view, drop_mark_x, status_cell_at,
};
pub(crate) use privacy::{hides, redacted};
#[cfg(test)]
use status::status_button_at;
pub(crate) use status::{status_button_at_when, status_button_rect, status_tip};
pub(crate) use tabs::{tab_at, tab_strip_visual};
#[cfg(test)]
pub(crate) use thumbnails::thumbnail_mode;
pub(crate) use title_tabs::{
    TabMember, TabSlot, tab_bar, tab_bar_within, tab_slots, title_tab_at, title_tabs,
    with_title_tabs,
};
/// Below this tint alpha the backdrop shows through so much that labels need
/// a shadow to stay readable on busy wallpapers.
const TEXT_SHADOW_BELOW_ALPHA: u8 = 64;

/// How a surface is styled and sized: everything a scene builder needs besides
/// the surface's items and its transient `ViewState`.
#[derive(Clone, Copy)]
pub struct SurfaceLook<'a> {
    pub theme: &'a Theme,
    pub palette: &'a Palette,
    pub layout: GridSpec,
    pub metrics: ItemMetrics,
    /// The display scale (1.0 is 96 DPI) that order-placed views size their
    /// inline cells with. Icon views already carry it in `layout`.
    pub scale: f32,
}

/// Transient view state that affects how one space is drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewState {
    /// The space's display order when it groups its items.
    pub grouping: Option<std::sync::Arc<plinth_core::grouping::Grouping>>,
    /// Where a dragged Details header would land, as an index to insert at.
    pub column_drop: Option<usize>,
    pub hovered: Option<ItemId>,
    /// The selected items, which may be several (Ctrl/Shift click).
    pub selected: Vec<ItemId>,
    /// Being dragged within the space; their slots are drawn faded, ahead of
    /// the selection highlight. A group drag fades every member.
    pub dragged: Vec<ItemId>,
    /// Pixels the content is scrolled along its view's axis; already clamped
    /// by the caller.
    pub scroll: i32,
    /// Pixels a Details header is scrolled sideways, clamped to what its
    /// columns need when the scene is built.
    pub scroll_x: i32,
    /// Draw a check box on each item, from Explorer's view options.
    pub show_check_boxes: bool,
    /// Show check boxes always (independent item check boxes) rather than only
    /// on hover and while checked (auto-check-select).
    pub check_boxes_persistent: bool,
    /// The ticked items when check boxes are independent.
    pub checked: Vec<ItemId>,
    /// Show filename extensions in labels, from Explorer's folder options.
    pub show_extensions: bool,
    /// Show file and folder thumbnails in supported views (D51).
    pub show_thumbnails: bool,
    /// Items that were cut; drawn ghosted until they are pasted.
    pub cut: Vec<ItemId>,
    /// Color compressed/encrypted labels, from Explorer's view options.
    pub show_compressed_color: bool,
    /// Whether this surface is a OneDrive lens, exposing the Status column and
    /// cloud availability icons.
    pub is_onedrive: bool,
    /// The rubber-band selection rectangle, in window-local coordinates.
    pub marquee: Option<Rect>,
    /// Draw a highlight outline, marking the space selected in the settings
    /// window.
    pub highlight: bool,
    /// Whether that outline fades in and out rather than switching, as
    /// Windows' "Animation effects" says.
    pub highlight_fades: bool,
    /// What Privacy mode hides (ROADMAP D34): the parts the user chose, while
    /// the space's own or the session's Privacy mode is on and nothing
    /// reveals it; nothing otherwise.
    pub masked: Masking,
    /// The item with keyboard focus, drawn with a focus rectangle.
    pub focused: Option<ItemId>,
    /// A lens whose folder cannot be listed (missing, unreachable network
    /// location, or refused because it is Plinth's storage): the scene says
    /// so in place of items and picks the matching title icon.
    pub folder_unavailable: Option<UnavailableReason>,
    /// A lens whose filters leave none of its folder's entries: the scene
    /// says so, so the lens never looks broken.
    pub filtered_out: bool,
    /// The subfolder a lens is browsed into, relative to its own folder;
    /// empty at its own folder.
    pub subfolder: PathBuf,
    /// The status-bar view button the pointer is over, if any.
    pub hovered_status: Option<usize>,
    /// The message on the space's notice bar, while it shows one.
    pub notice: Option<String>,
    /// Active inline search/filter projection, if a non-empty filter is applied.
    pub filter: Option<std::sync::Arc<FilterProjection>>,
    /// Active inline search/filter query string, for zero-match placeholder text.
    pub filter_query: Option<String>,
    /// Inline search/filter bar visual state when open on this space.
    pub filter_bar: Option<FilterBarVisual>,
    /// Session-only unfold override on a persisted folded space (D36).
    pub temp_unfolded: bool,
    /// Rendered title bar width override while compact-folded.
    pub bar_width: Option<i32>,
    /// Whether the pointer currently rests over the space's title bar.
    pub title_hovered: bool,
    /// Whether the pointer currently rests over the title-bar fold chevron.
    pub fold_button_hovered: bool,
    /// Per-space tab strip visual state when tabs are enabled on this space.
    pub tab_strip: Option<TabStripVisual>,
    /// Where a title dragged over this space's title bar would put its tab
    /// (`SpaceScene::title_drop`).
    pub title_drop: Option<i32>,
    /// The pointer is over the space, or a click gave it focus: an
    /// auto-hidden scroll bar shows (`Theme::auto_hide_scroll_bar`).
    pub hovered_or_focused: bool,
}

/// What a lens whose filters hide every entry shows in place of items.
const FILTERED_OUT_PLACEHOLDER: &str = "No items match the filter";

/// The separator between the folders of a browsed lens's title (D18).
const BROWSE_SEPARATOR: &str = " \u{203A} ";

/// A lens's title while it shows `sub` below its own folder:
/// `Title › Sub › Sub2` (D18). The title alone at its own folder.
pub fn browse_title(title: &str, sub: &Path) -> String {
    std::iter::once(title.to_owned())
        .chain(sub.iter().map(|part| part.to_string_lossy().into_owned()))
        .collect::<Vec<_>>()
        .join(BROWSE_SEPARATOR)
}

/// `root` joined with `sub`, or `root` itself when `sub` is empty, where
/// `join` would add a trailing separator.
pub fn subfolder_path(root: &Path, sub: &Path) -> PathBuf {
    if sub.as_os_str().is_empty() {
        root.to_path_buf()
    } else {
        root.join(sub)
    }
}

pub fn space_style(theme: &Theme, system_dark: bool) -> SpaceStyle {
    SpaceStyle {
        backdrop: theme.backdrop,
        corner_radius: theme.effective_corner_radius() as i32,
        dark: theme.is_dark(system_dark),
        border: theme.show_border,
        border_width: theme.border_width.into(),
        chrome: true,
        shadow: theme.show_shadow.then_some(ShadowStyle {
            size: theme.shadow_size.into(),
            opacity: theme.shadow_opacity,
        }),
        title_bar_style: theme.title_bar_style,
        title_alignment: theme.title_alignment,
        title_text_effect: theme.title_text_effect,
        title_divider: theme.title_divider,
        frame_style: theme.frame_style,
        corner_rounding: theme.corner_rounding,
        surface_sheen: theme.surface_sheen,
        control_style: theme.control_style,
        item_highlight_radius: theme.effective_item_highlight_radius() as i32,
    }
}

/// The window style for the chrome-less desktop layer: no border or rounded
/// corners, and a clear backdrop so only the loose items are drawn.
pub fn layer_style(theme: &Theme, system_dark: bool) -> SpaceStyle {
    SpaceStyle {
        backdrop: Backdrop::Clear,
        corner_radius: 0,
        dark: theme.is_dark(system_dark),
        border: false,
        border_width: 0,
        chrome: false,
        shadow: None,
        ..SpaceStyle::default()
    }
}

/// Builds the draw list for one space window. Item rects are relative to the
/// window, which starts at the space's top-left corner. Only items at least
/// partly inside the content area are included, so icons of scrolled-away
/// items are neither drawn nor loaded.
pub fn space_scene(
    space: &Space,
    look: SurfaceLook,
    view: ViewState,
    icons: &mut IconCache,
) -> SpaceScene {
    space_scene_with_details(space, look, view, None, icons, None).0
}

/// `space_scene` with Details row texts and the tracks for hit testing.
/// `details_cells` supplies one row's
/// column texts, made by the app (the shell and the clock are not available
/// here) and only for the rows the scene carries. `glyph` is the space's
/// title icon, already rasterized by the app; `None` falls back to a lens's
/// folder icon.
pub fn space_scene_with_details(
    space: &Space,
    look: SurfaceLook,
    view: ViewState,
    mut details_cells: Option<DetailsCellText<'_>>,
    icons: &mut IconCache,
    glyph: Option<Icon>,
) -> (SpaceScene, ScrollBars) {
    let masked = view.masked;
    let SurfaceLook {
        theme,
        palette,
        layout,
        metrics,
        scale,
    } = look;
    let folded = space.folded() && !view.temp_unfolded;
    let hide_scroll_bars = theme.auto_hide_scroll_bar && !view.hovered_or_focused;
    let bar_width = view.bar_width.unwrap_or(space.rect().width);
    let raw = space.content_rect_when(folded);
    let origin = space.rect().origin();
    let raw_local = Rect::new(raw.x - origin.x, raw.y - origin.y, raw.width, raw.height);
    let (content_top, content_area) = (raw_local.y, raw_local);
    let content = content_area;
    let view_metrics = ViewMetrics::for_view(space.view(), layout, scale, theme.label_size);
    let view_layout = ViewLayout::new(
        space.view().mode,
        content.size(),
        space.items().len(),
        view_metrics,
    )
    .with_filter(view.filter.clone())
    .with_grouping(view.grouping.clone());
    let show_cloud_status = shows_cloud_status(space, view.is_onedrive);
    let items = if folded {
        Vec::new()
    } else {
        let mut items = Vec::new();
        for index in view_layout.visible_items(view.scroll, content.size()) {
            let Some(item) = space.items().get(index) else {
                continue;
            };
            let cell = view_layout.scrolled(index, view.scroll);
            let rect = Rect::new(
                content_area.x + cell.x,
                content_top + cell.y,
                cell.width,
                cell.height,
            );
            if !rect.intersects(content_area) {
                continue;
            }
            let cells = match details_cells.as_deref_mut() {
                Some(cells) => cells(item),
                None => Vec::new(),
            };
            items.push(ItemVisual {
                id: item.id.0,
                rect,
                label: item_label(item, view.show_extensions),
                icon: icons.icon_for(
                    &item.path,
                    item.kind,
                    metrics.icon_size,
                    theme.overlay_size,
                    thumbnails::mode_for(&view, space.view().mode, metrics, item.cloud_status),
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
                // The tick mirrors selection in auto-check-select mode, and the
                // independent check set when item check boxes are separate.
                checked: if view.check_boxes_persistent {
                    view.checked.contains(&item.id)
                } else {
                    view.selected.contains(&item.id)
                },
                cut: view.cut.contains(&item.id),
                label_color: compressed_label(item, view.show_compressed_color),
                cloud_status: if show_cloud_status {
                    item.cloud_status
                } else {
                    CloudStatus::None
                },
                cells,
            });
        }
        items
    };

    let tint = palette.tint;
    let title_text = palette.title_text;
    let item_text = palette.item_text;
    let text_shadow = match theme.label_shadow {
        LabelShadow::Auto => auto_text_shadow(item_text, tint),
        LabelShadow::On => Some(contrast_shadow(item_text)),
        LabelShadow::Off => None,
    };

    let browsed = !view.subfolder.as_os_str().is_empty();
    let back = browsed.then(|| back_button_rect(space.title_height));
    let bars = if folded || hide_scroll_bars {
        ScrollBars::default()
    } else {
        let metrics = ThumbMetrics::of(theme);
        let axis = view_layout.axis();
        let view_max = view_layout.max_scroll(raw.size());
        let columns_max = details_columns_max_scroll(
            space,
            raw.width,
            view_metrics.padding,
            scale,
            view.is_onedrive,
        );
        let has_status_bar = space.status_bar_height_when(folded) > 0;
        ScrollBars {
            view: ScrollBar::new(
                ScrollTarget::View(axis),
                raw,
                view_layout.header_height(),
                metrics,
                view.scroll,
                view_max,
                ScrollBarContext {
                    has_other_bar: axis == ScrollAxis::Vertical && columns_max > 0,
                    has_status_bar,
                },
            ),
            columns: details_scroll_bar(
                raw,
                view.scroll_x,
                columns_max,
                metrics,
                ScrollBarContext {
                    has_other_bar: axis == ScrollAxis::Vertical && view_max > 0,
                    has_status_bar,
                },
            ),
        }
    };
    let local_thumb = |bar: ScrollBar| bar.thumb.offset(-origin.x, -origin.y);
    let mut scene = SpaceScene {
        chrome: true,
        title: browse_title(space.title(), &view.subfolder),
        title_keeps_end: browsed,
        back_button: back,
        fold_button: fold_button_for(
            theme.fold_button,
            space,
            bar_width,
            folded,
            view.title_hovered,
            view.fold_button_hovered,
        ),
        title_icon: {
            let rect = title_icon_rect_of(space, browsed);
            let folder_image = || {
                title_icon_request(space, &view.subfolder, view.folder_unavailable).and_then(
                    |(path, unavailable)| icons.folder_icon(&path, rect.width, unavailable),
                )
            };
            title_picture(space, glyph, view.folder_unavailable, folder_image).map(|picture| {
                TitleIcon {
                    rect,
                    picture: Some(picture),
                    button: false,
                    hovered: false,
                }
            })
        },
        title_height: space.title_height,
        style: space_style(theme, palette.dark),
        tint,
        title_fill: palette.title_fill,
        title_fill_end: palette.title_fill_end,
        title_text,
        item_text,
        hover_fill: palette.hover_fill,
        selected_fill: palette.selected_fill,
        selected_text: palette.selected_text.unwrap_or(item_text),
        content_well: palette.content_well,
        typography: space.look().and_then(|l| l.typography.clone()),
        marquee_color: palette.marquee,
        show_marquee_border: theme.show_marquee_border,
        check_fill: palette.check_fill,
        border: palette.border,
        text_shadow,
        label_lines: theme.label_lines.clamp(1, 2),
        label_size: theme
            .label_size
            .clamp(LABEL_SIZE_RANGE.0, LABEL_SIZE_RANGE.1),
        locked: space.locked(),
        folded,
        highlight: view.highlight,
        highlight_fades: view.highlight_fades,
        masked: Masking::default(),
        exclude_capture: space.exclude_capture(),
        drop_into: if space.is_lens() {
            DropInto::Folder
        } else {
            DropInto::Space
        },
        placeholder: {
            if let Some(reason) = space.folder_view().and(view.folder_unavailable) {
                let shown = subfolder_path(&space.folder_view().unwrap().path, &view.subfolder);
                Some(format!("{}\n{}", reason.message(), shown.display()))
            } else if view.filter.as_ref().is_some_and(|proj| proj.is_empty())
                && let Some(query) = &view.filter_query
            {
                Some(format!("No items match \"{query}\""))
            } else {
                space.folder_view().and_then(|_| {
                    view.filtered_out
                        .then(|| FILTERED_OUT_PLACEHOLDER.to_owned())
                })
            }
        },
        notice: view.notice.clone(),
        focused_item: view.focused.map(|id| id.0),
        group_headers: group_headers(
            folded,
            &view_layout,
            view.grouping.as_deref(),
            view.scroll,
            content_area,
        ),
        details: details_view(
            space,
            &view_layout,
            content.width,
            view_metrics.padding,
            scale,
            view.scroll_x,
            view.is_onedrive,
        )
        .map(|mut details| {
            details.drop_mark = view
                .column_drop
                .and_then(|insert_at| drop_mark_x(&details.columns, insert_at));
            details
        }),
        status: status_bar(space, folded, &view),
        tab_strip: if folded { None } else { view.tab_strip.clone() },
        // The app adds a grouped space's tabs (`with_title_tabs`), since their
        // icons come from the other members.
        title_tabs: None,
        title_drop: view.title_drop,
        filter_bar: view.filter_bar.clone(),
        editing: None,
        editing_item: None,
        edit: palette.edit,
        caret_visible: true,
        metrics,
        item_layout: item_layout(space.view().mode),
        items,
        show_check_boxes: view.show_check_boxes,
        check_boxes_persistent: view.check_boxes_persistent,
        marquee: view.marquee,
        scroll_thumb: bars.view.map(local_thumb),
        scroll_thumb_x: bars.columns.map(local_thumb),
        scroll_thumb_style: ScrollThumbStyle {
            color: palette.scroll_bar,
            rounded: theme.scroll_bar_shape == ScrollBarShape::Rounded,
        },
        scroll_bar_v: bars.view.map(|bar| bar.to_visual(origin, palette)),
        scroll_bar_h: bars.columns.map(|bar| bar.to_visual(origin, palette)),
    };
    privacy::mask(&mut scene, masked);
    (scene, bars)
}

/// Whether items on `space` carry their `CloudStatus` into the scene:
/// OneDrive lenses always keep it in Details (for the Status column), and
/// follow `FolderView::show_sync_status` in every other view.
fn shows_cloud_status(space: &Space, is_onedrive: bool) -> bool {
    is_onedrive
        && (space.view().mode == ViewMode::Details
            || space
                .folder_view()
                .is_some_and(|folder| folder.show_sync_status))
}

/// How `mode`'s item cells place their icon and label. The painter and the
/// check-box hit test both read it, so they always agree.
pub(crate) fn item_layout(mode: ViewMode) -> ItemLayout {
    match mode {
        ViewMode::SmallIcons | ViewMode::List => ItemLayout::Inline,
        ViewMode::Details => ItemLayout::Details,
        ViewMode::Tiles => ItemLayout::Tiles,
        ViewMode::Content => ItemLayout::Content,
        ViewMode::Icons
        | ViewMode::ExtraLargeIcons
        | ViewMode::LargeIcons
        | ViewMode::MediumIcons => ItemLayout::Grid,
    }
}

/// The text for a view's secondary lines, made by the app when the scene is
/// built: a Details row's columns after Name, a tile's type and size,
/// or a content row's labelled details.
pub(crate) fn view_cells(view: &SpaceView, item: &Item, include_status: bool) -> Vec<String> {
    match view.mode {
        ViewMode::Details => details_cells(view, item, include_status),
        ViewMode::Tiles => tile_cells(item),
        ViewMode::Content => content_cells(item),
        ViewMode::Icons
        | ViewMode::ExtraLargeIcons
        | ViewMode::LargeIcons
        | ViewMode::MediumIcons
        | ViewMode::SmallIcons
        | ViewMode::List => Vec::new(),
    }
}

/// A tile's second and third lines: its type and its size.
fn tile_cells(item: &Item) -> Vec<String> {
    let type_name = type_name(&item.path, item.kind == ItemKind::Folder).unwrap_or_default();
    let size = item
        .size
        .filter(|_| item.kind != ItemKind::Folder)
        .map(format_kb)
        .unwrap_or_default();
    vec![type_name, size]
}

/// A content row's right-hand texts, labelled as Explorer labels them.
fn content_cells(item: &Item) -> Vec<String> {
    let date = item.modified.map(format_date).unwrap_or_default();
    let size = item
        .size
        .filter(|_| item.kind != ItemKind::Folder)
        .map(format_kb)
        .unwrap_or_default();
    vec![format!("Date modified: {date}"), format!("Size: {size}")]
}

/// The item's display label. Explorer never shows a shortcut's extension, even
/// when "File name extensions" is on, so only real files can gain one; both
/// forms come from the path, so toggling the option is reflected live and a
/// label captured while extensions were on does not keep its extension.
/// The borrowed label `item` shows under `show_extensions`, allocating nothing
/// so a caller can scan a huge lens before measuring.
pub(crate) fn item_label_str(item: &Item, show_extensions: bool) -> &str {
    if item.kind == ItemKind::File
        && let Some(name) = item.file_name()
    {
        if show_extensions {
            return name;
        }
        if let Some(stem) = item.path.file_stem().and_then(OsStr::to_str) {
            return stem;
        }
    }
    &item.label
}

pub(crate) fn item_label(item: &Item, show_extensions: bool) -> String {
    item_label_str(item, show_extensions).to_owned()
}

/// Explorer's compressed (blue) and encrypted (green) label colors, used when
/// the folder option `SSF_SHOWCOMPCOLOR` is on.
const COMPRESSED_LABEL: Color = Color::rgb(0, 0, 255);
const ENCRYPTED_LABEL: Color = Color::rgb(0, 128, 0);

/// The label color override for a compressed or encrypted item.
fn compressed_label(item: &Item, enabled: bool) -> Option<Color> {
    if !enabled {
        return None;
    }
    if item.encrypted {
        Some(ENCRYPTED_LABEL)
    } else if item.compressed {
        Some(COMPRESSED_LABEL)
    } else {
        None
    }
}

/// A dark shadow under light text (or a light one under dark text) when the
/// space is nearly transparent, like the labels of desktop icons. `text` and
/// `tint` are the space's effective colors, after any per-space overrides.
fn auto_text_shadow(text: Color, tint: Color) -> Option<Color> {
    (tint.a < TEXT_SHADOW_BELOW_ALPHA).then(|| contrast_shadow(text))
}

/// A shadow that contrasts with `text`, so it stays legible on any backdrop.
fn contrast_shadow(text: Color) -> Color {
    if text.luminance() > 0.5 {
        Color::rgba(0, 0, 0, 170)
    } else {
        Color::rgba(255, 255, 255, 140)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::chrome::{BACK_BUTTON_GAP, SCROLL_THUMB_MARGIN, title_icon_rect_after};
    use super::details::tests::two_column_details;
    use super::*;
    use crate::fixtures::apply;
    use plinth_core::ItemFacts;
    use plinth_core::{Command, Desktop, DesktopLayer, Item, Point, Size, SpaceId, SpaceLook};
    use plinth_core::{ScrollBarColor, ScrollBarWidth};

    /// A one-item "Work" space built the way the app builds one, through
    /// `Command`s, with `change` applied last.
    fn work_space_after(change: impl FnOnce(SpaceId) -> Command) -> Space {
        let mut desktop = Desktop::new();
        let id = desktop.next_space_id();
        apply(
            &mut desktop,
            Command::CreateSpace {
                title: "Work".to_owned(),
                at: Point::new(500, 300),
                size: Size::new(240, 200),
                locked: false,
                icon: plinth_core::SpaceIcon::None,
                view: plinth_core::SpaceView::default(),
            },
        );
        apply(
            &mut desktop,
            Command::AddItem {
                space: id,
                path: "C:/missing/report.txt".into(),
                facts: ItemFacts::default(),
            },
        );
        apply(&mut desktop, change(id));
        desktop.space(id).unwrap().clone()
    }

    pub(super) fn space() -> Space {
        let mut space = Space::new(SpaceId(1), "Work", Rect::new(500, 300, 240, 200));
        let mut item = Item::new(ItemId(4), "C:/missing/report.txt", ItemFacts::default());
        item.position = Point::new(12, 12);
        space.push_item(item);
        space
    }

    fn surface_look<'a>(theme: &'a Theme, palette: &'a Palette) -> SurfaceLook<'a> {
        SurfaceLook {
            theme,
            palette,
            layout: GridSpec::default(),
            metrics: ItemMetrics::for_scale(1.0),
            scale: 1.0,
        }
    }

    #[test]
    fn compressed_and_encrypted_items_get_explorer_colors() {
        let mut compressed = Item::new(ItemId(4), "C:/missing/a.txt", ItemFacts::default());
        compressed.compressed = true;
        assert_eq!(compressed_label(&compressed, true), Some(COMPRESSED_LABEL));
        let mut encrypted = Item::new(ItemId(5), "C:/missing/b.txt", ItemFacts::default());
        encrypted.encrypted = true;
        assert_eq!(compressed_label(&encrypted, true), Some(ENCRYPTED_LABEL));
        assert_eq!(compressed_label(&encrypted, false), None);
        assert_eq!(
            compressed_label(
                &Item::new(ItemId(6), "C:/missing/c.txt", ItemFacts::default()),
                true
            ),
            None
        );
    }

    #[test]
    fn extensions_are_shown_only_when_requested() {
        let file = Item::new(ItemId(4), "C:/missing/report.txt", ItemFacts::default());
        assert_eq!(item_label(&file, false), "report");
        assert_eq!(item_label(&file, true), "report.txt");
        let folder = Item::new(ItemId(5), "C:/missing/folder", ItemFacts::default())
            .with_kind(ItemKind::Folder);
        assert_eq!(item_label(&folder, true), "folder");
    }

    #[test]
    fn shortcuts_never_show_their_extension() {
        let lnk = Item::new(ItemId(4), "C:/missing/Notepad.lnk", ItemFacts::default());
        assert_eq!(item_label(&lnk, false), "Notepad");
        assert_eq!(item_label(&lnk, true), "Notepad");
        let url = Item::new(ItemId(5), "C:/missing/example.url", ItemFacts::default());
        assert_eq!(item_label(&url, true), "example");
    }

    #[test]
    fn a_stored_extension_is_hidden_after_the_option_turns_off() {
        let mut file = Item::new(ItemId(4), "C:/missing/report.txt", ItemFacts::default());
        // As captured from the shell while Explorer showed extensions.
        file.label = "report.txt".to_string();
        assert_eq!(item_label(&file, false), "report");
        assert_eq!(item_label(&file, true), "report.txt");
    }

    #[test]
    fn independent_check_boxes_use_the_checked_set() {
        let space = space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState {
                show_check_boxes: true,
                check_boxes_persistent: true,
                checked: vec![ItemId(4)],
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert!(scene.check_boxes_persistent);
        assert!(scene.items[0].checked);
    }

    #[test]
    fn a_cut_item_is_marked_in_the_scene() {
        let space = space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState {
                cut: vec![ItemId(4)],
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert!(scene.items[0].cut);
    }

    #[test]
    fn a_huge_lens_scene_carries_only_the_visible_page() {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            "C:/folder",
        );
        let items: Vec<Item> = (0..2_000)
            .map(|n| {
                Item::new(
                    ItemId(n),
                    format!("C:/folder/file{n}.txt"),
                    ItemFacts::default(),
                )
            })
            .collect();
        assert!(
            desktop
                .apply(Command::SyncLens { id, items }, Rect::new(0, 0, 1920, 1080))
                .is_applied()
        );
        let space = desktop.space(id).unwrap();
        let theme = Theme::default();
        let scene = space_scene(
            space,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert!(
            scene.items.len() < 200,
            "only the page that fits is drawn, not all {} items",
            space.items().len()
        );
        assert!(!scene.items.is_empty());
    }

    #[test]
    fn items_are_placed_below_the_title_in_window_coordinates() {
        let space = space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert_eq!(
            scene.items[0].rect,
            Rect::new(12, space.title_height + 12, 96, 104)
        );
    }

    #[test]
    fn a_small_icons_space_draws_inline_cells() {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Work", Rect::new(500, 300, 240, 200));
        crate::fixtures::add_item(&mut desktop, id, "C:/missing/report.txt");
        crate::fixtures::apply(
            &mut desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView::default().with_mode(ViewMode::SmallIcons),
            },
        );
        let space = desktop.space(id).unwrap();
        let theme = Theme::default();
        let look = SurfaceLook {
            theme: &theme,
            palette: &theme.palette(true),
            layout: GridSpec::default(),
            metrics: ItemMetrics {
                icon_size: 16,
                ..ItemMetrics::for_scale(1.0)
            },
            scale: 1.0,
        };
        let scene = space_scene(space, look, ViewState::default(), &mut IconCache::new());
        assert_eq!(scene.item_layout, ItemLayout::Inline);
        assert_eq!(scene.metrics.icon_size, 16);
        assert_eq!(
            scene.items[0].rect,
            Rect::new(12, space.title_height + 12, 200, 22)
        );
    }

    /// A user-sized space in List view holding ten items, so it fills two
    /// columns and scrolls sideways.
    fn list_space() -> Space {
        let mut desktop = Desktop::new();
        let id = desktop.next_space_id();
        apply(
            &mut desktop,
            Command::CreateSpace {
                title: "List".to_owned(),
                at: Point::ZERO,
                size: Size::new(240, 200),
                locked: false,
                icon: plinth_core::SpaceIcon::None,
                view: plinth_core::SpaceView::default(),
            },
        );
        apply(&mut desktop, Command::KeepSize { id });
        apply(
            &mut desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView::default().with_mode(ViewMode::List),
            },
        );
        for index in 0..10 {
            apply(
                &mut desktop,
                Command::AddItem {
                    space: id,
                    path: format!("C:/missing/{index}.txt").into(),
                    facts: ItemFacts::default(),
                },
            );
        }
        desktop.space(id).unwrap().clone()
    }

    /// A space in Details view holding one item, sized like a lens.
    pub(super) fn details_space() -> Space {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Details", Rect::new(0, 0, 360, 200));
        crate::fixtures::add_item(&mut desktop, id, "C:/missing/report.txt");
        crate::fixtures::apply(
            &mut desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView::default().with_mode(ViewMode::Details),
            },
        );
        desktop.space(id).unwrap().clone()
    }

    #[test]
    fn details_draws_its_header_rows_and_column_text() {
        let subject = details_space();
        let theme = Theme::default();
        let mut cells = |_: &Item| vec!["10/24/2026".into(), "Text Document".into(), "1 KB".into()];
        let (scene, _) = space_scene_with_details(
            &subject,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            Some(&mut cells),
            &mut IconCache::new(),
            None,
        );
        let details = scene
            .details
            .as_ref()
            .expect("a Details scene has a header");
        assert_eq!(
            details
                .columns
                .iter()
                .map(|column| column.label.as_str())
                .collect::<Vec<_>>(),
            ["Name", "Date modified", "Type", "Size"]
        );
        assert_eq!(
            details.columns[3].align,
            plinth_platform::ColumnAlign::Right
        );
        assert!(details.columns[0].rect.right() <= details.columns[1].rect.x);
        assert_eq!(
            scene.items[0].cells,
            ["10/24/2026", "Text Document", "1 KB"]
        );
        // The first row sits right under the header, at the left edge.
        assert_eq!(
            scene.items[0].rect.y,
            subject.title_height + details.header_height
        );
        assert_eq!(scene.items[0].rect.x, 0);
        // No other view carries a header.
        let plain = space_scene(
            &space(),
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert!(plain.details.is_none());
    }

    #[test]
    fn the_scene_marks_where_a_dragged_header_would_land() {
        let subject = details_space();
        let theme = Theme::default();
        let scene = |column_drop| {
            space_scene(
                &subject,
                surface_look(&theme, &theme.palette(true)),
                ViewState {
                    column_drop,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            )
            .details
            .unwrap()
        };
        assert_eq!(scene(None).drop_mark, None);
        let details = scene(Some(2));
        assert_eq!(details.drop_mark, Some(details.columns[2].rect.x));
        let details = scene(Some(4));
        assert_eq!(
            details.drop_mark,
            Some(details.columns[3].rect.right()),
            "past the last column"
        );
    }

    #[test]
    fn a_list_space_fills_columns_and_scrolls_sideways() {
        let space = list_space();
        let theme = Theme::default();
        let build = |scroll| {
            space_scene(
                &space,
                SurfaceLook {
                    theme: &theme,
                    palette: &theme.palette(true),
                    layout: GridSpec::default(),
                    metrics: ItemMetrics {
                        icon_size: 16,
                        ..ItemMetrics::for_scale(1.0)
                    },
                    scale: 1.0,
                },
                ViewState {
                    scroll,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            )
        };
        let top = build(0);
        assert_eq!(top.item_layout, ItemLayout::Inline);
        // 172 px of content holds 7 rows of 22 with 2 px gaps.
        assert_eq!(top.items[0].rect, Rect::new(0, space.title_height, 200, 22));
        assert_eq!(top.items[7].rect.x, 202, "the second column");
        assert_eq!(top.items[7].rect.y, space.title_height);
        let scrolled = build(202);
        assert_eq!(
            scrolled.items[0].id, top.items[7].id,
            "the first column is gone"
        );
        assert_eq!(scrolled.items[0].rect.x, 0, "one column to the left");
    }

    #[test]
    fn the_scroll_thumb_runs_along_the_bottom_in_list() {
        let space = list_space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            SurfaceLook {
                theme: &theme,
                palette: &theme.palette(true),
                layout: GridSpec::default(),
                metrics: ItemMetrics {
                    icon_size: 16,
                    ..ItemMetrics::for_scale(1.0)
                },
                scale: 1.0,
            },
            ViewState::default(),
            &mut IconCache::new(),
        );
        let thumb = scene
            .scroll_thumb
            .expect("the content is wider than the space");
        assert_eq!(thumb.height, ThumbMetrics::of(&theme).thickness);
        assert_eq!(
            thumb.y,
            space.rect().height - SCROLL_THUMB_MARGIN - ThumbMetrics::of(&theme).thickness
        );
        assert!(thumb.width > thumb.height);
        assert_eq!(
            thumb.x,
            ThumbMetrics::of(&theme).track_margin(),
            "as far from the left edge as its far end is from the right"
        );
    }

    #[test]
    fn folded_spaces_draw_no_items() {
        let space = work_space_after(|id| Command::ToggleFold { id });
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert!(scene.items.is_empty());
        assert!(scene.folded);
    }

    #[test]
    fn selection_wins_over_hover() {
        let space = space();
        let theme = Theme::default();
        let palette = theme.palette(true);
        let scene = space_scene(
            &space,
            surface_look(&theme, &palette),
            ViewState {
                hovered: Some(ItemId(4)),
                selected: vec![ItemId(4)],
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert_eq!(scene.items[0].state, ItemState::Selected);
        assert_eq!(scene.tint, palette.tint);
    }

    #[test]
    fn selection_ticks_the_check_box() {
        let space = space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState {
                selected: vec![ItemId(4)],
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert!(scene.items[0].checked);
    }

    #[test]
    fn a_dragged_item_is_drawn_as_dragged_even_when_selected() {
        let space = space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState {
                selected: vec![ItemId(4)],
                dragged: vec![ItemId(4)],
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert_eq!(scene.items[0].state, ItemState::Dragged);
    }

    #[test]
    fn the_settings_highlight_reaches_the_scene() {
        let space = space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState {
                highlight: true,
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert!(scene.highlight);
        assert!(!ViewState::default().highlight);
    }

    #[test]
    fn a_masked_space_carries_no_name_and_a_revealed_one_does() {
        let space = details_space();
        let theme = Theme::default();
        let scene_with = |masked| {
            let mut cells = |_: &Item| vec!["10/24/2026".into(), "Text Document".into()];
            space_scene_with_details(
                &space,
                surface_look(&theme, &theme.palette(true)),
                ViewState {
                    masked,
                    ..ViewState::default()
                },
                Some(&mut cells),
                &mut IconCache::new(),
                None,
            )
            .0
        };
        let hide_names = Masking {
            names: true,
            ..Masking::default()
        };
        let revealed = scene_with(Masking::default());
        assert_eq!(revealed.masked, Masking::default());
        assert_eq!(revealed.items[0].label, "report");
        assert!(
            revealed.items[0]
                .cells
                .contains(&"Text Document".to_owned())
        );

        let masked = scene_with(hide_names);
        assert_eq!(masked.masked, hide_names);
        assert_eq!(masked.title, revealed.title, "a title not hidden shows");
        let item = &masked.items[0];
        assert_eq!(item.label, privacy::redacted("report"));
        let names = std::iter::once(&item.label).chain(&item.cells);
        assert!(
            names
                .flat_map(|text| text.chars())
                .all(|c| !c.is_alphanumeric())
        );
        assert_eq!(item.cells.len(), revealed.items[0].cells.len());

        // A group header names its items' type or initials, so it masks too.
        let mut grouped = revealed.clone();
        grouped
            .group_headers
            .push(plinth_platform::GroupHeaderVisual {
                rect: Rect::new(0, 0, 100, 20),
                label: "Text Document (1)".into(),
                folded: false,
            });
        privacy::mask(&mut grouped, hide_names);
        assert_eq!(
            grouped.group_headers[0].label,
            privacy::redacted("Text Document (1)")
        );
    }

    #[test]
    fn a_space_hiding_its_titles_hides_its_title_and_every_tab_name() {
        let theme = Theme::default();
        let palette = theme.palette(true);
        let space = details_space();
        let mut scene = space_scene(
            &space,
            surface_look(&theme, &palette),
            ViewState::default(),
            &mut IconCache::new(),
        );
        let title = scene.title.clone();
        assert!(!title.is_empty());
        scene.tab_strip = Some(TabStripVisual {
            rect: Rect::new(0, 0, 100, 20),
            orientation: plinth_core::TabOrientation::Top,
            tabs: vec![plinth_platform::TabVisual {
                rect: Rect::new(0, 0, 50, 20),
                label: "Clients".into(),
                active: true,
                hovered: false,
            }],
        });
        let titles = Masking {
            titles: true,
            ..Masking::default()
        };
        privacy::mask(&mut scene, titles);
        assert_eq!(scene.title, privacy::redacted(&title));
        assert_eq!(
            scene.tab_strip.as_ref().unwrap().tabs[0].label,
            privacy::redacted("Clients")
        );
        assert_eq!(scene.items[0].label, "report", "names not hidden show");

        // Title-bar tabs join a scene after it is masked.
        let member = |label: &str| TabMember {
            label: label.to_owned(),
            icon: None,
            has_icon_slot: false,
        };
        let tabs = title_tabs(
            Rect::new(0, 0, 200, 28),
            vec![member("Work"), member("Payroll")],
            (0, 0),
            None,
            Color::rgb(32, 32, 32),
            Color::rgb(32, 32, 32),
            Color::rgb(255, 255, 255),
            plinth_core::ControlStyle::Fluent,
        );
        with_title_tabs(&mut scene, tabs);
        let labels: Vec<&str> = scene
            .title_tabs
            .as_ref()
            .unwrap()
            .tabs
            .iter()
            .map(|tab| tab.label.as_str())
            .collect();
        assert_eq!(
            labels,
            [privacy::redacted("Work"), privacy::redacted("Payroll")]
        );
    }

    #[test]
    fn capture_exclusion_reaches_the_scene() {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Work", Rect::new(0, 0, 240, 200));
        let theme = Theme::default();
        let scene_of = |desktop: &Desktop| {
            space_scene(
                desktop.space(id).unwrap(),
                surface_look(&theme, &theme.palette(true)),
                ViewState::default(),
                &mut IconCache::new(),
            )
        };
        assert!(!scene_of(&desktop).exclude_capture);
        apply(
            &mut desktop,
            Command::SetSpaceExcludeCapture { id, on: true },
        );
        assert!(scene_of(&desktop).exclude_capture);
    }

    #[test]
    fn the_settings_highlight_fades_when_asked() {
        let space = space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState {
                highlight: true,
                highlight_fades: true,
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert!(scene.highlight_fades);
        assert!(!ViewState::default().highlight_fades);
    }

    #[test]
    fn a_status_bar_carries_its_buttons_and_hits_them() {
        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(100, 100, 320, 240),
            "C:/Users/me/Downloads",
        );
        let theme = Theme::default();
        let palette = theme.palette(true);
        let scene = space_scene(
            desktop.space(lens).unwrap(),
            surface_look(&theme, &palette),
            ViewState::default(),
            &mut IconCache::new(),
        );
        let status = scene.status.expect("a new lens shows its status bar");
        assert_eq!(status.buttons.len(), 2);
        assert_eq!(status.rect.y + status.rect.height, 240);
        assert_eq!(
            status.buttons.iter().map(|b| b.mode).collect::<Vec<_>>(),
            [ViewMode::Details, ViewMode::LargeIcons]
        );
        assert!(!status.buttons.iter().any(|button| button.checked));

        // The model side agrees on where each button is.
        let space = desktop.space(lens).unwrap();
        for (index, button) in status.buttons.iter().enumerate() {
            let at = Point::new(
                space.rect().x + button.rect.x + button.rect.width / 2,
                space.rect().y + button.rect.y + button.rect.height / 2,
            );
            assert_eq!(status_button_at(space, at), Some(index));
        }
        assert_eq!(
            status_button_at(space, Point::new(space.rect().x + 5, space.rect().y + 5)),
            None
        );
        assert!(status_tip(0).unwrap().contains("Ctrl+Shift+6"));
        assert!(status_tip(1).unwrap().contains("Ctrl+Shift+2"));

        // The large-icons button is checked once the view is Large icons.
        crate::fixtures::apply(
            &mut desktop,
            Command::SetSpaceView {
                id: lens,
                view: plinth_core::SpaceView {
                    mode: ViewMode::LargeIcons,
                    status_bar: true,
                    ..plinth_core::SpaceView::default()
                },
            },
        );
        let scene = space_scene(
            desktop.space(lens).unwrap(),
            surface_look(&theme, &palette),
            ViewState::default(),
            &mut IconCache::new(),
        );
        let status = scene.status.unwrap();
        assert!(!status.buttons[0].checked);
        assert!(status.buttons[1].checked);
    }

    #[test]
    fn an_unavailable_lens_keeps_its_status_buttons() {
        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(0, 0, 320, 240),
            "C:/Users/me/Downloads",
        );
        let theme = Theme::default();
        let scene = space_scene(
            desktop.space(lens).unwrap(),
            surface_look(&theme, &theme.palette(true)),
            ViewState {
                folder_unavailable: Some(UnavailableReason::Other),
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        let status = scene.status.unwrap();
        assert!(status.segments.is_empty());
        assert_eq!(status.buttons.len(), 2);
    }

    #[test]
    fn tiles_show_their_type_and_size_beside_a_48_px_icon() {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Tiles", Rect::new(0, 0, 460, 300));
        crate::fixtures::add_item(&mut desktop, id, "C:/missing/report.txt");
        crate::fixtures::apply(
            &mut desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView::default().with_mode(ViewMode::Tiles),
            },
        );
        let space = desktop.space(id).unwrap();
        let theme = Theme::default();
        let view = SpaceView::default().with_mode(ViewMode::Tiles);
        let mut cells = |item: &Item| view_cells(&view, item, false);
        let (scene, _) = space_scene_with_details(
            space,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            Some(&mut cells),
            &mut IconCache::new(),
            None,
        );
        assert_eq!(scene.item_layout, ItemLayout::Tiles);
        assert_eq!(scene.metrics.icon_size, 48);
        assert_eq!(scene.items[0].rect.width, 210);
        assert_eq!(scene.items[0].cells.len(), 2, "type and size");
        assert!(scene.details.is_none(), "tiles have no header");
    }

    #[test]
    fn content_rows_show_labelled_details_and_fill_the_width() {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Content", Rect::new(0, 0, 360, 240));
        crate::fixtures::add_item(&mut desktop, id, "C:/missing/report.txt");
        crate::fixtures::apply(
            &mut desktop,
            Command::SetSpaceView {
                id,
                view: plinth_core::SpaceView::default().with_mode(ViewMode::Content),
            },
        );
        let space = desktop.space(id).unwrap();
        let theme = Theme::default();
        let view = SpaceView::default().with_mode(ViewMode::Content);
        let mut cells = |item: &Item| view_cells(&view, item, false);
        let (scene, _) = space_scene_with_details(
            space,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            Some(&mut cells),
            &mut IconCache::new(),
            None,
        );
        assert_eq!(scene.item_layout, ItemLayout::Content);
        assert_eq!(scene.items[0].rect.width, space.content_rect().width);
        assert!(scene.items[0].cells[0].starts_with("Date modified: "));
        assert!(scene.items[0].cells[1].starts_with("Size: "));
    }

    #[test]
    fn a_space_without_its_status_bar_has_none() {
        let space = space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert!(scene.status.is_none());
    }

    #[test]
    fn only_a_lens_asks_for_a_title_icon() {
        let mut desktop = Desktop::new();
        let folder = "C:/Users/me/Downloads";
        let lens =
            crate::fixtures::create_lens(&mut desktop, "Lens", Rect::new(0, 0, 240, 120), folder);
        let lens = desktop.space(lens).unwrap();
        let own = Path::new("");
        assert_eq!(
            title_icon_request(lens, own, None),
            Some((PathBuf::from(folder), None))
        );
        assert_eq!(
            title_icon_request(lens, own, Some(UnavailableReason::Missing)),
            Some((PathBuf::from(folder), Some(UnavailableReason::Missing))),
            "a missing folder requests the missing-folder reason icon"
        );
        assert_eq!(
            title_icon_request(lens, Path::new("Photos"), Some(UnavailableReason::Network)),
            Some((
                Path::new(folder).join("Photos"),
                Some(UnavailableReason::Network)
            )),
            "a browsed lens shows the folder it is in"
        );
        assert_eq!(
            title_icon_request(lens, own, Some(UnavailableReason::Other)),
            Some((PathBuf::from(folder), Some(UnavailableReason::Other))),
            "other unavailability requests the generic folder reason"
        );
        assert_eq!(title_icon_request(&space(), own, None), None);

        let theme = Theme::default();
        let scene = space_scene(
            &space(),
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert!(scene.title_icon.is_none());
    }

    #[test]
    fn a_space_and_the_layer_without_a_glyph_have_no_title_icon() {
        let theme = Theme::default();
        let palette = theme.palette(true);
        let space = space();

        let bare = space_scene(
            &space,
            surface_look(&theme, &palette),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert!(bare.title_icon.is_none());

        let layer = desktop_layer_scene(
            &DesktopLayer::default(),
            Point::new(0, 0),
            surface_look(&theme, &palette),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert!(layer.title_icon.is_none(), "the layer never shows one");
    }

    #[test]
    fn a_lens_drops_into_its_folder_and_everything_else_into_a_space() {
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);
        let drop_into = |space: &Space| {
            space_scene(space, look, ViewState::default(), &mut IconCache::new()).drop_into
        };
        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            "C:/Users/me/Downloads",
        );
        assert_eq!(drop_into(desktop.space(lens).unwrap()), DropInto::Folder);
        assert_eq!(drop_into(&space()), DropInto::Space);
        let layer = desktop_layer_scene(
            &DesktopLayer::default(),
            Point::new(0, 0),
            look,
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert_eq!(layer.drop_into, DropInto::Space);
    }

    #[test]
    fn only_an_unavailable_lens_shows_the_placeholder() {
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);
        let placeholder = |space: &Space, folder_unavailable| {
            let view = ViewState {
                folder_unavailable,
                ..ViewState::default()
            };
            space_scene(space, look, view, &mut IconCache::new()).placeholder
        };
        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            "C:/Users/me/Downloads",
        );
        let lens = desktop.space(lens).unwrap();
        let missing =
            placeholder(lens, Some(UnavailableReason::Missing)).expect("a missing lens says so");
        assert!(missing.starts_with("Folder not found\n"));
        assert!(missing.contains("Downloads"));
        let network = placeholder(lens, Some(UnavailableReason::Network))
            .expect("a disconnected network lens says so");
        assert!(network.starts_with("Network location not available\n"));
        assert!(network.contains("Downloads"));
        let other =
            placeholder(lens, Some(UnavailableReason::Other)).expect("an unavailable lens says so");
        assert!(other.starts_with("Folder not available\n"));
        assert!(other.contains("Downloads"));
        assert_eq!(placeholder(lens, None), None, "an available lens");
        assert_eq!(
            placeholder(&space(), Some(UnavailableReason::Missing)),
            None,
            "a normal space"
        );
        assert_eq!(
            title_icon_request(lens, Path::new("Sub"), Some(UnavailableReason::Network)),
            Some((
                PathBuf::from(r"C:\Users\me\Downloads\Sub"),
                Some(UnavailableReason::Network)
            ))
        );
    }

    #[test]
    fn only_a_browsed_lens_has_a_back_button_and_its_icon_moves_past_it() {
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);
        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(100, 50, 240, 120),
            r"C:\Users\me\Downloads",
        );
        let lens = desktop.space(lens).unwrap();
        let scene = |subfolder: &str| {
            let view = ViewState {
                subfolder: PathBuf::from(subfolder),
                ..ViewState::default()
            };
            space_scene(lens, look, view, &mut IconCache::new())
        };
        assert_eq!(scene("").back_button, None, "at the lens's own folder");
        let back = back_button_rect(lens.title_height);
        assert_eq!(scene("Photos").back_button, Some(back));
        assert_eq!(back_button_rect(28), Rect::new(4, 2, 24, 24));
        assert_eq!(
            title_icon_rect_after(28, Some(back)).x,
            back.right() + BACK_BUTTON_GAP,
            "the icon follows the button"
        );
        assert_eq!(title_icon_rect_after(28, None), title_icon_rect(28));

        // Hit testing is in desktop coordinates, and only while browsed.
        let on_button = Point::new(100 + back.x + 1, 50 + back.y + 1);
        assert!(back_button_at(lens, true, on_button));
        assert!(!back_button_at(lens, false, on_button));
        assert!(!back_button_at(lens, true, Point::new(100 + 200, 50 + 10)));
    }

    #[test]
    fn grouped_title_tabs_reach_the_scene_with_the_icon_in_the_active_tab() {
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);
        let space = space();
        let mut scene = space_scene(&space, look, ViewState::default(), &mut IconCache::new());
        assert!(scene.title_tabs.is_none(), "a lone space has none");
        scene.title_icon = Some(TitleIcon {
            rect: title_icon_rect(28),
            picture: None,
            button: false,
            hovered: false,
        });
        let member = |label: &str| TabMember {
            label: label.to_owned(),
            icon: None,
            has_icon_slot: false,
        };
        let bar = tab_bar(space.rect().width, space.title_height, false, None);
        let tabs = title_tabs(
            bar,
            vec![member("One"), member("Two")],
            (1, 1),
            None,
            palette.tint,
            palette.title_fill,
            palette.title_text,
            theme.control_style,
        );
        let active_icon = tabs.tabs[1].icon_rect;
        with_title_tabs(&mut scene, tabs);
        assert_eq!(
            scene.title_tabs.as_ref().map(|tabs| tabs.tabs.len()),
            Some(2)
        );
        assert_eq!(scene.title_icon.map(|icon| icon.rect), Some(active_icon));
    }

    #[test]
    fn only_a_renaming_title_makes_its_icon_a_button() {
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);
        let space = space();
        let scene = space_scene(&space, look, ViewState::default(), &mut IconCache::new());
        assert!(
            scene.title_icon.as_ref().is_none_or(|icon| !icon.button),
            "outside a rename the icon is not a button"
        );
        // A space with no icon still gets the placeholder while renaming.
        let button = title_icon_button(title_icon_rect(28), None, true);
        assert!(button.button);
        assert!(
            button.picture.is_none(),
            "the painter draws the placeholder"
        );
        assert!(button.hovered);
    }

    #[test]
    fn a_lens_whose_filters_hide_everything_says_so() {
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);
        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            "C:/Users/me/Downloads",
        );
        let lens = desktop.space(lens).unwrap();
        let placeholder = |filtered_out, folder_unavailable| {
            let view = ViewState {
                filtered_out,
                folder_unavailable,
                ..ViewState::default()
            };
            space_scene(lens, look, view, &mut IconCache::new()).placeholder
        };
        assert_eq!(
            placeholder(true, None).as_deref(),
            Some(FILTERED_OUT_PLACEHOLDER)
        );
        assert_eq!(placeholder(false, None), None);
        assert!(
            placeholder(true, Some(UnavailableReason::Missing))
                .unwrap()
                .starts_with("Folder not found"),
            "a missing folder says so first"
        );
    }

    #[test]
    fn a_browsed_title_names_each_folder_below_the_lens() {
        assert_eq!(browse_title("Downloads", Path::new("")), "Downloads");
        assert_eq!(
            browse_title("Downloads", Path::new(r"Photos\2026")),
            "Downloads \u{203A} Photos \u{203A} 2026"
        );
    }

    #[test]
    fn a_browsed_lens_titles_and_places_its_subfolder() {
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);
        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Lens",
            Rect::new(0, 0, 240, 120),
            r"C:\Users\me\Downloads",
        );
        let lens = desktop.space(lens).unwrap();
        let browsed = |subfolder: &str, folder_unavailable| {
            let view = ViewState {
                subfolder: PathBuf::from(subfolder),
                folder_unavailable,
                ..ViewState::default()
            };
            space_scene(lens, look, view, &mut IconCache::new())
        };
        let root = browsed("", Some(UnavailableReason::Other));
        assert_eq!(root.title, "Lens");
        assert!(
            !root.title_keeps_end,
            "the lens's own folder cuts as before"
        );
        let sub = browsed("Photos", Some(UnavailableReason::Other));
        assert_eq!(sub.title, "Lens \u{203A} Photos");
        assert!(sub.title_keeps_end, "a deep title keeps the folder shown");
        assert_eq!(
            sub.placeholder.as_deref(),
            Some("Folder not available\nC:\\Users\\me\\Downloads\\Photos"),
            "the placeholder names the folder shown"
        );
    }

    #[test]
    fn the_selection_box_color_and_border_reach_the_scene() {
        let space = space();
        let theme = Theme {
            marquee_color: Color::rgb(10, 20, 30),
            show_marquee_border: false,
            ..Theme::default()
        };
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert_eq!(scene.marquee_color, Color::rgb(10, 20, 30));
        assert!(!scene.show_marquee_border);
    }

    #[test]
    fn the_focused_item_reaches_the_scene() {
        let space = space();
        let theme = Theme::default();
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState {
                focused: Some(ItemId(4)),
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert_eq!(scene.focused_item, Some(4));
    }

    #[test]
    fn desktop_layer_scene_maps_absolute_positions() {
        let mut layer = DesktopLayer::default();
        let mut item = Item::new(ItemId(4), "C:/missing/report.txt", ItemFacts::default());
        item.position = Point::new(500, 300);
        layer.push_item(item);
        let theme = Theme::default();
        let scene = desktop_layer_scene(
            &layer,
            Point::new(100, 100),
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert!(!scene.chrome);
        assert!(scene.scroll_thumb.is_none());
        assert_eq!(scene.items.len(), 1);
        assert_eq!(scene.items[0].rect.x, 400);
        assert_eq!(scene.items[0].rect.y, 200);
        assert!(scene.text_shadow.is_some());
    }

    #[test]
    fn desktop_layer_drag_scene_keeps_only_the_dragged_ids() {
        let mut layer = DesktopLayer::default();
        for (n, position) in [(1u64, Point::new(500, 300)), (2, Point::new(700, 300))] {
            let mut item = Item::new(
                ItemId(n),
                format!("C:/missing/{n}.txt"),
                ItemFacts::default(),
            );
            item.position = position;
            layer.push_item(item);
        }
        let theme = Theme::default();
        let scene = desktop_layer_drag_scene(
            &layer,
            Point::new(100, 100),
            &[ItemId(2)],
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert_eq!(scene.items.len(), 1);
        assert_eq!(scene.items[0].id, 2);
        assert_eq!(scene.items[0].rect.x, 600);
        assert_eq!(scene.items[0].rect.y, 200);
    }

    #[test]
    fn a_customized_space_draws_with_its_own_theme() {
        let global = Theme::default();
        let mut look = SpaceLook::from_global(&global, &GridSpec::default());
        look.theme.custom_colors = true;
        look.theme.tint = Color::rgb(10, 20, 30);
        look.theme.text = Color::rgb(1, 2, 3);
        look.theme.label_lines = 1;
        let space = work_space_after(|id| Command::SetSpaceLook {
            id,
            custom: true,
            look: Some(look),
        });
        let theme = space.theme(&global);
        let palette = theme.palette(true);
        let scene = space_scene(
            &space,
            surface_look(theme, &palette),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert_eq!(scene.tint.r, 10);
        assert_eq!(scene.title_text, Color::rgb(1, 2, 3));
        assert_eq!(scene.item_text, Color::rgb(1, 2, 3));
        assert_eq!(scene.label_lines, 1);
    }

    #[test]
    fn label_style_flows_into_the_scene() {
        let space = space();
        let theme = Theme {
            label_lines: 1,
            label_size: 140,
            label_shadow: LabelShadow::On,
            ..Theme::default()
        };
        let scene = space_scene(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert_eq!(scene.label_lines, 1);
        assert_eq!(scene.label_size, 140);
        assert!(scene.text_shadow.is_some());
    }

    /// A user-sized space two columns wide holding ten items (ids 1 to 10),
    /// so they overflow it and it scrolls.
    fn tall_space() -> Space {
        let mut desktop = Desktop::new();
        let id = desktop.next_space_id();
        apply(
            &mut desktop,
            Command::CreateSpace {
                title: "Tall".to_owned(),
                at: Point::ZERO,
                size: Size::new(240, 200),
                locked: false,
                icon: plinth_core::SpaceIcon::None,
                view: plinth_core::SpaceView::default(),
            },
        );
        apply(&mut desktop, Command::KeepSize { id });
        for index in 0..10 {
            apply(
                &mut desktop,
                Command::AddItem {
                    space: id,
                    path: format!("C:/missing/{index}.txt").into(),
                    facts: ItemFacts::default(),
                },
            );
        }
        desktop.space(id).unwrap().clone()
    }

    #[test]
    fn only_items_inside_the_content_area_are_drawn() {
        let space = tall_space();
        let theme = Theme::default();
        let build = |scroll| {
            space_scene(
                &space,
                surface_look(&theme, &theme.palette(true)),
                ViewState {
                    scroll,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            )
        };
        let top = build(0);
        // Content is 172 px tall: row 0 (12..116) and row 1 (126..230).
        assert_eq!(
            top.items.iter().map(|item| item.id).collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
        // Scrolled exactly past row 0, whose bottom now meets the title bar.
        let scrolled = build(116);
        assert_eq!(scrolled.items[0].id, 3);
        assert_eq!(scrolled.items[0].rect.y, space.title_height + 10);
    }

    #[test]
    fn drag_scene_keeps_a_scrolled_out_member_at_its_grid_position() {
        let space = tall_space();
        let theme = Theme::default();
        // Item 1 is in the first row; item 10 is several rows down, past the
        // content area, so the space's own scene would not draw it.
        let ids = vec![ItemId(1), ItemId(10)];
        let scene = drag_scene(
            &space,
            &ids,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert_eq!(
            scene.items.iter().map(|item| item.id).collect::<Vec<_>>(),
            [1, 10]
        );
        assert!(scene.items[1].rect.y > scene.items[0].rect.bottom());
        assert_eq!(scene.items[0].state, ItemState::Normal);
    }

    #[test]
    fn scroll_thumb_tracks_position_and_hides_when_content_fits() {
        let theme = Theme::default();
        let layout = GridSpec::default();
        let tall = tall_space();
        let max = ViewLayout::for_space(&tall, ViewMetrics::for_grid(layout))
            .max_scroll(tall.content_rect().size());
        let thumb = |scroll| {
            space_scene(
                &tall,
                surface_look(&theme, &theme.palette(true)),
                ViewState {
                    scroll,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            )
            .scroll_thumb
            .unwrap()
        };
        let margin = ThumbMetrics::of(&theme).track_margin();
        let (start, end) = (thumb(0), thumb(max));
        assert_eq!(start.y - tall.title_height, margin, "below the title bar");
        assert_eq!(
            tall.rect().height - end.bottom(),
            margin,
            "as far above the bottom"
        );
        assert_eq!(start.right(), tall.rect().width - SCROLL_THUMB_MARGIN);

        let short = space();
        let scene = space_scene(
            &short,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            &mut IconCache::new(),
        );
        assert_eq!(scene.scroll_thumb, None);
    }

    /// A Details space of Name and Date modified (400 px) columns, `width` wide.
    fn details_space_of(width: i32, held_name: Option<u16>) -> Space {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Wide", Rect::new(0, 0, width, 200));
        crate::fixtures::apply(&mut desktop, Command::KeepSize { id });
        crate::fixtures::add_item(&mut desktop, id, "C:/missing/report.txt");
        let view = SpaceView {
            mode: ViewMode::Details,
            ..two_column_details().with_name_held(held_name)
        };
        crate::fixtures::apply(&mut desktop, Command::SetSpaceView { id, view });
        desktop.space(id).unwrap().clone()
    }

    #[test]
    fn a_details_header_reports_its_clamped_scroll_and_where_its_columns_show() {
        let theme = Theme::default();
        let scene_at = |scroll_x| {
            space_scene(
                &details_space_of(360, Some(300)),
                surface_look(&theme, &theme.palette(true)),
                ViewState {
                    scroll_x,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            )
        };
        let still = scene_at(0);
        let details = still.details.as_ref().unwrap();
        assert_eq!(details.scroll_x, 0);
        assert_eq!(details.visible, (0, 360), "edge to edge");
        assert_eq!(
            details.columns[0].rect.x, still.items[0].rect.x,
            "unscrolled, a row's contents start where they always did"
        );
        let row = still.items[0].rect;
        assert_eq!(details.row_contents(row), row);

        let scrolled = scene_at(150);
        let details = scrolled.details.as_ref().unwrap();
        assert_eq!(details.scroll_x, 150);
        assert_eq!(
            scrolled.items[0].rect, row,
            "the row stays across the space"
        );
        assert_eq!(
            details.row_contents(row).x,
            details.columns[0].rect.x,
            "its contents move with Name"
        );

        let clamped = scene_at(i32::MAX);
        let details = clamped.details.as_ref().unwrap();
        assert_eq!(details.columns.last().unwrap().rect.right(), 360);
        assert_eq!(details.row_contents(row).x, details.columns[0].rect.x);
    }

    #[test]
    fn the_sideways_thumb_shows_only_when_the_columns_pass_the_edge() {
        let theme = Theme::default();
        let thumb_x = |space: &Space, scroll_x| {
            space_scene(
                space,
                surface_look(&theme, &theme.palette(true)),
                ViewState {
                    scroll_x,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            )
            .scroll_thumb_x
        };
        let wide = details_space_of(360, Some(300));
        let start = thumb_x(&wide, 0).expect("the columns pass the edge");
        let end = thumb_x(&wide, i32::MAX).expect("clamped, not hidden");
        let margin = ThumbMetrics::of(&theme).track_margin();
        assert_eq!(start.height, ThumbMetrics::of(&theme).thickness);
        assert_eq!(start.x, margin);
        assert!(end.x > start.x);
        assert_eq!(start.width, end.width);
        assert_eq!(end.right(), wide.content_rect().width - margin);
        assert_eq!(
            start.y,
            wide.content_rect().bottom()
                - wide.rect().y
                - SCROLL_THUMB_MARGIN
                - ThumbMetrics::of(&theme).thickness
        );

        assert_eq!(
            thumb_x(&details_space_of(1200, None), 0),
            None,
            "the columns fit"
        );
        assert_eq!(thumb_x(&list_space(), 0), None, "not a Details view");
    }

    #[test]
    fn the_rows_thumb_sits_as_far_below_the_details_header_as_above_the_status_bar() {
        let theme = Theme::default();
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Rows", Rect::new(0, 0, 360, 200));
        crate::fixtures::apply(&mut desktop, Command::KeepSize { id });
        for index in 0..20 {
            crate::fixtures::add_item(&mut desktop, id, &format!("C:/missing/{index}.txt"));
        }
        let view = SpaceView {
            status_bar: true,
            ..SpaceView::default().with_mode(ViewMode::Details)
        };
        crate::fixtures::apply(&mut desktop, Command::SetSpaceView { id, view });
        let space = desktop.space(id).unwrap().clone();
        let scene = |scroll| {
            space_scene(
                &space,
                surface_look(&theme, &theme.palette(true)),
                ViewState {
                    scroll,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            )
        };
        let top = scene(0);
        // The header's line is its last row and the status bar's its first,
        // so the clear rows are counted from the header's bottom and up from
        // the content's bottom.
        let header_bottom = space.title_height + top.details.as_ref().unwrap().header_height;
        let content_bottom = space.content_rect().bottom() - space.rect().y;
        assert!(space.status_bar_height() > 0);
        let margin = ThumbMetrics::of(&theme).track_margin();
        let start = top.scroll_thumb.expect("the rows pass the bottom");
        let end = scene(100_000).scroll_thumb.expect("clamped, not hidden");
        assert_eq!(start.y - header_bottom, margin, "below the header's line");
        assert_eq!(
            content_bottom - end.bottom(),
            margin,
            "as far above the status bar's line"
        );
    }

    /// A Details space with more rows than fit and columns past its edge, so
    /// it shows both scroll bars.
    fn two_bar_space() -> Space {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Both", Rect::new(0, 0, 360, 120));
        crate::fixtures::apply(&mut desktop, Command::KeepSize { id });
        for index in 0..20 {
            crate::fixtures::add_item(&mut desktop, id, &format!("C:/missing/{index}.txt"));
        }
        let view = SpaceView {
            mode: ViewMode::Details,
            ..two_column_details().with_name_held(Some(300))
        };
        crate::fixtures::apply(&mut desktop, Command::SetSpaceView { id, view });
        desktop.space(id).unwrap().clone()
    }

    #[test]
    fn a_list_bar_drags_the_view_and_leaves_details_columns_alone() {
        let space = list_space();
        let theme = Theme::default();
        let (_, bars) = space_scene_with_details(
            &space,
            surface_look(&theme, &theme.palette(true)),
            ViewState::default(),
            None,
            &mut IconCache::new(),
            None,
        );
        let bar = bars.view.unwrap();
        assert_eq!(
            bar.target,
            ScrollTarget::View(plinth_core::view_layout::ScrollAxis::Horizontal)
        );
        let grab = bar.thumb.center();
        assert_eq!(bar.page_at(grab), None);
        assert!(bar.drag_to(grab, Point::new(grab.x + 10, grab.y)) > 0);
        assert_eq!(bar.drag_to(grab, Point::new(grab.x, grab.y + 50)), 0);
        assert!(bars.columns.is_none());
    }

    #[test]
    fn an_auto_hidden_scroll_bar_shows_only_while_the_space_is_hovered_or_focused() {
        let space = two_bar_space();
        let bars = |theme: &Theme, hovered_or_focused| {
            let (scene, bars) = space_scene_with_details(
                &space,
                surface_look(theme, &theme.palette(true)),
                ViewState {
                    hovered_or_focused,
                    ..ViewState::default()
                },
                None,
                &mut IconCache::new(),
                None,
            );
            assert_eq!(bars.view.is_some(), scene.scroll_thumb.is_some());
            assert_eq!(bars.columns.is_some(), scene.scroll_thumb_x.is_some());
            (scene.scroll_thumb.is_some(), scene.scroll_thumb_x.is_some())
        };
        let auto_hide = Theme {
            auto_hide_scroll_bar: true,
            ..Theme::default()
        };
        assert_eq!(bars(&auto_hide, false), (false, false), "both hide");
        assert_eq!(bars(&auto_hide, true), (true, true), "both show");
        assert_eq!(
            bars(&Theme::default(), false),
            (true, true),
            "without auto-hide they always show"
        );
    }

    #[test]
    fn the_sideways_thumb_stays_clear_of_the_rows_thumb() {
        let space = two_bar_space();
        let widths = [
            ScrollBarWidth::Thin,
            ScrollBarWidth::Medium,
            ScrollBarWidth::Wide,
        ];
        let radii = [
            plinth_core::theme::corner::SQUARE,
            plinth_core::theme::corner::SMALL,
            plinth_core::theme::corner::WINDOWS,
            plinth_core::theme::corner::MAX,
        ];
        for (scroll_bar_width, corner_radius) in widths
            .into_iter()
            .flat_map(|width| radii.map(|radius| (width, radius)))
        {
            let theme = Theme {
                scroll_bar_width,
                corner_radius,
                backdrop: Backdrop::Solid,
                ..Theme::default()
            };
            let scene = space_scene(
                &space,
                surface_look(&theme, &theme.palette(true)),
                ViewState::default(),
                &mut IconCache::new(),
            );
            let (rows, columns) = (scene.scroll_thumb.unwrap(), scene.scroll_thumb_x.unwrap());
            let case = format!("{scroll_bar_width:?} at radius {corner_radius}");
            assert_eq!(rows.width, scroll_bar_width.px(), "{case}");
            assert_eq!(columns.height, scroll_bar_width.px(), "{case}");
            assert!(rows.bottom() <= columns.y, "{case}: rows' bar ends above");
            assert!(columns.right() <= rows.x, "{case}: columns' bar ends left");
        }
    }

    #[test]
    fn the_scroll_bars_style_reaches_the_scene() {
        let space = two_bar_space();
        let style = |theme: &Theme| {
            space_scene(
                &space,
                surface_look(theme, &theme.palette(true)),
                ViewState::default(),
                &mut IconCache::new(),
            )
            .scroll_thumb_style
        };
        let default = Theme::default();
        assert_eq!(
            style(&default),
            ScrollThumbStyle {
                color: default.palette(true).item_text.with_alpha(110),
                rounded: true,
            },
            "the text color at its old alpha, with round ends"
        );
        let custom = Theme {
            scroll_bar_source: ScrollBarColor::Custom,
            scroll_bar_color: Color::rgb(200, 30, 40),
            scroll_bar_opacity: 100,
            scroll_bar_shape: ScrollBarShape::Square,
            ..Theme::default()
        };
        assert_eq!(
            style(&custom),
            ScrollThumbStyle {
                color: Color::rgb(200, 30, 40),
                rounded: false,
            }
        );
    }

    #[test]
    fn nearly_transparent_spaces_shadow_their_text() {
        let clear = Theme {
            backdrop: plinth_core::Backdrop::Clear,
            tint_opacity: 5,
            ..Theme::default()
        };
        let dark = clear.palette(true);
        assert_eq!(
            auto_text_shadow(dark.item_text, dark.tint.fade(255)).map(|c| c.r),
            Some(0)
        );
        let light = clear.palette(false);
        assert_eq!(
            auto_text_shadow(light.item_text, light.tint.fade(255)).map(|c| c.r),
            Some(255)
        );
        let default = Theme::default().palette(true);
        assert_eq!(
            auto_text_shadow(default.item_text, default.tint.fade(255)),
            None
        );
        // A low per-space opacity makes an otherwise opaque tint transparent.
        assert!(auto_text_shadow(default.item_text, default.tint.fade(20)).is_some());
    }

    #[test]
    fn space_style_carries_the_shadow_setting() {
        let theme = Theme::default();
        assert_eq!(
            space_style(&theme, true).shadow,
            Some(ShadowStyle {
                size: 16,
                opacity: 35,
            })
        );
        let off = Theme {
            show_shadow: false,
            ..theme.clone()
        };
        assert_eq!(space_style(&off, true).shadow, None);
        assert_eq!(layer_style(&theme, true).shadow, None);
    }

    #[test]
    fn onedrive_lens_carries_cloud_status_in_non_details_views_only_for_onedrive() {
        use plinth_core::{CloudStatus, source::FolderEntry};
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);

        let mut desktop = Desktop::new();
        let onedrive_lens = crate::fixtures::create_lens(
            &mut desktop,
            "Share",
            Rect::new(0, 0, 320, 240),
            "C:/Users/me/OneDrive/Share",
        );
        let local_lens = crate::fixtures::create_lens(
            &mut desktop,
            "Downloads",
            Rect::new(0, 0, 320, 240),
            "C:/Users/me/Downloads",
        );
        let normal =
            crate::fixtures::create_space(&mut desktop, "Normal", Rect::new(0, 0, 320, 240));
        crate::fixtures::apply(
            &mut desktop,
            Command::AddItem {
                space: normal,
                path: "C:/Users/me/OneDrive/Share/a.txt".into(),
                facts: ItemFacts {
                    cloud_status: CloudStatus::OnlineOnly,
                    ..ItemFacts::default()
                },
            },
        );
        for lens in [onedrive_lens, local_lens] {
            let folder = desktop.space(lens).unwrap().folder_view().unwrap().clone();
            crate::fixtures::sync_lens(
                &mut desktop,
                lens,
                vec![FolderEntry {
                    path: folder.path.join("doc.docx"),
                    label: String::new(),
                    kind: ItemKind::File,
                    size: Some(1024),
                    modified: None,
                    created: None,
                    hidden: false,
                    cloud_status: CloudStatus::OnlineOnly,
                }],
            );
        }

        for mode in [
            ViewMode::MediumIcons,
            ViewMode::List,
            ViewMode::Tiles,
            ViewMode::Content,
        ] {
            let od_view = SpaceView {
                mode,
                ..desktop.space(onedrive_lens).unwrap().view().clone()
            };
            crate::fixtures::apply(
                &mut desktop,
                Command::SetSpaceView {
                    id: onedrive_lens,
                    view: od_view,
                },
            );
            let od_scene = space_scene(
                desktop.space(onedrive_lens).unwrap(),
                look,
                ViewState {
                    is_onedrive: true,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            );
            assert_eq!(
                od_scene.items[0].cloud_status,
                CloudStatus::OnlineOnly,
                "{mode:?}"
            );

            let local_scene = space_scene(
                desktop.space(local_lens).unwrap(),
                look,
                ViewState {
                    is_onedrive: false,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            );
            assert_eq!(
                local_scene.items[0].cloud_status,
                CloudStatus::None,
                "{mode:?}"
            );

            let normal_scene = space_scene(
                desktop.space(normal).unwrap(),
                look,
                ViewState {
                    is_onedrive: false,
                    ..ViewState::default()
                },
                &mut IconCache::new(),
            );
            assert_eq!(
                normal_scene.items[0].cloud_status,
                CloudStatus::None,
                "{mode:?}"
            );
        }
    }

    #[test]
    fn show_sync_status_off_clears_cloud_status_outside_details_only() {
        use plinth_core::{CloudStatus, source::FolderEntry};
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);

        let mut desktop = Desktop::new();
        let lens = crate::fixtures::create_lens(
            &mut desktop,
            "Share",
            Rect::new(0, 0, 320, 240),
            "C:/Users/me/OneDrive/Share",
        );
        let mut folder = desktop.space(lens).unwrap().folder_view().unwrap().clone();
        folder.show_sync_status = false;
        crate::fixtures::apply(
            &mut desktop,
            Command::SetLensView {
                id: lens,
                view: folder.clone(),
            },
        );
        crate::fixtures::sync_lens(
            &mut desktop,
            lens,
            vec![FolderEntry {
                path: folder.path.join("doc.docx"),
                label: String::new(),
                kind: ItemKind::File,
                size: Some(1024),
                modified: None,
                created: None,
                hidden: false,
                cloud_status: CloudStatus::OnlineOnly,
            }],
        );
        let view_state = ViewState {
            is_onedrive: true,
            ..ViewState::default()
        };

        for mode in [
            ViewMode::LargeIcons,
            ViewMode::MediumIcons,
            ViewMode::SmallIcons,
            ViewMode::List,
            ViewMode::Tiles,
            ViewMode::Content,
        ] {
            let space_view = SpaceView {
                mode,
                ..desktop.space(lens).unwrap().view().clone()
            };
            crate::fixtures::apply(
                &mut desktop,
                Command::SetSpaceView {
                    id: lens,
                    view: space_view,
                },
            );
            let space = desktop.space(lens).unwrap();
            let scene = space_scene(space, look, view_state.clone(), &mut IconCache::new());
            assert_eq!(scene.items[0].cloud_status, CloudStatus::None, "{mode:?}");
            let dragged = drag_scene(
                space,
                &[space.items()[0].id],
                look,
                view_state.clone(),
                &mut IconCache::new(),
            );
            assert_eq!(dragged.items[0].cloud_status, CloudStatus::None, "{mode:?}");
        }

        // Details preserves CloudStatus (Status column is unchanged).
        let details_view = SpaceView {
            mode: ViewMode::Details,
            ..desktop.space(lens).unwrap().view().clone()
        };
        crate::fixtures::apply(
            &mut desktop,
            Command::SetSpaceView {
                id: lens,
                view: details_view,
            },
        );
        let details_scene = space_scene(
            desktop.space(lens).unwrap(),
            look,
            view_state.clone(),
            &mut IconCache::new(),
        );
        assert_eq!(details_scene.items[0].cloud_status, CloudStatus::OnlineOnly);

        // Turning show_sync_status back on restores cloud_status in non-Details views.
        folder.show_sync_status = true;
        crate::fixtures::apply(
            &mut desktop,
            Command::SetLensView {
                id: lens,
                view: folder,
            },
        );
        let list_view = SpaceView {
            mode: ViewMode::List,
            ..desktop.space(lens).unwrap().view().clone()
        };
        crate::fixtures::apply(
            &mut desktop,
            Command::SetSpaceView {
                id: lens,
                view: list_view,
            },
        );
        let restored_scene = space_scene(
            desktop.space(lens).unwrap(),
            look,
            view_state,
            &mut IconCache::new(),
        );
        assert_eq!(
            restored_scene.items[0].cloud_status,
            CloudStatus::OnlineOnly
        );
    }

    #[test]
    fn filter_bar_keeps_content_aligned_shows_zero_match_placeholder_and_status_count() {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Work", Rect::new(0, 0, 300, 220));
        crate::fixtures::apply(
            &mut desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView {
                    status_bar: true,
                    ..SpaceView::default()
                },
            },
        );
        crate::fixtures::add_item(&mut desktop, id, "C:/missing/alpha.txt");
        crate::fixtures::add_item(&mut desktop, id, "C:/missing/beta.txt");
        let space = desktop.space(id).unwrap();
        let theme = Theme::default();
        let palette = theme.palette(true);
        let look = surface_look(&theme, &palette);

        let restored = space_scene(space, look, ViewState::default(), &mut IconCache::new());
        let unfiltered_y = restored.items[0].rect.y;

        let bar = FilterBarVisual {
            rect: Rect::new(148, 3, 120, 22),
            clear_rect: Rect::new(246, 3, 22, 22),
            replaces_title: false,
            text: plinth_platform::TextEdit::new("bet"),
            focused: true,
            clear_hovered: false,
        };
        let proj = std::sync::Arc::new(FilterProjection::from_matches(2, |i| i == 1));
        let filtered = space_scene(
            space,
            look,
            ViewState {
                filter: Some(proj),
                filter_query: Some("bet".into()),
                filter_bar: Some(bar.clone()),
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert_eq!(filtered.items.len(), 1);
        assert_eq!(filtered.items[0].label, "beta");
        assert_eq!(filtered.items[0].rect.y, unfiltered_y);
        assert_eq!(filtered.placeholder, None);
        assert_eq!(filtered.status.unwrap().segments[0], "1 of 2 items");

        let zero = std::sync::Arc::new(FilterProjection::from_matches(2, |_| false));
        let empty = space_scene(
            space,
            look,
            ViewState {
                filter: Some(zero),
                filter_query: Some("zzz".into()),
                filter_bar: Some(bar),
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert!(empty.items.is_empty());
        assert_eq!(empty.placeholder.as_deref(), Some("No items match \"zzz\""));
        assert_eq!(empty.status.unwrap().segments[0], "0 of 2 items");
    }

    #[test]
    fn temp_unfolded_tabbed_space_renders_items_status_and_tab_strip() {
        let mut desktop = Desktop::new();
        let id = crate::fixtures::create_space(&mut desktop, "Tabbed", Rect::new(0, 0, 320, 220));
        crate::fixtures::add_item(&mut desktop, id, "C:/missing/one.txt");
        apply(
            &mut desktop,
            Command::SetSpaceView {
                id,
                view: SpaceView {
                    status_bar: true,
                    ..SpaceView::default()
                },
            },
        );
        apply(
            &mut desktop,
            Command::SetSpaceTabs {
                id,
                tabs: plinth_core::TabSettings {
                    enabled: true,
                    size: 26,
                    ..Default::default()
                },
            },
        );
        apply(&mut desktop, Command::SetFolded { id, folded: true });
        let space = desktop.space(id).unwrap();
        assert!(space.content_rect().is_empty());
        assert!(!space.content_rect_when(false).is_empty());
        assert!(space.tab_strip_rect_when(false).is_some());

        let theme = Theme::default();
        let palette = theme.palette(false);
        let layout = GridSpec::default();
        let look = SurfaceLook {
            theme: &theme,
            palette: &palette,
            layout,
            metrics: ItemMetrics::for_scale(1.0),
            scale: 1.0,
        };
        let strip = tab_strip_visual(space, false, &["1".into()], 0, None, 1.0);
        let scene = space_scene(
            space,
            look,
            ViewState {
                temp_unfolded: true,
                tab_strip: strip,
                ..ViewState::default()
            },
            &mut IconCache::new(),
        );
        assert!(!scene.folded);
        assert_eq!(scene.items.len(), 1);
        assert!(scene.status.is_some());
        assert!(scene.tab_strip.is_some());
    }

    #[test]
    fn space_style_maps_all_builtin_os_themes() {
        use plinth_core::{
            BUILTIN_THEMES, ControlStyle, CornerRounding, FrameStyle, ScrollBarStyle,
            TitleAlignment, TitleBarStyle, TitleTextEffect,
        };

        let style_for = |name: &str| {
            let entry = BUILTIN_THEMES
                .iter()
                .find(|entry| entry.name == name)
                .unwrap();
            let look = entry.look();
            (look.theme.scroll_bar_style, space_style(&look.theme, false))
        };

        let (sb11, s11) = style_for("Windows 11");
        assert_eq!(sb11, ScrollBarStyle::Floating);
        assert_eq!(s11.control_style, ControlStyle::Fluent);
        assert_eq!(s11.corner_rounding, CornerRounding::All);
        assert_eq!(s11.title_bar_style, TitleBarStyle::Shaded);

        let (sb10, s10) = style_for("Windows 10");
        assert_eq!(sb10, ScrollBarStyle::FlatTracked);
        assert_eq!(s10.frame_style, FrameStyle::Flat);
        assert_eq!(s10.control_style, ControlStyle::Flat);

        let (sb10_na, s10_na) = style_for("Windows 10 (non-accent)");
        assert_eq!(sb10_na, ScrollBarStyle::FlatTracked);
        assert_eq!(s10_na.frame_style, FrameStyle::Flat);
        assert_eq!(s10_na.control_style, ControlStyle::Flat);

        let (sb8, s8) = style_for("Windows 8");
        assert_eq!(sb8, ScrollBarStyle::FlatTracked);
        assert_eq!(s8.title_alignment, TitleAlignment::Center);
        assert_eq!(s8.control_style, ControlStyle::Flat);

        let (sb8_na, s8_na) = style_for("Windows 8 (non-accent)");
        assert_eq!(sb8_na, ScrollBarStyle::FlatTracked);
        assert_eq!(s8_na.title_alignment, TitleAlignment::Center);

        let (sb_v, s_v) = style_for("Windows Vista");
        assert_eq!(sb_v, ScrollBarStyle::Aero);
        assert_eq!(s_v.title_bar_style, TitleBarStyle::AeroGlass);
        assert_eq!(s_v.frame_style, FrameStyle::GlassBevel);
        assert_eq!(s_v.title_text_effect, TitleTextEffect::GlassGlow);

        let (sb_xp, s_xp) = style_for("Windows XP");
        assert_eq!(sb_xp, ScrollBarStyle::Luna);
        assert_eq!(s_xp.corner_rounding, CornerRounding::TopOnly);
        assert_eq!(s_xp.frame_style, FrameStyle::Luna);
        assert_eq!(s_xp.title_bar_style, TitleBarStyle::VerticalGradient);
        assert_eq!(s_xp.title_text_effect, TitleTextEffect::DropShadow);
        assert!(!s_xp.dwm_draws_frame());

        let (sb_xp_aero, s_xp_aero) = style_for("Windows XP (Frutiger Aero)");
        assert_eq!(sb_xp_aero, ScrollBarStyle::Aero);
        assert_eq!(s_xp_aero.corner_rounding, CornerRounding::TopOnly);
        assert_eq!(s_xp_aero.frame_style, FrameStyle::GlassBevel);
        assert_eq!(s_xp_aero.title_bar_style, TitleBarStyle::AeroGlass);
        assert_eq!(s_xp_aero.title_text_effect, TitleTextEffect::DropShadow);
        assert!(!s_xp_aero.dwm_draws_frame());

        let (sb98, s98) = style_for("Windows 95–98");
        assert_eq!(sb98, ScrollBarStyle::Classic3D);
        assert_eq!(s98.frame_style, FrameStyle::Bevel3D);
        assert_eq!(s98.title_bar_style, TitleBarStyle::HorizontalGradient);
        assert_eq!(s98.control_style, ControlStyle::Classic);

        for modern in [
            "Obsidian Glass",
            "Nord Frost",
            "Catppuccin Mocha",
            "Adwaita Dark",
            "Paper Light",
            "Matcha Mist",
        ] {
            let (sb, style) = style_for(modern);
            assert_eq!(sb, ScrollBarStyle::Floating, "{modern}");
            assert_eq!(style.control_style, ControlStyle::Fluent, "{modern}");
        }
        assert_eq!(
            style_for("Obsidian Glass").1.frame_style,
            FrameStyle::GlassBevel
        );
        assert_eq!(
            style_for("Adwaita Dark").1.title_alignment,
            TitleAlignment::Center
        );
    }
}
