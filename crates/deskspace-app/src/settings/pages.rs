//! The settings pages but the look's (`look_pages`): how the configuration
//! becomes the form's pages.

use deskspace_config::ICON_SETS;
use deskspace_core::UnavailableReason;
use deskspace_core::source::FolderView;

use super::fold_fields::{NEW_SPACE_FOLD_IDS, SPACE_FOLD_IDS, fold_fields};
use super::ids::field;
use super::tables::{
    ANIMATION_CARDS, AnimationCard, EDGES, EXTENSIONS_OPTIONS, HOTKEY_BINDINGS, HOTKEY_HINT,
    ICON_DOWNLOAD_OPTIONS, LENS_LIMITS, LENS_TITLES, LENS_WINDOWS, MODES, NEW_SPACE_ICON_OPTIONS,
    STARTUP_ORDERS, TAB_ORIENTATIONS, TAB_PAGINATE_OPTIONS, THUMBNAILS_OPTIONS, limit_label,
    values_with, window_label,
};
use super::view_fields::{LENSES_PAGE_IDS, NEW_SPACES_PAGE_IDS, VIEW_PAGE_IDS, view_fields};
use super::*;
use super::{index_of, labels};

/// The note after a button whose effect Cancel does not undo.
const RIGHT_AWAY: &str = "Takes effect right away.";

/// A lens's choice on its Folder page, and its default on New lenses.
const RESIZE_TO_FIT: &str = "Resize to fit when contents change";
const RESIZE_TO_FIT_NOTE: &str = "For the icon views. Off, a lens keeps its size and \
     scrolls. A lens you resize keeps its size until you choose Fit to contents.";
/// How "Show at most" picks: the first items in the lens's order.
const LENS_LIMIT_NOTE: &str = "A limit keeps the first items in the lens's order. For the \
     newest, sort by Date modified with the newest first.";

/// A lens's dropdown over numbers: `presets` plus the saved `current`, each
/// labelled by `label`.
fn lens_number_choice(
    id: u32,
    text: &str,
    presets: &[u32],
    current: u32,
    label: fn(u32) -> String,
) -> Field {
    let values = values_with(presets, current);
    let labels: Vec<String> = values.iter().map(|value| label(*value)).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let selected = values
        .iter()
        .position(|value| *value == current)
        .unwrap_or(0);
    Field::choice(id, text, &labels, selected)
}

pub(super) fn general_page(config: &Config) -> SettingsPage {
    SettingsPage {
        title: "General".into(),
        fields: vec![
            Field::heading(field::BEHAVIOR_HEADING, "Startup"),
            Field::toggle(
                field::START_WITH_WINDOWS,
                "Start DeskSpace when you sign in",
                config.window.start_with_windows,
            ),
            Field::toggle(
                field::START_HIDDEN,
                "Start with spaces hidden",
                config.window.start_hidden,
            ),
            Field::heading(field::LOOK_HEADING, "Settings and menus"),
            Field::choice(
                field::UI_MODE,
                "DeskSpace color mode",
                &labels(&MODES),
                index_of(&MODES, config.theme.ui_mode),
            ),
            Field::heading(field::SPACE_ICONS_HEADING, "Space icons"),
            Field::choice(
                field::ICON_DOWNLOADS,
                "Icon downloads",
                &labels(&ICON_DOWNLOAD_OPTIONS),
                index_of(&ICON_DOWNLOAD_OPTIONS, config.window.icon_downloads),
            )
            .enabled(deskspace_update::is_configured()),
            Field::note(field::ICON_DOWNLOADS_NOTE, icon_downloads_note()),
            Field::button(field::SUGGEST_ICONS, "", "Suggest icons")
                .enabled(config.window.icon_downloads != IconDownloads::Declined),
        ],
    }
}

pub(super) fn desktop_page(config: &Config) -> SettingsPage {
    let layout = &config.desktop.layout;
    SettingsPage {
        title: "Desktop".into(),
        fields: vec![
            Field::heading(field::DESKTOP_HEADING, "Desktop icons"),
            Field::toggle(
                field::TAKE_OVER_DESKTOP,
                "Take over the desktop (hide Explorer's icons)",
                config.window.take_over_desktop,
            ),
            Field::heading(field::SNAP_HEADING, "Moving and resizing spaces"),
            Field::slider(
                field::SNAP,
                "Grid size",
                (SNAP_RANGE.0, SNAP_RANGE.1),
                layout.snap.clamp(SNAP_RANGE.0, SNAP_RANGE.1),
            )
            .suffix(" px"),
            Field::toggle(
                field::FIT_TO_GRID,
                "Snap resized spaces to whole columns and rows",
                layout.fit_to_grid,
            ),
            Field::toggle(
                field::SNAP_TO_SPACES,
                "Snap spaces to align and match gaps",
                config.window.snap_to_spaces,
            ),
            Field::toggle(
                field::SHOW_MEASURING_GUIDES,
                "Show alignment and gap guides while moving or resizing",
                config.window.show_measuring_guides,
            ),
            Field::note(
                field::SNAP_TO_SPACES_NOTE,
                "Hold Alt while dragging or resizing to bypass snapping.",
            ),
            Field::heading(field::ZOOM_HEADING, "Zoom"),
            Field::toggle(
                field::ZOOM_SWITCHES_VIEWS,
                "Switch views when zooming past icon sizes",
                config.window.zoom_switches_views,
            ),
            Field::note(
                field::ZOOM_SWITCHES_VIEWS_NOTE,
                "Scrolling out past 16 px crosses into Small icons, List, Details, Tiles, \
                 and Content. Off, icon zoom stops at 16\u{2013}256 px.",
            ),
        ],
    }
}

/// Automatic installs need the automatic check, and an installed build that
/// can replace itself (a portable copy only notifies).
fn can_install_automatically(config: &Config) -> bool {
    config.window.check_for_updates
        && deskspace_update::is_configured()
        && deskspace_update::is_installed()
}

fn icon_downloads_note() -> &'static str {
    if deskspace_update::is_configured() {
        "Space icons come from an icon set downloaded once from DeskSpace's releases \
         on GitHub, and only after you agree. Nothing about you or your files is sent. \
         Never also turns off Suggest icons."
    } else {
        "This build cannot download space icons."
    }
}

fn updates_note() -> &'static str {
    if !deskspace_update::is_configured() {
        "This build cannot check for updates. Download new versions from the releases page."
    } else if !deskspace_update::is_installed() {
        "The automatic check contacts GitHub about once a day. This portable copy only \
         tells you about new versions; the installed version can update itself."
    } else {
        "The automatic check contacts GitHub about once a day. An automatic update \
         downloads in the background and installs after you have been away for 10 minutes."
    }
}

pub(super) fn new_spaces_page(config: &Config) -> SettingsPage {
    let window = &config.window;
    let size_slider = |id, label, value: i32| {
        Field::slider(
            id,
            label,
            (NEW_SPACE_SIZE_RANGE.0, NEW_SPACE_SIZE_RANGE.1),
            value.clamp(NEW_SPACE_SIZE_RANGE.0, NEW_SPACE_SIZE_RANGE.1),
        )
        .editable()
    };
    SettingsPage {
        title: "New spaces".into(),
        fields: vec![
            Field::heading(field::NEW_SPACES_HEADING, "Defaults for new spaces"),
            Field::note(
                field::NEW_SPACES_INTRO_NOTE,
                "Everything not set here follows All spaces.",
            ),
            Field::text(
                field::NEW_SPACE_TITLE,
                "Default title",
                &window.new_space_title,
            ),
            size_slider(
                field::NEW_SPACE_WIDTH,
                "Default width (px)",
                window.new_space_width,
            ),
            size_slider(
                field::NEW_SPACE_HEIGHT,
                "Default height (px)",
                window.new_space_height,
            ),
            Field::toggle(
                field::NEW_SPACE_LOCKED,
                "Start new spaces locked",
                window.new_space_locked,
            ),
            Field::note(
                field::NEW_SPACES_NOTE,
                "A locked space keeps its size and scrolls instead of growing.",
            ),
            Field::choice(
                field::NEW_SPACE_ICON,
                "Icon",
                &labels(&NEW_SPACE_ICON_OPTIONS),
                index_of(&NEW_SPACE_ICON_OPTIONS, window.new_space_icon),
            ),
        ]
        .into_iter()
        .chain(view_fields(
            &window.new_space_view,
            &NEW_SPACES_PAGE_IDS,
            false,
            false,
        ))
        .chain(fold_fields(window.new_space_fold, &NEW_SPACE_FOLD_IDS))
        .collect(),
    }
}

/// A space's View page: its view mode, status bar, extension choice,
/// sort rule, and Fit to contents. Built for every scope so the form keeps its shape,
/// but only a space lists it.
pub(super) fn view_page(space: Option<&Space>, include_status: bool) -> SettingsPage {
    let view = space.map_or_else(SpaceView::default, |space| space.view().clone());
    let mut fields = view_fields(
        &view,
        &VIEW_PAGE_IDS,
        space.is_some_and(Space::is_lens),
        include_status,
    );
    // The extension choice sits after the status bar, as in the View menu.
    let after_status = fields
        .iter()
        .position(|field| field.id == field::VIEW_STATUS_BAR)
        .map_or(fields.len(), |index| index + 1);
    fields.insert(
        after_status,
        Field::toggle(field::VIEW_COMPACT, "Compact view", view.compact),
    );
    fields.insert(
        after_status + 1,
        Field::choice(
            field::VIEW_EXTENSIONS,
            "File name extensions",
            &labels(&EXTENSIONS_OPTIONS),
            index_of(&EXTENSIONS_OPTIONS, view.extensions),
        ),
    );
    fields.insert(
        after_status + 2,
        Field::choice(
            field::VIEW_THUMBNAILS,
            "Thumbnails",
            &labels(&THUMBNAILS_OPTIONS),
            index_of(&THUMBNAILS_OPTIONS, view.thumbnails),
        ),
    );
    let after_keep_sorted = fields
        .iter()
        .position(|field| field.id == field::VIEW_KEEP_SORTED)
        .map_or(fields.len(), |index| index + 1);
    fields.insert(
        after_keep_sorted,
        Field::note(
            field::KEEP_SORTED_NOTE,
            if space.is_some_and(Space::is_lens) {
                "A lens always keeps its order."
            } else {
                "Keeps this order as items come and go."
            },
        ),
    );
    fields.extend(fold_fields(
        space.map_or_else(deskspace_core::fold::FoldSettings::default, Space::fold),
        &SPACE_FOLD_IDS,
    ));
    // Fitting is geometry, not a look, so it does not wait for the space to be
    // customized. It applies only where `Space::can_fit` says.
    fields.extend([
        Field::heading(field::VIEW_SIZE_HEADING, "Size"),
        Field::button(field::FIT_CONTENTS, "", "Fit to contents")
            .enabled(space.is_some_and(Space::can_fit)),
        Field::note(field::FIT_NOTE, RIGHT_AWAY),
    ]);
    SettingsPage {
        title: "View".into(),
        fields,
    }
}

/// The New lenses page: the defaults a new lens starts with.
pub(super) fn new_lenses_page(config: &Config) -> SettingsPage {
    let defaults = &config.window.new_lens;
    let mut fields = view_fields(&defaults.view, &LENSES_PAGE_IDS, true, false);
    fields.extend([
        Field::heading(field::LENSES_TITLE_HEADING, "Folder"),
        Field::toggle(
            field::LENSES_SHOW_HIDDEN,
            "Show hidden files",
            defaults.show_hidden,
        ),
        Field::toggle(
            field::LENSES_RESIZE_TO_FIT,
            RESIZE_TO_FIT,
            defaults.resize_to_fit,
        ),
        Field::note(field::LENSES_RESIZE_NOTE, RESIZE_TO_FIT_NOTE),
        Field::choice(
            field::LENSES_TITLE_MODE,
            "Title shows",
            &labels(&LENS_TITLES),
            index_of(&LENS_TITLES, defaults.title),
        ),
    ]);
    SettingsPage {
        title: "New lenses".into(),
        fields,
    }
}

pub(super) fn hotkeys_page(session: &Session) -> SettingsPage {
    let mut fields = vec![
        Field::heading(field::HOTKEYS_HEADING, "Hotkeys"),
        Field::note(field::HOTKEYS_NOTE, HOTKEY_HINT),
    ];
    for (slot, binding) in HOTKEY_BINDINGS.iter().enumerate() {
        fields.push(Field::text(
            binding.field,
            binding.label,
            &session.hotkey_texts[slot],
        ));
        fields.push(Field::note(
            binding.note,
            session.hotkey_errors[slot].as_deref().unwrap_or_default(),
        ));
    }
    SettingsPage {
        title: "Hotkeys".into(),
        fields,
    }
}

pub(super) fn about_page(config: &Config, config_path: &Path) -> SettingsPage {
    SettingsPage {
        title: "Updates & About".into(),
        fields: vec![
            Field::heading(field::UPDATES_HEADING, "Updates"),
            Field::toggle(
                field::CHECK_UPDATES,
                "Check for updates automatically",
                config.window.check_for_updates,
            )
            .enabled(deskspace_update::is_configured()),
            Field::toggle(
                field::INSTALL_UPDATES,
                "Install updates automatically",
                config.window.install_updates,
            )
            .enabled(can_install_automatically(config)),
            Field::note(field::CHECK_UPDATES_NOTE, updates_note()),
            Field::button(field::CHECK_UPDATES_NOW, "", "Check for updates now")
                .enabled(deskspace_update::is_configured()),
            Field::heading(
                field::ABOUT_HEADING,
                format!("DeskSpace {}", env!("CARGO_PKG_VERSION")),
            ),
            Field::note(
                field::ABOUT_SUMMARY,
                "A free and open-source desktop space organizer for Windows.",
            ),
            Field::note(
                field::ABOUT_LICENSE,
                "Copyright 2026 Timothy W. Brown. Licensed under the Apache License 2.0.",
            ),
            Field::note(field::ABOUT_ICONS, icons_note()),
            Field::read_only_text(
                field::CONFIG_PATH,
                "Configuration file",
                config_path.display().to_string(),
            ),
        ],
    }
}

/// One line per icon set: its label, author, and license. A single note
/// whatever the number of sets, so adding a set never adds a field id.
fn icons_note() -> String {
    ICON_SETS
        .iter()
        .map(|set| {
            format!(
                "Icons: {} by {}, {} License.",
                set.label, set.author, set.license
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The note atop the Animations page: what is grey while Windows' "Animation
/// effects" is on, or why everything is when it is off.
const ANIMATIONS_ON_NOTE: &str = "DeskSpace plays these while Windows' \u{201c}Animation \
     effects\u{201d} is on. An option the chosen effect does not use is grey.";
const ANIMATIONS_OFF_NOTE: &str = "Windows' \u{201c}Animation effects\u{201d} is off, so \
     DeskSpace does not animate. Turn it on in Windows to choose here.";

/// The Animations page: what Windows allows, then a card per kind (ROADMAP
/// D12) in `ANIMATION_CARDS` order. Each shows the options its kind offers,
/// greyed while the chosen effect does not use them, and every choice is
/// greyed while Windows' switch is off.
pub(super) fn animations_page(animations: &Animations, system_on: bool) -> SettingsPage {
    let note = if system_on {
        ANIMATIONS_ON_NOTE
    } else {
        ANIMATIONS_OFF_NOTE
    };
    let mut fields = vec![
        Field::note(field::ANIMATIONS_NOTE, note),
        // Buttons have a fixed width; the note above says what this opens.
        Field::button(
            field::ANIMATIONS_OPEN_WINDOWS,
            "",
            "Windows settings\u{2026}",
        ),
    ];
    for card in &ANIMATION_CARDS {
        fields.extend(animation_card(card, animations, system_on));
    }
    SettingsPage {
        title: "Animations".into(),
        fields,
    }
}

fn animation_card(card: &AnimationCard, animations: &Animations, system_on: bool) -> Vec<Field> {
    let spec = card.kind.spec();
    let settings = animations.get(card.kind);
    let resolved = animations.resolve(card.kind);
    let animates = system_on && resolved.effect != AnimationEffect::None;
    // A kind that follows another shows that kind's options, greyed: they are
    // edited on its card.
    let own = matches!(settings.effect, EffectChoice::Effect(_));
    let option_enabled = |option| animates && own && resolved.effect.uses(option);

    let choices = card.choices();
    let choice_labels: Vec<String> = choices
        .iter()
        .map(|choice| AnimationCard::choice_label(*choice))
        .collect();
    let choice_refs: Vec<&str> = choice_labels.iter().map(String::as_str).collect();
    let selected = choices
        .iter()
        .position(|choice| *choice == settings.effect)
        .unwrap_or(0);

    let mut fields = vec![
        Field::heading(card.heading_id, card.heading),
        Field::choice(card.effect, "Effect", &choice_refs, selected).enabled(system_on),
        Field::slider(
            card.duration,
            "Duration (ms)",
            (DURATION_MS_RANGE.0.into(), DURATION_MS_RANGE.1.into()),
            settings.duration_ms.into(),
        )
        .editable()
        .enabled(animates),
    ];
    if spec.options.contains(&EffectOption::Detail) {
        fields.push(
            Field::slider(
                card.detail,
                "Detail",
                (DETAIL_RANGE.0.into(), DETAIL_RANGE.1.into()),
                resolved.detail.into(),
            )
            .suffix("")
            .marks(vec![
                SliderMark::new(DETAIL_RANGE.0.into(), "Fine"),
                SliderMark::new(DETAIL_RANGE.1.into(), "Coarse"),
            ])
            .enabled(option_enabled(EffectOption::Detail)),
        );
    }
    if spec.options.contains(&EffectOption::Direction) {
        fields.push(
            Field::choice(
                card.direction,
                "Direction",
                &labels(&EDGES),
                index_of(&EDGES, resolved.direction),
            )
            .enabled(option_enabled(EffectOption::Direction)),
        );
    }
    if spec.startup {
        fields.push(
            Field::choice(
                field::ANIM_STARTUP_ORDER,
                "At startup",
                &labels(&STARTUP_ORDERS),
                index_of(&STARTUP_ORDERS, animations.startup),
            )
            .enabled(animates),
        );
        fields.push(
            Field::slider(
                field::ANIM_STAGGER,
                "Delay between spaces (ms)",
                (STAGGER_MS_RANGE.0.into(), STAGGER_MS_RANGE.1.into()),
                animations.stagger_ms.into(),
            )
            .editable()
            .enabled(animates && animations.startup == StartupOrder::OneAfterAnother),
        );
    }
    fields
}

/// The separator between a filter field's patterns, as typed and as shown.
const PATTERN_SEPARATOR: char = ';';

/// A filter field's text as patterns: split at `;`, each trimmed, empty ones
/// dropped. The lens caps the list further (`FolderView::clamped`).
pub(crate) fn parse_patterns(text: &str) -> Vec<String> {
    text.split(PATTERN_SEPARATOR)
        .map(str::trim)
        .filter(|pattern| !pattern.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Patterns as a filter field shows them: `*.pdf; *.docx`.
pub(crate) fn format_patterns(patterns: &[String]) -> String {
    patterns.join(&format!("{PATTERN_SEPARATOR} "))
}

/// A lens's Folder page: its folder, the buttons that act on it, the
/// hidden-files toggle, and its filters. Built for every scope so the form
/// keeps its shape; only a lens lists it.
pub(super) fn folder_page(
    space: Option<&Space>,
    unavailable: Option<UnavailableReason>,
    is_onedrive: bool,
    session: &Session,
) -> SettingsPage {
    let view = space.and_then(Space::folder_view);
    // A filter shows the text as typed while the window is open, so the form
    // never rewrites it mid-edit; otherwise the lens's own list.
    let filter_text = |id: u32, patterns: fn(&FolderView) -> &[String]| {
        space
            .and_then(|space| session.filter_texts.get(&(space.id, id)))
            .cloned()
            .or_else(|| view.map(|view| format_patterns(patterns(view))))
            .unwrap_or_default()
    };
    let path = view.map_or_else(String::new, |view| view.path.display().to_string());
    let unavailable_note = view
        .and(unavailable)
        .map(UnavailableReason::message)
        .unwrap_or("");
    let title = view.map_or(LensTitle::Custom, |view| view.title);
    let custom_text = space.map_or("", |space| space.title());
    SettingsPage {
        title: "Folder".into(),
        fields: vec![
            Field::heading(field::LENS_HEADING, "Folder"),
            Field::read_only_text(field::LENS_PATH, "Location", path),
            Field::note(field::LENS_UNAVAILABLE_NOTE, unavailable_note),
            Field::button(field::LENS_OPEN, "", "Open folder"),
            Field::button(field::LENS_CHANGE, "", "Change folder\u{2026}"),
            Field::note(field::LENS_CHANGE_NOTE, RIGHT_AWAY),
            Field::heading(field::LENS_TITLE_HEADING, "Title"),
            Field::choice(
                field::LENS_TITLE_MODE,
                "Title shows",
                &labels(&LENS_TITLES),
                index_of(&LENS_TITLES, title),
            ),
            Field::text(field::LENS_TITLE_TEXT, "Custom title", custom_text)
                .enabled(title == LensTitle::Custom),
            Field::heading(field::LENS_CONTENTS_HEADING, "Contents"),
            Field::toggle(
                field::LENS_SHOW_HIDDEN,
                "Show hidden files",
                view.is_some_and(|view| view.show_hidden),
            ),
            Field::toggle(
                field::LENS_SHOW_SYNC_STATUS,
                "Show sync status",
                is_onedrive && view.is_some_and(|view| view.show_sync_status),
            )
            .enabled(is_onedrive),
            Field::toggle(
                field::LENS_RESIZE_TO_FIT,
                RESIZE_TO_FIT,
                view.is_some_and(|view| view.resize_to_fit),
            ),
            Field::note(field::LENS_RESIZE_NOTE, RESIZE_TO_FIT_NOTE),
            Field::heading(field::LENS_FILTER_HEADING, "Filter"),
            Field::text(
                field::LENS_SHOW_ONLY,
                "Show only",
                filter_text(field::LENS_SHOW_ONLY, |view| &view.include),
            ),
            Field::text(
                field::LENS_HIDE,
                "Hide",
                filter_text(field::LENS_HIDE, |view| &view.exclude),
            ),
            lens_number_choice(
                field::LENS_MODIFIED,
                "Modified",
                &LENS_WINDOWS,
                view.map_or(0, |view| view.modified_within_days),
                window_label,
            ),
            lens_number_choice(
                field::LENS_LIMIT,
                "Show at most",
                &LENS_LIMITS,
                view.map_or(0, |view| view.limit),
                limit_label,
            ),
            Field::note(field::LENS_LIMIT_NOTE, LENS_LIMIT_NOTE),
        ],
    }
}

/// A space's Items page: a preview of the space whose items can be
/// deleted (the X on each) and added to (the + tile; F-53).
pub(super) fn items_page(preview: SpacePreview) -> SettingsPage {
    SettingsPage {
        title: "Items".into(),
        fields: vec![
            Field::note(
                field::SHORTCUTS_NOTE,
                "Click \u{2715} to delete an item: a file in the space goes to the Recycle \
                 Bin, and an item shown in place is only removed from the space. Click + to \
                 add a shortcut to an installed app or to anything else. Both take effect \
                 right away.",
            ),
            Field::space_preview(field::SPACE_PREVIEW, preview),
        ],
    }
}

/// A space's Tabs page: enable per-space pagination, tab strip edge, and strip
/// thickness.
pub(super) fn tabs_page(space: Option<&Space>) -> SettingsPage {
    let defaults = TabSettings::default();
    let tabs = space.map_or(&defaults, Space::tabs);
    SettingsPage {
        title: "Tabs".into(),
        fields: vec![
            Field::heading(field::TABS_HEADING, "Tabs"),
            Field::toggle(field::TABS_ENABLED, "Show tabs", tabs.enabled),
            Field::choice(
                field::TABS_ORIENTATION,
                "Tab strip position",
                &labels(&TAB_ORIENTATIONS),
                index_of(&TAB_ORIENTATIONS, tabs.orientation),
            )
            .enabled(tabs.enabled),
            Field::slider(
                field::TABS_SIZE,
                "Tab strip size",
                (TAB_SIZE_RANGE.0.into(), TAB_SIZE_RANGE.1.into()),
                tabs.size.into(),
            )
            .suffix(" px")
            .enabled(tabs.enabled),
            Field::choice(
                field::TABS_PAGINATE,
                "Split pages",
                &labels(&TAB_PAGINATE_OPTIONS),
                index_of(&TAB_PAGINATE_OPTIONS, tabs.paginate),
            )
            .enabled(tabs.enabled),
            Field::note(
                field::TABS_NOTE,
                "Fit to space splits items across pages to fit without scrolling. By group \
                 puts each group on its own tab (falling back to Fit to space when not grouped).",
            ),
        ],
    }
}
