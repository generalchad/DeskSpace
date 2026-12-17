mod debug_console;
mod edit;
mod error;
mod fact_jobs;
mod icon_queue;
mod input;
mod page_scroll;
mod render;
mod settings_cards;
mod startup;
mod title_scroll;
mod ui;
mod win32;

pub use debug_console::format_line;
pub use edit::{EditKey, EditOutcome, MoveDir, TextEdit};
pub use error::PlatformError;
pub use fact_jobs::FactBatch;
pub use input::{
    ClipboardAction, DebugEvent, DropAction, Event, FolderListing, MouseButton, NavDir, NavKey,
    SelectionKey, SettingsEvent, ShellItem, SpaceEvent, TrayEvent, VERBS, Verb, VerbError,
    VerbSpec, WatchKey, ZoomAction,
};
pub use plinth_core::Glyph;
pub use render::{
    CheckBoxAnchor, ColumnAlign, Content, DetailsColumnKind, DetailsColumnVisual, DetailsView,
    DropInto, FilterBarVisual, FoldButton, Geometry, GroupHeaderVisual, GuidesVisual,
    ITEM_ICON_SIZE, Icon, ItemLayout, ItemMetrics, ItemState, ItemVisual, Mask, Masking, Play,
    ScrollBarVisual, ScrollThumbStyle, ShadowStyle, Side, SpaceScene, SpaceStyle, StatusBar,
    StatusButtonVisual, TabStripVisual, TabVisual, TitleEdit, TitleIcon, TitlePicture, TitleTab,
    TitleTabs, Transition, TransitionFrame, Way, ZoomBar, item_check_box, item_check_box_hit,
};
pub use startup::{millis as startup_millis, start as start_startup_clock};
pub use ui::{
    CursorShape, CustomShortcut, DebugControl, DebugControlKind, DebugPanel, DebugSection, Field,
    FieldKind, FieldValue, HeaderIcon, IconChoice, IconPickerRequest, LogLevel, LogLine, MenuEntry,
    PickerSet, PreviewItem, ScopeIcon, SettingsBanner, SettingsButton, SettingsForm,
    SettingsHeader, SettingsNav, SettingsNavEntry, SettingsNavGroup, SettingsPage, SettingsScope,
    ShortcutTarget, SliderMark, SpacePreview,
};
pub use win32::Placement;
pub use win32::autostart::set_start_with_windows;
pub use win32::debug_info::{
    HookState, MonitorRow, ProcessStats, TaskbarRow, WindowRow, foreground_window, monitors,
    process_stats,
};
pub use win32::desktop_entry::{DesktopVerb, set_desktop_verbs};
pub use win32::desktop_icons::{
    hide as hide_desktop_icons, rehide_if_active as rehide_desktop_icons,
    restore as restore_desktop_icons, take_explorer_rename,
};
pub use win32::desktop_items::{
    DesktopEntry, desktop_directory, downloads_directory, enumerate_desktop_items, file_is_gone,
    format_bytes, format_date, format_kb, item_facts, local_today, notify_moved, profile_directory,
    type_name,
};
pub use win32::display_settings::{
    CheckBoxMode, DESKTOP_ICON_RANGE, DESKTOP_ICON_STEP, ShellDisplay, desktop_display,
    desktop_display_since, next_desktop_icon_size, set_desktop_icon_size,
};
pub use win32::dpi::{enable_per_monitor_awareness, monitor_dpi_at, scale_for};
pub use win32::drag_image::DragImage;
pub use win32::file_move::move_no_replace;
pub use win32::file_op::OnCollision;
pub use win32::glyphs::GlyphCache;
pub use win32::hotkey::{Hotkey, HotkeySpec, hotkey_id, parse as parse_hotkey};
pub use win32::icons::{IconCache, IconUser, ThumbnailMode};
pub use win32::instance::{InstanceGuard, claim as claim_instance, instance_key};
pub use win32::names::{is_inside, same_name_ignoring_case, upper_name};
pub use win32::shell_items::{DragEffect, DragResult, ItemMenuChoice};
pub use win32::shortcuts::{create_custom_shortcut, create_shortcut, resolve_path, shell_item_at};
pub use win32::system::{
    alt_key_down, cursor_pos, drag_threshold, idle_time, system_accent_color, system_animations,
    system_uses_dark_mode, transparency_enabled, user_is_presenting, virtual_desktop_rect,
    windows_build, work_area_at,
};
pub use win32::verb_signal::{VerbDelivery, signal_verb};
pub use win32::watchdog::{
    arm as arm_watchdog, is_running as watchdog_running, is_watchdog, run_watchdog,
    signal_clean_exit as signal_watchdog_clean_exit, watchdog_pid,
};
pub use win32::{
    ClipboardFiles, EventHandler, RunOptions, Ui, Waker, alert, choose_with_options, layer_dpi,
    run, space_dpi,
};

pub type Result<T, E = PlatformError> = std::result::Result<T, E>;

/// The threshold over which a scene step is logged at `debug` instead of
/// `trace`: half the 8 ms the UI thread may spend on one event, so a `-v` log
/// shows only the steps already taking a large part of it.
pub const SCENE_STEP_BUDGET: std::time::Duration = std::time::Duration::from_millis(4);
