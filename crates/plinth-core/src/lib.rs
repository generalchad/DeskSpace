#![forbid(unsafe_code)]

pub mod animation;
pub mod app_icon;
pub mod command;
pub mod desktop;
pub mod desktop_layer;
pub mod filter;
pub mod fold;
pub mod geometry;
pub mod icon;
pub mod icon_match;
pub mod icon_set;
pub mod id;
pub mod item;
pub mod label;
pub mod layout;
pub mod lenient;
pub mod lens_build;
pub mod placement;
pub mod restack;
pub mod snap;
pub mod source;
pub mod space;
mod space_chrome;
mod space_look;
pub mod tabs;
pub mod text;
pub mod theme;
pub mod typography;
pub mod view;
pub mod view_layout;
pub mod wildcard;

mod sort;
mod tab_group;

pub use app_icon::{AppIcon, CalendarWindow, SEASONAL_ICONS, SeasonalIcon, app_icon_for_date};
pub use command::{Command, CommandOutcome, Touched};
pub use desktop::Desktop;
pub use desktop_layer::DesktopLayer;
pub use filter::{FilterProjection, FilterQuery};
pub use fold::{
    FOLD_HOVER_DELAY_DEFAULT, FOLD_HOVER_DELAY_RANGE, FOLD_IDLE_SECS_RANGE, FoldAnchor,
    FoldOpenMode, FoldSettings, compact_title_rect,
};
pub use geometry::{Point, Rect, Size};
pub use icon::{IconRef, SpaceIcon};
pub use icon_set::{Glyph, IconSet};
pub use id::{GroupId, ItemId, SpaceId};
pub use item::{CloudStatus, Item, ItemFacts, ItemKind, SortKey, is_shortcut_file};
pub use layout::GridSpec;
pub use lens_build::{ItemIdBlock, LensBuilder, LensList, LensRules};
pub use snap::{
    AlignmentGuide, GapGuide, GuideAxis, SnapGuides, SnapOptions, SnapResult, auto_gap_axes,
    fit_resized_rect, measure_guides, resize_min_size, snap_move, snap_resize,
};
pub use sort::SortRule;
pub use source::{
    FolderEntry, FolderView, LensTitle, MODIFIED_WINDOW_STEP_SECS, SpaceSource, UnavailableReason,
    lens_title,
};
pub use space::{ResizeEdges, Space, SpaceLook};
pub use tabs::{
    DEFAULT_TAB_SIZE, Paginate, TAB_SIZE_RANGE, TabMembership, TabOrientation, TabSettings,
    clamp_page, group_page_count, group_page_items, group_page_labels, group_page_projection,
    page_count, page_grouping, page_items, page_labels, page_projection, page_range,
};
pub use theme::{
    BUILTIN_THEMES, Backdrop, BorderSource, BuiltinTheme, Color, ContentWellInsets, ControlStyle,
    CornerRounding, FoldButtonVisibility, FrameStyle, LabelShadow, Palette, Preset, ScrollBarColor,
    ScrollBarShape, ScrollBarStyle, ScrollBarWidth, Theme, ThemeDefaults, ThemeMode,
    TitleAlignment, TitleBarStyle, TitleColorSource, TitleTextEffect, TitleTextSource,
    builtin_theme, content_well_insets,
};
pub mod grouping;
pub use view::{
    COLUMN_WIDTH_RANGE, Column, ColumnSpec, Extensions, GroupBy, SPACE_ICON_SIZE_RANGE, SpaceView,
    Thumbnails, ViewMode,
};
pub use view_layout::{ScrollAxis, ViewLayout, ViewMetrics};
