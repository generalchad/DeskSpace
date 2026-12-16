//! The settings field ids.

/// Settings control ids. Never renumber one; a new field takes the highest
/// value plus one. 25 and 26, freed by the removed placement setting, and 18,
/// 44, and 164, headings whose pages merged, stay unused.
/// `field_ids_are_unique` guards the list.
pub mod field {
    pub const MATERIAL_HEADING: u32 = 1;
    pub const MODE: u32 = 2;
    pub const BACKDROP: u32 = 3;
    pub const CORNERS: u32 = 4;
    pub const TINT_OPACITY: u32 = 5;
    pub const TITLE_SHADING: u32 = 6;
    pub const BORDER: u32 = 7;
    pub const COLORS_HEADING: u32 = 8;
    pub const CUSTOM_COLORS: u32 = 9;
    pub const TINT: u32 = 10;
    pub const TEXT: u32 = 11;
    pub const RESET: u32 = 12;
    pub const COMPATIBILITY_NOTE: u32 = 13;
    pub const LABELS_HEADING: u32 = 14;
    pub const LABEL_LINES: u32 = 15;
    pub const LABEL_SIZE: u32 = 16;
    pub const LABEL_SHADOW: u32 = 17;
    pub const GRID_GAP: u32 = 19;
    pub const GRID_PADDING: u32 = 41;
    pub const PRESET: u32 = 42;
    pub const ICON_SIZE: u32 = 43;

    pub const OVERLAY_SIZE: u32 = 45;
    pub const OVERLAY_NOTE: u32 = 46;

    pub const BEHAVIOR_HEADING: u32 = 20;
    pub const HOTKEY: u32 = 21;
    pub const HOTKEY_NOTE: u32 = 22;
    pub const START_HIDDEN: u32 = 23;
    pub const SNAP: u32 = 24;

    pub const ABOUT_HEADING: u32 = 30;
    pub const ABOUT_SUMMARY: u32 = 31;
    pub const ABOUT_LICENSE: u32 = 32;
    pub const CONFIG_PATH: u32 = 33;
    pub const ABOUT_ICONS: u32 = 137;
    pub const USE_ACCENT: u32 = 47;
    pub const UI_MODE: u32 = 48;
    pub const START_WITH_WINDOWS: u32 = 49;
    pub const TAKE_OVER_DESKTOP: u32 = 50;

    pub const HOTKEYS_HEADING: u32 = 51;
    pub const HOTKEY_NEW_SPACE: u32 = 52;
    pub const HOTKEY_NEW_SPACE_NOTE: u32 = 53;
    pub const HOTKEY_SETTINGS: u32 = 54;
    pub const HOTKEY_SETTINGS_NOTE: u32 = 55;
    pub const HOTKEY_PEEK: u32 = 245;
    pub const HOTKEY_PEEK_NOTE: u32 = 246;

    pub const NEW_SPACES_HEADING: u32 = 56;
    pub const NEW_SPACE_TITLE: u32 = 57;
    pub const NEW_SPACE_WIDTH: u32 = 58;
    pub const NEW_SPACE_HEIGHT: u32 = 59;
    pub const NEW_SPACE_LOCKED: u32 = 60;
    pub const NEW_SPACES_NOTE: u32 = 61;
    pub const FIT_CONTENTS: u32 = 62;
    pub const FIT_TO_GRID: u32 = 63;
    pub const MARQUEE_COLOR: u32 = 64;
    pub const MARQUEE_BORDER: u32 = 65;
    pub const NEW_SPACE_ICON: u32 = 138;

    pub const UPDATES_HEADING: u32 = 66;
    pub const CHECK_UPDATES: u32 = 67;
    pub const CHECK_UPDATES_NOTE: u32 = 68;
    pub const CHECK_UPDATES_NOW: u32 = 69;

    pub const SHORTCUTS_NOTE: u32 = 70;
    pub const SPACE_PREVIEW: u32 = 71;
    pub const INSTALL_UPDATES: u32 = 72;

    // The Animations page's note and button, then its cards (ROADMAP D12),
    // one block per kind; `ANIMATION_CARDS` says which card each belongs to.
    // Fold's detail and direction are kept for it although Fold offers
    // neither. 80-86 were New space's page, merged into Startup (73-79) on
    // 2026-10-18, and 90, 91, 97, and 98 the notes and buttons Delete and Fold
    // had as pages; they stay unused.
    pub const ANIM_STARTUP_HEADING: u32 = 73;
    pub const ANIMATIONS_NOTE: u32 = 74;
    pub const ANIMATIONS_OPEN_WINDOWS: u32 = 75;
    pub const ANIM_STARTUP_EFFECT: u32 = 76;
    pub const ANIM_STARTUP_DURATION: u32 = 77;
    pub const ANIM_STARTUP_DETAIL: u32 = 78;
    pub const ANIM_STARTUP_DIRECTION: u32 = 79;
    pub const ANIM_STARTUP_ORDER: u32 = 87;
    pub const ANIM_STAGGER: u32 = 88;
    pub const ANIM_DELETE_HEADING: u32 = 89;
    pub const ANIM_DELETE_EFFECT: u32 = 92;
    pub const ANIM_DELETE_DURATION: u32 = 93;
    pub const ANIM_DELETE_DETAIL: u32 = 94;
    pub const ANIM_DELETE_DIRECTION: u32 = 95;
    pub const ANIM_FOLD_HEADING: u32 = 96;
    pub const ANIM_FOLD_EFFECT: u32 = 99;
    pub const ANIM_FOLD_DURATION: u32 = 100;
    pub const ANIM_FOLD_DETAIL: u32 = 101;
    pub const ANIM_FOLD_DIRECTION: u32 = 102;
    pub const BORDER_WIDTH: u32 = 103;
    pub const BORDER_SOURCE: u32 = 104;
    pub const BORDER_COLOR: u32 = 105;
    pub const BORDER_OPACITY: u32 = 106;
    pub const SHADOW: u32 = 107;
    pub const SHADOW_SIZE: u32 = 108;
    pub const SHADOW_OPACITY: u32 = 109;
    pub const ICON_DOWNLOADS: u32 = 139;
    pub const ICON_DOWNLOADS_NOTE: u32 = 140;

    pub const LENS_HEADING: u32 = 110;
    pub const LENS_PATH: u32 = 111;
    pub const LENS_UNAVAILABLE_NOTE: u32 = 241;
    pub const LENS_OPEN: u32 = 112;
    pub const LENS_CHANGE: u32 = 113;
    pub const LENS_CONTENTS_HEADING: u32 = 114;
    pub const LENS_SHOW_HIDDEN: u32 = 115;
    pub const LENS_SHOW_SYNC_STATUS: u32 = 247;
    pub const LENS_TITLE_HEADING: u32 = 116;
    pub const LENS_TITLE_MODE: u32 = 117;
    pub const LENS_TITLE_TEXT: u32 = 118;
    pub const LENS_FILTER_HEADING: u32 = 141;
    pub const LENS_SHOW_ONLY: u32 = 142;
    pub const LENS_HIDE: u32 = 143;
    pub const LENS_LIMIT: u32 = 242;
    pub const LENS_MODIFIED: u32 = 243;
    pub const LENS_LIMIT_NOTE: u32 = 244;

    pub const NEW_SPACES_VIEW_HEADING: u32 = 144;
    pub const NEW_SPACE_VIEW_MODE: u32 = 145;
    pub const NEW_SPACE_STATUS_BAR: u32 = 146;
    pub const NEW_SPACES_SORT_HEADING: u32 = 147;
    pub const NEW_SPACE_SORT_KEY: u32 = 148;
    pub const NEW_SPACE_ORDER: u32 = 149;
    pub const NEW_SPACE_FOLDERS_FIRST: u32 = 150;
    pub const NEW_SPACE_KEEP_SORTED: u32 = 151;

    pub const VIEW_HEADING: u32 = 119;
    pub const VIEW_MODE: u32 = 120;
    pub const VIEW_STATUS_BAR: u32 = 121;
    pub const VIEW_SORT_HEADING: u32 = 122;
    pub const VIEW_SORT_KEY: u32 = 123;
    pub const VIEW_ORDER: u32 = 124;
    pub const VIEW_FOLDERS_FIRST: u32 = 125;
    pub const VIEW_KEEP_SORTED: u32 = 126;
    pub const VIEW_EXTENSIONS: u32 = 152;
    pub const VIEW_THUMBNAILS: u32 = 248;
    pub const VIEW_COMPACT: u32 = 153;
    pub const VIEW_GROUP: u32 = 154;
    pub const VIEW_GROUP_ORDER: u32 = 155;

    pub const LENSES_VIEW_HEADING: u32 = 127;
    pub const LENSES_VIEW_MODE: u32 = 128;
    pub const LENSES_STATUS_BAR: u32 = 129;
    pub const LENSES_SORT_HEADING: u32 = 130;
    pub const LENSES_SORT_KEY: u32 = 131;
    pub const LENSES_ORDER: u32 = 132;
    pub const LENSES_FOLDERS_FIRST: u32 = 133;
    pub const LENSES_SHOW_HIDDEN: u32 = 134;
    pub const LENSES_TITLE_HEADING: u32 = 135;
    pub const LENSES_TITLE_MODE: u32 = 136;
    pub const LENSES_GROUP: u32 = 156;
    pub const LENSES_GROUP_ORDER: u32 = 157;

    // Theme files: the list on the theme page and its two actions.
    pub const THEMES: u32 = 158;
    pub const SAVE_THEME: u32 = 159;
    pub const LOAD_THEME: u32 = 160;

    // The cards' headings (D26), one per group a page now splits into.
    pub const BORDER_HEADING: u32 = 161;
    pub const SHADOW_HEADING: u32 = 162;
    pub const ICONS_HEADING: u32 = 163;
    pub const SELECTION_HEADING: u32 = 165;
    pub const THEMES_HEADING: u32 = 166;
    pub const DESKTOP_HEADING: u32 = 167;
    pub const LOOK_HEADING: u32 = 168;
    pub const SPACE_ICONS_HEADING: u32 = 169;
    pub const NEW_SPACES_INTRO_NOTE: u32 = 170;

    // The Fonts page. Each `Role` has `FONT_SLOTS` ids from
    // `FONTS + role * FONT_SLOTS`: its heading, then its family, size, and
    // weight (`settings/fonts.rs`), so 171-210; its note is
    // `FONT_NOTES + role`, 211-220. A role is never renumbered. 171-190 and
    // 211-215, the window roles', and 221, 222, and 224, the removed window
    // fonts page's, stay unused.
    pub const FONTS: u32 = 171;
    pub const FONT_SLOTS: u32 = 4;
    pub const FONT_NOTES: u32 = 211;
    pub const RESET_FONTS: u32 = 223;
    pub const SUGGEST_ICONS: u32 = 225;

    // The regrouped pages' headings and notes (D26, 2026-11-30).
    pub const THEMES_NOTE: u32 = 226;
    pub const CORNERS_HEADING: u32 = 227;
    pub const CORNERS_NOTE: u32 = 228;
    pub const PRESET_NOTE: u32 = 229;
    pub const OVERLAY_HEADING: u32 = 230;
    pub const SNAP_HEADING: u32 = 231;
    pub const HOTKEYS_NOTE: u32 = 232;
    pub const KEEP_SORTED_NOTE: u32 = 233;
    pub const VIEW_SIZE_HEADING: u32 = 234;
    pub const FIT_NOTE: u32 = 235;
    pub const LENS_CHANGE_NOTE: u32 = 236;
    pub const LENS_RESIZE_TO_FIT: u32 = 237;
    pub const LENS_RESIZE_NOTE: u32 = 238;
    pub const LENSES_RESIZE_TO_FIT: u32 = 239;
    pub const LENSES_RESIZE_NOTE: u32 = 240;

    pub const ZOOM_HEADING: u32 = 249;
    pub const ZOOM_SWITCHES_VIEWS: u32 = 250;
    pub const ZOOM_SWITCHES_VIEWS_NOTE: u32 = 251;

    pub const TABS_HEADING: u32 = 252;
    pub const TABS_ENABLED: u32 = 253;
    pub const TABS_ORIENTATION: u32 = 254;
    pub const TABS_SIZE: u32 = 255;
    pub const TABS_NOTE: u32 = 256;
    pub const TABS_PAGINATE: u32 = 257;

    pub const SNAP_TO_SPACES: u32 = 258;
    pub const SNAP_TO_SPACES_NOTE: u32 = 259;
    pub const SHOW_MEASURING_GUIDES: u32 = 260;

    // Fold open modes, compact bar, and title fold button (D36).
    pub const THEME_FOLD_BUTTON: u32 = 261;
    pub const SPACE_FOLD_HEADING: u32 = 262;
    pub const SPACE_FOLD_OPEN_MODE: u32 = 263;
    pub const SPACE_FOLD_HOVER_DELAY: u32 = 264;
    pub const SPACE_FOLD_IDLE_SECS: u32 = 265;
    pub const SPACE_FOLD_COMPACT: u32 = 266;
    pub const SPACE_FOLD_ANCHOR: u32 = 267;
    pub const NEW_SPACE_FOLD_HEADING: u32 = 268;
    pub const NEW_SPACE_FOLD_OPEN_MODE: u32 = 269;
    pub const NEW_SPACE_FOLD_HOVER_DELAY: u32 = 270;
    pub const NEW_SPACE_FOLD_IDLE_SECS: u32 = 271;
    pub const NEW_SPACE_FOLD_COMPACT: u32 = 272;
    pub const NEW_SPACE_FOLD_ANCHOR: u32 = 273;

    // Settings backup and reset (D50).
    pub const BACKUP_HEADING: u32 = 274;
    pub const EXPORT_SETTINGS: u32 = 275;
    pub const IMPORT_SETTINGS: u32 = 276;
    pub const RESET_SETTINGS: u32 = 277;
    pub const BACKUP_NOTE: u32 = 278;

    // The update channel (D6).
    pub const PRERELEASE_UPDATES: u32 = 279;

    // Privacy mode and capture exclusion (D34): a space's View page card,
    // the session-only switch for every space on General, and its hotkey.
    pub const PRIVACY_HEADING: u32 = 280;
    pub const PRIVACY_MODE: u32 = 281;
    pub const PRIVACY_EXCLUDE_CAPTURE: u32 = 282;
    pub const PRIVACY_NOTE: u32 = 283;
    pub const GLOBAL_PRIVACY_HEADING: u32 = 284;
    pub const GLOBAL_PRIVACY: u32 = 285;
    pub const GLOBAL_PRIVACY_NOTE: u32 = 286;
    pub const HOTKEY_PRIVACY: u32 = 287;
    pub const HOTKEY_PRIVACY_NOTE: u32 = 288;
    // What Privacy mode hides and what reveals it, on General (D34).
    pub const PRIVACY_BLUR_ICONS: u32 = 289;
    pub const PRIVACY_HIDE_NAMES: u32 = 290;
    pub const PRIVACY_HIDE_TITLES: u32 = 291;
    pub const PRIVACY_REVEAL_ON_HOVER: u32 = 292;
    pub const PRIVACY_CHOICES_NOTE: u32 = 293;

    // Quick-hide (D35): Keep loose icons visible on Desktop, its hotkey, and
    // a space's Never hide switch on View.
    pub const KEEP_LOOSE_ICONS_VISIBLE: u32 = 294;
    pub const KEEP_LOOSE_ICONS_NOTE: u32 = 295;
    pub const HOTKEY_QUICK_HIDE: u32 = 296;
    pub const HOTKEY_QUICK_HIDE_NOTE: u32 = 297;
    pub const SPACE_QUICK_HIDE_HEADING: u32 = 298;
    pub const SPACE_NEVER_HIDE: u32 = 299;
    pub const SPACE_NEVER_HIDE_NOTE: u32 = 300;

    // Filtering (D33): Type to filter items on Desktop.
    pub const FILTER_HEADING: u32 = 301;
    pub const TYPE_TO_FILTER: u32 = 302;
    pub const TYPE_TO_FILTER_NOTE: u32 = 303;

    // The scroll bar card on Background.
    pub const SCROLL_BAR_HEADING: u32 = 304;
    pub const AUTO_HIDE_SCROLL_BAR: u32 = 305;
    pub const AUTO_HIDE_SCROLL_BAR_NOTE: u32 = 306;
    pub const SCROLL_BAR_WIDTH: u32 = 307;
    pub const SCROLL_BAR_SHAPE: u32 = 308;
    pub const SCROLL_BAR_SOURCE: u32 = 309;
    pub const SCROLL_BAR_COLOR: u32 = 310;
    pub const SCROLL_BAR_OPACITY: u32 = 311;

    // Chrome, title bar, frame, and control theme primitives.
    pub const TITLE_BAR_HEADING: u32 = 312;
    pub const TITLE_BAR_STYLE: u32 = 313;
    pub const TITLE_COLOR_SOURCE: u32 = 314;
    pub const TITLE_FILL_COLOR: u32 = 315;
    pub const TITLE_FILL_END: u32 = 316;
    pub const TITLE_TEXT_SOURCE: u32 = 317;
    pub const TITLE_TEXT_COLOR: u32 = 318;
    pub const TITLE_ALIGNMENT: u32 = 319;
    pub const TITLE_TEXT_EFFECT: u32 = 320;
    pub const TITLE_DIVIDER: u32 = 321;
    pub const TITLE_HEIGHT: u32 = 322;
    pub const FRAME_STYLE: u32 = 323;
    pub const CORNER_ROUNDING: u32 = 324;
    pub const SURFACE_SHEEN: u32 = 325;
    pub const CONTROL_STYLE: u32 = 326;
    pub const ITEM_HIGHLIGHT_RADIUS: u32 = 327;
    pub const SCROLL_BAR_STYLE: u32 = 328;
    pub const SCROLL_BAR_ARROWS: u32 = 329;
    pub const SCROLL_BAR_TRACK_COLOR: u32 = 330;
}
