//! Application pages, shared space behavior and creation defaults.

use plinth_config::ICON_SETS;

use super::ids::field;
use super::pages::{RESIZE_TO_FIT, RESIZE_TO_FIT_NOTE};
use super::setting::{Control, Env, Setting};
use super::tables::{
    ANIMATION_CARDS, AnimationCard, HOTKEY_BINDINGS, HOTKEY_HINT, ICON_DOWNLOAD_OPTIONS,
    LENS_TITLES, MODES, NEW_SPACE_ICON_OPTIONS, STARTUP_ORDERS,
};
use super::view_fields::{new_lens_view_fields, new_space_view_fields};
use super::*;
use super::{index_of, labels};

pub(super) fn general_page(config: &Config, env: &Env) -> SettingsPage {
    SettingsPage {
        title: "General".into(),
        fields: vec![
            Field::heading(field::BEHAVIOR_HEADING, "Startup"),
            START_WITH_WINDOWS.field(config, env),
            START_HIDDEN.field(config, env),
            Field::heading(field::LOOK_HEADING, "Settings and menus"),
            UI_MODE.field(config, env),
        ],
    }
}

pub(super) fn space_icons_page(config: &Config, env: &Env) -> SettingsPage {
    SettingsPage {
        title: "Space icons".into(),
        fields: vec![
            Field::heading(field::SPACE_ICONS_HEADING, "Space icons"),
            ICON_DOWNLOADS.field(config, env),
            Field::note(field::ICON_DOWNLOADS_NOTE, icon_downloads_note()),
            Field::button(field::SUGGEST_ICONS, "", "Suggest icons")
                .enabled(config.window.icon_downloads != IconDownloads::Declined),
        ],
    }
}

pub(super) fn privacy_page(config: &Config, global_privacy: bool, env: &Env) -> SettingsPage {
    SettingsPage {
        title: "Privacy".into(),
        fields: vec![
            Field::heading(field::GLOBAL_PRIVACY_HEADING, "Privacy"),
            Field::toggle(
                field::GLOBAL_PRIVACY,
                "Privacy mode for all spaces",
                global_privacy,
            ),
            Field::note(
                field::GLOBAL_PRIVACY_NOTE,
                "Takes effect right away, and lasts until Plinth closes.",
            ),
            PRIVACY_BLUR_ICONS.field(config, env),
            PRIVACY_HIDE_NAMES.field(config, env),
            PRIVACY_HIDE_TITLES.field(config, env),
            PRIVACY_REVEAL_ON_HOVER.field(config, env),
            Field::note(
                field::PRIVACY_CHOICES_NOTE,
                "What Privacy mode hides in a space, whether its own Privacy mode or \
                 the one for all spaces is on. Renaming or using the keyboard in a \
                 space always shows it.",
            ),
        ],
    }
}

pub(super) fn backup_page() -> SettingsPage {
    SettingsPage {
        title: "Backup & reset".into(),
        fields: vec![
            Field::heading(field::BACKUP_HEADING, "Backup and reset"),
            Field::button(field::EXPORT_SETTINGS, "", "Export settings\u{2026}"),
            Field::button(field::IMPORT_SETTINGS, "", "Import settings\u{2026}"),
            Field::button(field::RESET_SETTINGS, "", "Reset to defaults"),
            Field::note(
                field::BACKUP_NOTE,
                "A settings file holds Plinth's settings, not your spaces or their \
                 items. An import or reset shows at once; Apply keeps it and Cancel \
                 undoes it.",
            ),
        ],
    }
}

pub(super) fn desktop_page(config: &Config, env: &Env) -> SettingsPage {
    SettingsPage {
        title: "Desktop integration".into(),
        fields: vec![
            Field::heading(field::DESKTOP_HEADING, "Desktop icons"),
            TAKE_OVER_DESKTOP.field(config, env),
            KEEP_LOOSE_ICONS_VISIBLE.field(config, env),
            Field::note(
                field::KEEP_LOOSE_ICONS_NOTE,
                "When on, Quick-hide hides only spaces and leaves your loose desktop icons visible.",
            ),
        ],
    }
}

pub(super) fn moving_page(config: &Config, env: &Env) -> SettingsPage {
    SettingsPage {
        title: "Moving & resizing".into(),
        fields: vec![
            Field::heading(field::SNAP_HEADING, "Moving and resizing spaces"),
            SNAP.field(config, env),
            FIT_TO_GRID.field(config, env),
            SNAP_TO_SPACES.field(config, env),
            SHOW_MEASURING_GUIDES.field(config, env),
            Field::note(
                field::SNAP_TO_SPACES_NOTE,
                "Hold Alt while dragging or resizing to bypass snapping.",
            ),
        ],
    }
}

pub(super) fn zoom_page(config: &Config, env: &Env) -> SettingsPage {
    SettingsPage {
        title: "Zoom & filtering".into(),
        fields: vec![
            Field::heading(field::ZOOM_HEADING, "Zoom"),
            ZOOM_SWITCHES_VIEWS.field(config, env),
            Field::note(
                field::ZOOM_SWITCHES_VIEWS_NOTE,
                "Scrolling out past 16 px crosses into Small icons, List, Details, Tiles, \
                 and Content. Off, icon zoom stops at 16\u{2013}256 px.",
            ),
            Field::heading(field::FILTER_HEADING, "Filtering"),
            TYPE_TO_FILTER.field(config, env),
            Field::note(field::TYPE_TO_FILTER_NOTE, TYPE_TO_FILTER_NOTE),
        ],
    }
}

/// Automatic installs need the automatic check, and an installed build that
/// can replace itself (a portable copy only notifies).
fn can_install_automatically(config: &Config) -> bool {
    config.window.check_for_updates
        && plinth_update::is_configured()
        && plinth_update::is_installed()
}

fn icon_downloads_note() -> &'static str {
    if plinth_update::is_configured() {
        "Space icons come from an icon set downloaded once from Plinth's releases \
         on GitHub, and only after you agree. Nothing about you or your files is sent. \
         Never also turns off Suggest icons."
    } else {
        "This build cannot download space icons."
    }
}

fn updates_note() -> &'static str {
    if !plinth_update::is_configured() {
        "This build cannot check for updates. Download new versions from the releases page."
    } else if !plinth_update::is_installed() {
        "The automatic check contacts GitHub about once a day. This portable copy only \
         tells you about new versions; the installed version can update itself. \
         Pre-releases try new features first and may have bugs."
    } else {
        "The automatic check contacts GitHub about once a day. An automatic update \
         downloads in the background and installs after you have been away for 10 minutes. \
         Pre-releases try new features first and may have bugs."
    }
}

pub(super) fn new_spaces_page(config: &Config, env: &Env) -> SettingsPage {
    let window = &config.window;
    SettingsPage {
        title: "New spaces".into(),
        fields: vec![
            Field::heading(field::NEW_SPACES_HEADING, "Defaults for new spaces"),
            Field::note(
                field::NEW_SPACES_INTRO_NOTE,
                "Everything not set here follows All spaces.",
            ),
            NEW_SPACE_TITLE.field(config, env),
            NEW_SPACE_WIDTH.field(config, env),
            NEW_SPACE_HEIGHT.field(config, env),
            NEW_SPACE_LOCKED.field(config, env),
            Field::note(
                field::NEW_SPACES_NOTE,
                "A locked space keeps its size and scrolls instead of growing.",
            ),
            NEW_SPACE_ICON.field(config, env),
        ]
        .into_iter()
        .chain(new_space_view_fields(&window.new_space_view, env))
        .collect(),
    }
}

/// The New lenses page: the defaults a new lens starts with.
pub(super) fn new_lenses_page(config: &Config, env: &Env) -> SettingsPage {
    let mut fields = new_lens_view_fields(&config.window.new_lens.view, env);
    fields.extend([
        Field::heading(field::LENSES_TITLE_HEADING, "Folder"),
        LENSES_SHOW_HIDDEN.field(config, env),
        LENSES_RESIZE_TO_FIT.field(config, env),
        Field::note(field::LENSES_RESIZE_NOTE, RESIZE_TO_FIT_NOTE),
        LENSES_TITLE_MODE.field(config, env),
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

pub(super) fn about_page(config: &Config, config_path: &Path, env: &Env) -> SettingsPage {
    SettingsPage {
        title: "Updates & About".into(),
        fields: vec![
            Field::heading(field::UPDATES_HEADING, "Updates"),
            CHECK_UPDATES.field(config, env),
            INSTALL_UPDATES.field(config, env),
            PRERELEASE_UPDATES.field(config, env),
            Field::note(field::CHECK_UPDATES_NOTE, updates_note()),
            Field::button(field::CHECK_UPDATES_NOW, "", "Check for updates now")
                .enabled(plinth_update::is_configured()),
            Field::heading(
                field::ABOUT_HEADING,
                format!("Plinth {}", env!("CARGO_PKG_VERSION")),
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
const ANIMATIONS_ON_NOTE: &str = "Plinth plays these while Windows' \u{201c}Animation \
     effects\u{201d} is on. An option the chosen effect does not use is grey.";
const ANIMATIONS_OFF_NOTE: &str = "Windows' \u{201c}Animation effects\u{201d} is off, so \
     Plinth does not animate. Turn it on in Windows to choose here.";

/// The Animations page: what Windows allows, then a card per kind (ROADMAP
/// D12) in `ANIMATION_CARDS` order. Each shows the options its kind offers,
/// greyed while the chosen effect does not use them, and every choice is
/// greyed while Windows' switch is off.
pub(super) fn animations_page(animations: &Animations, env: &Env) -> SettingsPage {
    let note = if env.system_animations {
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
        fields.extend(animation_card(card, animations, env));
    }
    SettingsPage {
        title: "Animations".into(),
        fields,
    }
}

fn animation_card(card: &AnimationCard, animations: &Animations, env: &Env) -> Vec<Field> {
    let system_on = env.system_animations;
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
        fields.extend(
            ANIMATION_SETTINGS
                .iter()
                .map(|row| row.field(animations, env)),
        );
    }
    fields
}

/// The Startup card's rows after its own options: the order spaces appear
/// in and the delay between them. `apply_animation_edit` applies them, for
/// the settings window and the debug window both.
pub(super) const ANIMATION_SETTINGS: &[Setting<Animations>] = &[STARTUP_ORDER, STAGGER];

/// Whether the startup animation plays: Windows animates, and its effect,
/// its own or the one it follows, is not None.
fn startup_animates(animations: &Animations, env: &Env) -> bool {
    env.system_animations && animations.resolve(Kind::Startup).effect != AnimationEffect::None
}

const STARTUP_ORDER: Setting<Animations> = Setting {
    id: field::ANIM_STARTUP_ORDER,
    label: "At startup",
    effect: FieldEffect::Pending,
    enabled: startup_animates,
    control: Control::Choice {
        options: || labels(&STARTUP_ORDERS),
        get: |animations, _| index_of(&STARTUP_ORDERS, animations.startup),
        set: |animations, index, _| animations.startup = STARTUP_ORDERS[index].0,
    },
};

/// Only spaces that appear one after another have a delay between them.
const STAGGER: Setting<Animations> = Setting {
    id: field::ANIM_STAGGER,
    label: "Delay between spaces (ms)",
    effect: FieldEffect::Pending,
    enabled: |animations, env| {
        startup_animates(animations, env) && animations.startup == StartupOrder::OneAfterAnother
    },
    control: Control::Range {
        range: (STAGGER_MS_RANGE.0 as i32, STAGGER_MS_RANGE.1 as i32),
        get: |animations, _| animations.stagger_ms.into(),
        set: |animations, value, _| animations.stagger_ms = value as u16,
        suffix: "%",
        editable: true,
        marks: &[],
    },
};

/// The fields of Plinth's pages and the new-space defaults that are rows,
/// which `apply_field` applies. Most wait for Apply.
pub(super) const CONFIG_SETTINGS: &[Setting<Config>] = &[
    START_WITH_WINDOWS,
    START_HIDDEN,
    UI_MODE,
    ICON_DOWNLOADS,
    TAKE_OVER_DESKTOP,
    KEEP_LOOSE_ICONS_VISIBLE,
    SNAP,
    FIT_TO_GRID,
    SNAP_TO_SPACES,
    SHOW_MEASURING_GUIDES,
    ZOOM_SWITCHES_VIEWS,
    TYPE_TO_FILTER,
    NEW_SPACE_TITLE,
    NEW_SPACE_WIDTH,
    NEW_SPACE_HEIGHT,
    NEW_SPACE_LOCKED,
    NEW_SPACE_ICON,
    LENSES_SHOW_HIDDEN,
    LENSES_RESIZE_TO_FIT,
    LENSES_TITLE_MODE,
    CHECK_UPDATES,
    INSTALL_UPDATES,
    PRERELEASE_UPDATES,
    PRIVACY_BLUR_ICONS,
    PRIVACY_HIDE_NAMES,
    PRIVACY_HIDE_TITLES,
    PRIVACY_REVEAL_ON_HOVER,
];

/// What Privacy mode hides (D34): every masked space shows the change at
/// once, and Cancel puts it back.
const PRIVACY_BLUR_ICONS: Setting<Config> = Setting {
    id: field::PRIVACY_BLUR_ICONS,
    label: "Blur icons",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.privacy.blur_icons,
        set: |config, on, _| config.window.privacy.blur_icons = on,
    },
};

const PRIVACY_HIDE_NAMES: Setting<Config> = Setting {
    id: field::PRIVACY_HIDE_NAMES,
    label: "Hide item names and details",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.privacy.hide_names,
        set: |config, on, _| config.window.privacy.hide_names = on,
    },
};

const PRIVACY_HIDE_TITLES: Setting<Config> = Setting {
    id: field::PRIVACY_HIDE_TITLES,
    label: "Hide titles and tabs",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.privacy.hide_titles,
        set: |config, on, _| config.window.privacy.hide_titles = on,
    },
};

const PRIVACY_REVEAL_ON_HOVER: Setting<Config> = Setting {
    id: field::PRIVACY_REVEAL_ON_HOVER,
    label: "Show a space when you point at it",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.privacy.reveal_on_hover,
        set: |config, on, _| config.window.privacy.reveal_on_hover = on,
    },
};

pub(super) const START_WITH_WINDOWS: Setting<Config> = Setting {
    id: field::START_WITH_WINDOWS,
    label: "Start Plinth when you sign in",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.start_with_windows,
        set: |config, on, _| config.window.start_with_windows = on,
    },
};

const START_HIDDEN: Setting<Config> = Setting {
    id: field::START_HIDDEN,
    label: "Start with spaces hidden",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.start_hidden,
        set: |config, on, _| config.window.start_hidden = on,
    },
};

/// Plinth's own windows restyle at once, so this one shows live.
const UI_MODE: Setting<Config> = Setting {
    id: field::UI_MODE,
    label: "Plinth color mode",
    effect: FieldEffect::Appearance,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&MODES),
        get: |config, _| index_of(&MODES, config.theme.ui_mode),
        set: |config, index, _| config.theme.ui_mode = MODES[index].0,
    },
};

/// A build that cannot download has nothing to choose.
const ICON_DOWNLOADS: Setting<Config> = Setting {
    id: field::ICON_DOWNLOADS,
    label: "Icon downloads",
    effect: FieldEffect::Pending,
    enabled: |_, _| plinth_update::is_configured(),
    control: Control::Choice {
        options: || labels(&ICON_DOWNLOAD_OPTIONS),
        get: |config, _| index_of(&ICON_DOWNLOAD_OPTIONS, config.window.icon_downloads),
        set: |config, index, _| config.window.icon_downloads = ICON_DOWNLOAD_OPTIONS[index].0,
    },
};

pub(super) const TAKE_OVER_DESKTOP: Setting<Config> = Setting {
    id: field::TAKE_OVER_DESKTOP,
    label: "Take over the desktop (hide Explorer's icons)",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.take_over_desktop,
        set: |config, on, _| config.window.take_over_desktop = on,
    },
};

const KEEP_LOOSE_ICONS_VISIBLE: Setting<Config> = Setting {
    id: field::KEEP_LOOSE_ICONS_VISIBLE,
    label: "Keep loose icons visible",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.keep_loose_icons_visible,
        set: |config, on, _| config.window.keep_loose_icons_visible = on,
    },
};

const SNAP: Setting<Config> = Setting {
    id: field::SNAP,
    label: "Grid size",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Range {
        range: SNAP_RANGE,
        get: |config, _| config.desktop.layout.snap,
        set: |config, value, _| config.desktop.layout.snap = value,
        suffix: " px",
        editable: false,
        marks: &[],
    },
};

const FIT_TO_GRID: Setting<Config> = Setting {
    id: field::FIT_TO_GRID,
    label: "Snap resized spaces to whole columns and rows",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.desktop.layout.fit_to_grid,
        set: |config, on, _| config.desktop.layout.fit_to_grid = on,
    },
};

const SNAP_TO_SPACES: Setting<Config> = Setting {
    id: field::SNAP_TO_SPACES,
    label: "Snap spaces to align and match gaps",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.snap_to_spaces,
        set: |config, on, _| config.window.snap_to_spaces = on,
    },
};

const SHOW_MEASURING_GUIDES: Setting<Config> = Setting {
    id: field::SHOW_MEASURING_GUIDES,
    label: "Show alignment and gap guides while moving or resizing",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.show_measuring_guides,
        set: |config, on, _| config.window.show_measuring_guides = on,
    },
};

const ZOOM_SWITCHES_VIEWS: Setting<Config> = Setting {
    id: field::ZOOM_SWITCHES_VIEWS,
    label: "Switch views when zooming past icon sizes",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.zoom_switches_views,
        set: |config, on, _| config.window.zoom_switches_views = on,
    },
};

const TYPE_TO_FILTER_NOTE: &str = "Applies to spaces and lenses. Off, typing jumps to the \
     matching item as in Explorer. Ctrl+F always opens the filter bar.";

const TYPE_TO_FILTER: Setting<Config> = Setting {
    id: field::TYPE_TO_FILTER,
    label: "Type to filter items",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.type_to_filter,
        set: |config, on, _| config.window.type_to_filter = on,
    },
};

const NEW_SPACE_TITLE: Setting<Config> = Setting {
    id: field::NEW_SPACE_TITLE,
    label: "Default title",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Text {
        get: |config, _| &config.window.new_space_title,
        set: |config, text, _| config.window.new_space_title = text,
    },
};

const NEW_SPACE_WIDTH: Setting<Config> = Setting {
    id: field::NEW_SPACE_WIDTH,
    label: "Default width (px)",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Range {
        range: NEW_SPACE_SIZE_RANGE,
        get: |config, _| config.window.new_space_width,
        set: |config, value, _| config.window.new_space_width = value,
        suffix: "%",
        editable: true,
        marks: &[],
    },
};

const NEW_SPACE_HEIGHT: Setting<Config> = Setting {
    id: field::NEW_SPACE_HEIGHT,
    label: "Default height (px)",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Range {
        range: NEW_SPACE_SIZE_RANGE,
        get: |config, _| config.window.new_space_height,
        set: |config, value, _| config.window.new_space_height = value,
        suffix: "%",
        editable: true,
        marks: &[],
    },
};

const NEW_SPACE_LOCKED: Setting<Config> = Setting {
    id: field::NEW_SPACE_LOCKED,
    label: "Start new spaces locked",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.new_space_locked,
        set: |config, on, _| config.window.new_space_locked = on,
    },
};

const NEW_SPACE_ICON: Setting<Config> = Setting {
    id: field::NEW_SPACE_ICON,
    label: "Icon",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&NEW_SPACE_ICON_OPTIONS),
        get: |config, _| index_of(&NEW_SPACE_ICON_OPTIONS, config.window.new_space_icon),
        set: |config, index, _| config.window.new_space_icon = NEW_SPACE_ICON_OPTIONS[index].0,
    },
};

const LENSES_SHOW_HIDDEN: Setting<Config> = Setting {
    id: field::LENSES_SHOW_HIDDEN,
    label: "Show hidden files",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.new_lens.show_hidden,
        set: |config, on, _| config.window.new_lens.show_hidden = on,
    },
};

const LENSES_RESIZE_TO_FIT: Setting<Config> = Setting {
    id: field::LENSES_RESIZE_TO_FIT,
    label: RESIZE_TO_FIT,
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Toggle {
        get: |config, _| config.window.new_lens.resize_to_fit,
        set: |config, on, _| config.window.new_lens.resize_to_fit = on,
    },
};

const LENSES_TITLE_MODE: Setting<Config> = Setting {
    id: field::LENSES_TITLE_MODE,
    label: "Title shows",
    effect: FieldEffect::Pending,
    enabled: |_, _| true,
    control: Control::Choice {
        options: || labels(&LENS_TITLES),
        get: |config, _| index_of(&LENS_TITLES, config.window.new_lens.title),
        set: |config, index, _| config.window.new_lens.title = LENS_TITLES[index].0,
    },
};

/// A build that cannot check has nothing to turn on.
const CHECK_UPDATES: Setting<Config> = Setting {
    id: field::CHECK_UPDATES,
    label: "Check for updates automatically",
    effect: FieldEffect::Pending,
    enabled: |_, _| plinth_update::is_configured(),
    control: Control::Toggle {
        get: |config, _| config.window.check_for_updates,
        set: |config, on, _| config.window.check_for_updates = on,
    },
};

/// Only an installed copy that checks can install by itself.
const INSTALL_UPDATES: Setting<Config> = Setting {
    id: field::INSTALL_UPDATES,
    label: "Install updates automatically",
    effect: FieldEffect::Pending,
    enabled: |config, _| can_install_automatically(config),
    control: Control::Toggle {
        get: |config, _| config.window.install_updates,
        set: |config, on, _| config.window.install_updates = on,
    },
};

/// Every check reads the channel, the manual one too, so it needs only a
/// build that can check.
const PRERELEASE_UPDATES: Setting<Config> = Setting {
    id: field::PRERELEASE_UPDATES,
    label: "Get pre-release updates",
    effect: FieldEffect::Pending,
    enabled: |_, _| plinth_update::is_configured(),
    control: Control::Toggle {
        get: |config, _| config.window.prerelease_updates,
        set: |config, on, _| config.window.prerelease_updates = on,
    },
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::setting;

    #[test]
    fn every_config_row_shows_back_what_it_applied() {
        setting::check_rows_show_back_what_they_apply(
            CONFIG_SETTINGS,
            Config::new,
            &Env::default(),
        );
    }

    #[test]
    fn every_animation_row_shows_back_what_it_applied() {
        setting::check_rows_show_back_what_they_apply(
            ANIMATION_SETTINGS,
            Animations::default,
            &Env::default(),
        );
    }

    #[test]
    fn the_startup_rows_grey_while_windows_does_not_animate() {
        let animations = Animations {
            startup: StartupOrder::OneAfterAnother,
            ..Animations::default()
        };
        let on = Env {
            system_animations: true,
            ..Env::default()
        };
        for row in ANIMATION_SETTINGS {
            assert!(row.field(&animations, &on).enabled, "{}", row.label);
            assert!(
                !row.field(&animations, &Env::default()).enabled,
                "{}",
                row.label
            );
        }
    }

    #[test]
    fn the_config_rows_are_on_plinth_s_pages_and_the_new_space_defaults() {
        let config = Config::new();
        let env = Env::default();
        let pages = [
            general_page(&config, &env),
            privacy_page(&config, false, &env),
            space_icons_page(&config, &env),
            moving_page(&config, &env),
            zoom_page(&config, &env),
            desktop_page(&config, &env),
            new_spaces_page(&config, &env),
            new_lenses_page(&config, &env),
            about_page(&config, Path::new(""), &env),
        ];
        for row in CONFIG_SETTINGS {
            let shown = pages
                .iter()
                .flat_map(|page| &page.fields)
                .filter(|field| field.id == row.id)
                .count();
            assert_eq!(shown, 1, "{} is on one page", row.label);
        }
    }
}
