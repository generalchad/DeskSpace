//! What a drop on a space or a lens's folder does: the drag's kind, the plan
//! its keys and the source's allowed effects pick, the effect reported back,
//! and the right-drag menu's choices. `drop_target.rs` does the OLE side.

use std::path::PathBuf;

use deskspace_core::is_shortcut_file;
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE, MK_ALT,
};
use windows::Win32::System::SystemServices::{MK_SHIFT, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{DROPIMAGE_INVALID, DROPIMAGE_NOIMAGE, DROPIMAGETYPE};

use crate::input::DropAction;
use crate::render::DropInto;
use crate::ui::MenuEntry;

/// The Alt key in a drag's key state. OLE defines `MK_ALT` for drag and drop
/// only, so the `windows` crate has it as a plain `u32`, not as one of the
/// `MODIFIERKEYS_FLAGS`.
/// https://learn.microsoft.com/en-us/windows/win32/api/oleidl/nf-oleidl-idroptarget-dragenter
const ALT_KEY: MODIFIERKEYS_FLAGS = MODIFIERKEYS_FLAGS(MK_ALT);

/// What the drag currently over the window carries, remembered from
/// `DragEnter` because `DragOver` gets no data object. What a drop does with
/// it is `drop_plan`'s decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DragKind {
    /// Nothing a space accepts.
    None,
    /// A `CF_HDROP` list of real filesystem paths, at least one of them not
    /// a shortcut file.
    Files,
    /// A `CF_HDROP` list of shortcut files (`.lnk`, `.url`) only, which a
    /// normal space moves into its store rather than linking to (ROADMAP D3).
    ShortcutFiles,
    /// Shell items without a usable file list: a Start-menu app, a taskbar
    /// app, a packaged app.
    ShellItems,
}

impl DragKind {
    /// Whether the drag carries a list of real files, which a right drop
    /// asks about with a menu.
    pub(super) fn carries_files(self) -> bool {
        matches!(self, Self::Files | Self::ShortcutFiles)
    }
}

/// What a drop onto a space does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DropPlan {
    /// The space refuses the drag.
    None,
    /// The files go where the action says: a lens's folder moves or copies
    /// them, and a normal space moves shortcut files into its store and
    /// makes a shortcut to the rest (ROADMAP D3).
    Files(DropAction),
    /// The space gets a shortcut to each dragged item; nothing is moved.
    Shortcuts,
}

const MOVE: DropPlan = DropPlan::Files(DropAction::Move);
const COPY: DropPlan = DropPlan::Files(DropAction::Copy);
const KEEP: DropPlan = DropPlan::Files(DropAction::KeepInPlace);

/// What a drop of `kind` does, and the effect reported to the source, given
/// the held `keys` and the effects the source `allowed`: the first plan the
/// drop asks for whose effect the source allows (`plan_effect`). As in
/// Explorer, a `LINK` drop always makes shortcuts: a file list links when Alt
/// is held (Explorer's create-shortcut modifier; its Ctrl+Shift is not used,
/// because Shift means keep-the-original on a space) or, on a folder, when
/// the source offers neither `MOVE` nor `COPY`.
pub(super) fn drop_plan(
    kind: DragKind,
    keys: MODIFIERKEYS_FLAGS,
    allowed: DROPEFFECT,
    into: DropInto,
) -> (DropPlan, DROPEFFECT) {
    let plans: &[DropPlan] = match kind {
        DragKind::None => &[],
        DragKind::ShellItems => &[DropPlan::Shortcuts],
        _ if keys.contains(ALT_KEY) && allowed.0 & DROPEFFECT_LINK.0 != 0 => &[DropPlan::Shortcuts],
        // A folder cannot list a file kept elsewhere, so Shift is refused.
        _ if into == DropInto::Folder && keys.contains(MK_SHIFT) => &[],
        _ => file_plans(keys, into),
    };
    plans
        .iter()
        .map(|&plan| (plan, plan_effect(plan, kind, into, allowed)))
        .find(|(_, effect)| *effect != DROPEFFECT_NONE)
        .unwrap_or((DropPlan::None, DROPEFFECT_NONE))
}

/// The plans a left drop of files asks for, most wanted first. Shift keeps
/// the originals, so on a space it asks for shortcuts first.
fn file_plans(keys: MODIFIERKEYS_FLAGS, into: DropInto) -> &'static [DropPlan] {
    match into {
        DropInto::Folder => &[MOVE, COPY, DropPlan::Shortcuts],
        DropInto::Space if keys.contains(MK_SHIFT) => &[KEEP, MOVE],
        DropInto::Space => &[MOVE, KEEP],
    }
}

/// The effect `plan` reports to the source of a drag of `kind` dropped
/// `into` a space or a folder, or `NONE` when the source does not `allow`
/// it. Only a drop that takes every file from its source reports `MOVE`: a
/// source that does not read "Performed DropEffect" deletes the original of
/// a move. A drop that leaves the originals reports a link, or a copy when
/// the source offers no link.
pub(super) fn plan_effect(
    plan: DropPlan,
    kind: DragKind,
    into: DropInto,
    allowed: DROPEFFECT,
) -> DROPEFFECT {
    let allows = |effect: DROPEFFECT| allowed.0 & effect.0 != 0;
    let only = |effect: DROPEFFECT| {
        if allows(effect) {
            effect
        } else {
            DROPEFFECT_NONE
        }
    };
    let kept = [DROPEFFECT_LINK, DROPEFFECT_COPY]
        .into_iter()
        .find(|&effect| allows(effect))
        .unwrap_or(DROPEFFECT_NONE);
    match (plan, into) {
        (DropPlan::None, _) => DROPEFFECT_NONE,
        (DropPlan::Shortcuts, _) if kind == DragKind::ShellItems => shell_drop_effect(allowed),
        (DropPlan::Shortcuts, _) => kept,
        (DropPlan::Files(DropAction::Move), DropInto::Folder) => only(DROPEFFECT_MOVE),
        (DropPlan::Files(DropAction::Copy), DropInto::Folder) => only(DROPEFFECT_COPY),
        // A folder cannot list a file kept elsewhere.
        (DropPlan::Files(DropAction::KeepInPlace), DropInto::Folder) => DROPEFFECT_NONE,
        // A normal space moves shortcut files into its store and makes a
        // shortcut to the rest (ROADMAP D3). A move still needs the source's
        // leave: the shortcut files of a mixed drop do move.
        (DropPlan::Files(DropAction::Move), DropInto::Space) if !allows(DROPEFFECT_MOVE) => {
            DROPEFFECT_NONE
        }
        (DropPlan::Files(DropAction::Move), DropInto::Space) if kind == DragKind::ShortcutFiles => {
            DROPEFFECT_MOVE
        }
        (DropPlan::Files(_), DropInto::Space) => kept,
    }
}

/// The effect to report while a drag hovers over the space. A right drag
/// carrying files shows what a plain left drop would do whatever the
/// modifiers, because the drop menu decides the real action and the cursor
/// should not flicker as keys change; everything else follows `drop_plan`.
pub(super) fn drag_effect(
    kind: DragKind,
    right: bool,
    keys: MODIFIERKEYS_FLAGS,
    allowed: DROPEFFECT,
    into: DropInto,
) -> DROPEFFECT {
    let keys = if right && kind.carries_files() {
        MODIFIERKEYS_FLAGS(0)
    } else {
        keys
    };
    drop_plan(kind, keys, allowed, into).1
}

/// Next `DropDescription` image to write, or `None` when unchanged.
pub(super) fn drop_description_image(
    kind: DragKind,
    chosen: DROPEFFECT,
    current: Option<DROPIMAGETYPE>,
) -> Option<DROPIMAGETYPE> {
    let next = (kind != DragKind::None).then_some(if chosen == DROPEFFECT_NONE {
        DROPIMAGE_INVALID
    } else {
        DROPIMAGE_NOIMAGE
    })?;
    (current != Some(next)).then_some(next)
}

/// The right-drag drop menu's entry ids. Non-zero because `TrackPopupMenuEx`
/// returns 0 for a dismissed menu.
const DROP_MOVE: u32 = 1;
const DROP_COPY: u32 = 2;
const DROP_KEEP: u32 = 3;
const DROP_CANCEL: u32 = 4;
const DROP_LINK: u32 = 5;

/// The choices of the menu a right drag shows, in order: each entry's id,
/// label, and plan. A normal space holds shortcuts (ROADMAP D3), so it offers
/// a move, which moves shortcut files and makes a shortcut to anything else,
/// and shortcuts. A lens's folder also offers a copy, and Explorer's "Show
/// here without moving", which a folder cannot do, so it is always greyed.
fn right_drop_rows(into: DropInto) -> &'static [(u32, &'static str, DropPlan)] {
    match into {
        DropInto::Space => &[
            (DROP_MOVE, "Move here", MOVE),
            (DROP_LINK, "Create shortcuts here", DropPlan::Shortcuts),
        ],
        DropInto::Folder => &[
            (DROP_MOVE, "Move here", MOVE),
            (DROP_COPY, "Copy here", COPY),
            (DROP_LINK, "Create shortcuts here", DropPlan::Shortcuts),
            (DROP_KEEP, "Show here without moving", KEEP),
        ],
    }
}

/// The entries of the menu a right drag of `kind` shows, then Cancel. Each
/// choice is greyed when the source does not `allow` the effect it would
/// report (`plan_effect`), so the menu never reports an effect the source
/// refused.
pub(super) fn right_drop_entries(
    kind: DragKind,
    allowed: DROPEFFECT,
    into: DropInto,
) -> Vec<MenuEntry> {
    right_drop_rows(into)
        .iter()
        .map(|&(id, label, plan)| {
            let effect = plan_effect(plan, kind, into, allowed);
            MenuEntry::item(id, label).enabled(effect != DROPEFFECT_NONE)
        })
        .chain([MenuEntry::Separator, MenuEntry::item(DROP_CANCEL, "Cancel")])
        .collect()
}

/// What a chosen menu entry means. `DropPlan::None` for Cancel, and for a
/// dismissed menu (whose id 0 matches no row), so the drop reports no effect
/// and raises no event.
pub(super) fn right_drop_choice(id: u32, into: DropInto) -> DropPlan {
    right_drop_rows(into)
        .iter()
        .find(|(row, ..)| *row == id)
        .map_or(DropPlan::None, |&(.., plan)| plan)
}

/// The kind of a `CF_HDROP` list: shortcut files only, or files of any kind.
/// `None` when it names no real files (`is_file_list`).
pub(super) fn file_list_kind(paths: &[PathBuf]) -> Option<DragKind> {
    is_file_list(paths).then(|| {
        if paths.iter().all(|path| is_shortcut_file(path)) {
            DragKind::ShortcutFiles
        } else {
            DragKind::Files
        }
    })
}

/// Whether a `CF_HDROP` list names real files: it is not empty and every
/// entry is an absolute path. A path that is absolute but missing (a stale
/// desktop icon) still counts, so the app reports and skips it as before.
fn is_file_list(paths: &[PathBuf]) -> bool {
    !paths.is_empty() && paths.iter().all(|path| path.is_absolute())
}

/// The effect a space reports for a virtual shell item: a shortcut is created,
/// so ask for a link - the cursor Explorer shows for this drag - then a copy,
/// then a move, always avoiding a move when the source offers anything else,
/// because a move would ask the source to destroy the original.
fn shell_drop_effect(allowed: DROPEFFECT) -> DROPEFFECT {
    [DROPEFFECT_LINK, DROPEFFECT_COPY, DROPEFFECT_MOVE]
        .into_iter()
        .find(|want| allowed.0 & want.0 != 0)
        .unwrap_or(DROPEFFECT_NONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: DROPEFFECT = DROPEFFECT(DROPEFFECT_MOVE.0 | DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0);
    const MOVE_OR_COPY: DROPEFFECT = DROPEFFECT(DROPEFFECT_MOVE.0 | DROPEFFECT_COPY.0);
    const NO_KEYS: MODIFIERKEYS_FLAGS = MODIFIERKEYS_FLAGS(0);

    #[test]
    fn a_folder_refuses_shift_and_copies_a_copy_only_source() {
        let plan = |keys, allowed| drop_plan(DragKind::Files, keys, allowed, DropInto::Folder);
        assert_eq!(
            plan(NO_KEYS, ALL),
            (DropPlan::Files(DropAction::Move), DROPEFFECT_MOVE)
        );
        assert_eq!(plan(MK_SHIFT, ALL), (DropPlan::None, DROPEFFECT_NONE));
        assert_eq!(
            plan(NO_KEYS, DROPEFFECT_COPY),
            (DropPlan::Files(DropAction::Copy), DROPEFFECT_COPY)
        );
        assert_eq!(
            drag_effect(DragKind::Files, false, MK_SHIFT, ALL, DropInto::Folder),
            DROPEFFECT_NONE
        );
    }

    #[test]
    fn a_folder_still_makes_shortcuts_from_shell_items_and_alt() {
        assert_eq!(
            drop_plan(DragKind::ShellItems, NO_KEYS, ALL, DropInto::Folder),
            (DropPlan::Shortcuts, DROPEFFECT_LINK)
        );
        assert_eq!(
            drop_plan(DragKind::Files, ALT_KEY, ALL, DropInto::Folder),
            (DropPlan::Shortcuts, DROPEFFECT_LINK)
        );
    }

    #[test]
    fn a_space_moves_shortcut_files_and_links_other_files() {
        let plan = |kind, keys| drop_plan(kind, keys, ALL, DropInto::Space);
        assert_eq!(
            plan(DragKind::ShortcutFiles, NO_KEYS),
            (MOVE, DROPEFFECT_MOVE)
        );
        assert_eq!(plan(DragKind::Files, NO_KEYS), (MOVE, DROPEFFECT_LINK));
        assert_eq!(plan(DragKind::Files, MK_SHIFT), (KEEP, DROPEFFECT_LINK));
        assert_eq!(
            plan(DragKind::ShortcutFiles, MK_SHIFT),
            (KEEP, DROPEFFECT_LINK)
        );
    }

    #[test]
    fn a_space_reports_a_copy_when_the_source_offers_no_link() {
        let plan = |kind, keys| drop_plan(kind, keys, MOVE_OR_COPY, DropInto::Space);
        assert_eq!(plan(DragKind::Files, NO_KEYS), (MOVE, DROPEFFECT_COPY));
        assert_eq!(plan(DragKind::Files, MK_SHIFT), (KEEP, DROPEFFECT_COPY));
        assert_eq!(
            plan(DragKind::ShortcutFiles, NO_KEYS),
            (MOVE, DROPEFFECT_MOVE)
        );
    }

    #[test]
    fn files_fall_back_when_the_preferred_effect_is_not_allowed() {
        let plan = |kind, keys, allowed| drop_plan(kind, keys, allowed, DropInto::Space);
        assert_eq!(
            plan(DragKind::Files, NO_KEYS, DROPEFFECT_COPY),
            (KEEP, DROPEFFECT_COPY)
        );
        assert_eq!(
            plan(DragKind::ShortcutFiles, NO_KEYS, DROPEFFECT_COPY),
            (KEEP, DROPEFFECT_COPY)
        );
        assert_eq!(
            plan(DragKind::ShortcutFiles, MK_SHIFT, DROPEFFECT_MOVE),
            (MOVE, DROPEFFECT_MOVE)
        );
        // A file that stays where it is cannot be reported as a move.
        let refused = (DropPlan::None, DROPEFFECT_NONE);
        assert_eq!(plan(DragKind::Files, MK_SHIFT, DROPEFFECT_MOVE), refused);
        assert_eq!(plan(DragKind::Files, NO_KEYS, DROPEFFECT_MOVE), refused);
    }

    #[test]
    fn files_offered_only_as_a_link_become_shortcuts() {
        assert_eq!(
            drop_plan(DragKind::Files, NO_KEYS, DROPEFFECT_LINK, DropInto::Space),
            (KEEP, DROPEFFECT_LINK)
        );
        assert_eq!(
            drop_plan(DragKind::Files, NO_KEYS, DROPEFFECT_LINK, DropInto::Folder),
            (DropPlan::Shortcuts, DROPEFFECT_LINK)
        );
    }

    #[test]
    fn alt_makes_shortcuts_when_a_link_is_allowed() {
        assert_eq!(
            drop_plan(DragKind::Files, ALT_KEY, ALL, DropInto::Space),
            (DropPlan::Shortcuts, DROPEFFECT_LINK)
        );
        assert_eq!(
            drop_plan(
                DragKind::ShortcutFiles,
                ALT_KEY,
                MOVE_OR_COPY,
                DropInto::Space
            ),
            (MOVE, DROPEFFECT_MOVE)
        );
    }

    /// What keeps a source from deleting an original that stays where it
    /// is: whatever is dragged, held, or allowed, a file drop reports `MOVE`
    /// only for a plan that takes every file away (a lens's move, or a normal
    /// space's move of shortcut files), and never an effect the source
    /// refused.
    #[test]
    fn only_a_drop_that_takes_every_file_reports_a_move() {
        let held = [
            NO_KEYS,
            MK_SHIFT,
            ALT_KEY,
            MODIFIERKEYS_FLAGS(MK_SHIFT.0 | ALT_KEY.0),
        ];
        for into in [DropInto::Space, DropInto::Folder] {
            for kind in [DragKind::Files, DragKind::ShortcutFiles] {
                let takes_every_file = |plan: DropPlan| {
                    plan == MOVE && (into == DropInto::Folder || kind == DragKind::ShortcutFiles)
                };
                // Every combination of COPY (1), MOVE (2), and LINK (4).
                for allowed in (0..8).map(DROPEFFECT) {
                    let plans =
                        held.iter()
                            .map(|&keys| drop_plan(kind, keys, allowed, into))
                            .chain(right_drop_rows(into).iter().map(|&(_, _, plan)| {
                                (plan, plan_effect(plan, kind, into, allowed))
                            }));
                    for (plan, effect) in plans {
                        let case = format!("{kind:?} into {into:?}, allowed {}", allowed.0);
                        assert!(
                            effect != DROPEFFECT_MOVE || takes_every_file(plan),
                            "{case}"
                        );
                        assert!(effect.0 & !allowed.0 == 0, "{case}");
                    }
                }
            }
        }
    }

    #[test]
    fn shell_items_become_shortcuts_preferring_a_link() {
        let plan = |allowed| drop_plan(DragKind::ShellItems, NO_KEYS, allowed, DropInto::Space);
        assert_eq!(plan(ALL), (DropPlan::Shortcuts, DROPEFFECT_LINK));
        assert_eq!(
            plan(DROPEFFECT_COPY),
            (DropPlan::Shortcuts, DROPEFFECT_COPY)
        );
        assert_eq!(
            plan(DROPEFFECT_MOVE),
            (DropPlan::Shortcuts, DROPEFFECT_MOVE)
        );
    }

    #[test]
    fn nothing_allowed_or_nothing_carried_refuses_the_drop() {
        let refused = (DropPlan::None, DROPEFFECT_NONE);
        assert_eq!(
            drop_plan(DragKind::Files, NO_KEYS, DROPEFFECT_NONE, DropInto::Space),
            refused
        );
        assert_eq!(
            drop_plan(
                DragKind::ShellItems,
                NO_KEYS,
                DROPEFFECT_NONE,
                DropInto::Space
            ),
            refused
        );
        assert_eq!(
            drop_plan(DragKind::None, NO_KEYS, ALL, DropInto::Space),
            refused
        );
    }

    #[test]
    fn a_start_menu_app_id_is_not_a_file_list() {
        let app_id = PathBuf::from("com.squirrel.element-desktop.Element");
        let known_folder = PathBuf::from(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe");
        assert!(!is_file_list(&[app_id]));
        assert!(!is_file_list(&[known_folder]));
        assert!(!is_file_list(&[]));
    }

    #[test]
    fn a_list_of_shortcut_files_only_is_a_kind_of_its_own() {
        let kind =
            |list: &[&str]| file_list_kind(&list.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(
            kind(&[r"C:\Desktop\App.lnk", r"C:\Links\Docs.URL"]),
            Some(DragKind::ShortcutFiles)
        );
        assert_eq!(
            kind(&[r"C:\Desktop\App.lnk", r"C:\Desktop\notes.txt"]),
            Some(DragKind::Files)
        );
        assert_eq!(kind(&["com.squirrel.element-desktop.Element"]), None);
        assert_eq!(kind(&[]), None);
    }

    #[test]
    fn absolute_paths_are_a_file_list() {
        let paths = [
            PathBuf::from(r"C:\Users\me\Desktop\notes.txt"),
            PathBuf::from(r"\\server\share\report.docx"),
        ];
        assert!(is_file_list(&paths));
        let mixed = [paths[0].clone(), PathBuf::from("relative.txt")];
        assert!(!is_file_list(&mixed));
    }

    /// The ids of `entries`' items, and whether each is enabled, in order.
    fn item_states(entries: &[MenuEntry]) -> Vec<(u32, bool)> {
        entries
            .iter()
            .filter_map(|entry| match entry {
                MenuEntry::Item { id, enabled, .. } => Some((*id, *enabled)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_space_offers_a_move_and_shortcuts_and_a_folder_its_whole_menu() {
        let ids = |into| -> Vec<u32> {
            item_states(&right_drop_entries(DragKind::Files, ALL, into))
                .into_iter()
                .map(|(id, _)| id)
                .collect()
        };
        assert_eq!(ids(DropInto::Space), [DROP_MOVE, DROP_LINK, DROP_CANCEL]);
        assert_eq!(
            ids(DropInto::Folder),
            [DROP_MOVE, DROP_COPY, DROP_LINK, DROP_KEEP, DROP_CANCEL]
        );
    }

    #[test]
    fn each_drop_entry_is_greyed_when_the_source_refuses_its_effect() {
        let space =
            |kind, allowed| item_states(&right_drop_entries(kind, allowed, DropInto::Space));
        assert!(
            space(DragKind::Files, ALL)
                .iter()
                .all(|&(_, enabled)| enabled)
        );
        // A shortcut leaves the original, so a source with no link takes it
        // as a copy.
        assert_eq!(
            space(DragKind::Files, DROPEFFECT_COPY),
            [(DROP_MOVE, false), (DROP_LINK, true), (DROP_CANCEL, true)]
        );
        // A move of anything but shortcut files would report a move it
        // does not make.
        assert_eq!(
            space(DragKind::Files, DROPEFFECT_MOVE),
            [(DROP_MOVE, false), (DROP_LINK, false), (DROP_CANCEL, true)]
        );
        assert_eq!(
            space(DragKind::ShortcutFiles, DROPEFFECT_MOVE),
            [(DROP_MOVE, true), (DROP_LINK, false), (DROP_CANCEL, true)]
        );

        let folder = |allowed| {
            item_states(&right_drop_entries(
                DragKind::Files,
                allowed,
                DropInto::Folder,
            ))
        };
        assert_eq!(
            folder(ALL),
            [
                (DROP_MOVE, true),
                (DROP_COPY, true),
                (DROP_LINK, true),
                (DROP_KEEP, false),
                (DROP_CANCEL, true),
            ]
        );
        assert_eq!(
            folder(DROPEFFECT_COPY),
            [
                (DROP_MOVE, false),
                (DROP_COPY, true),
                (DROP_LINK, true),
                (DROP_KEEP, false),
                (DROP_CANCEL, true),
            ]
        );
        assert_eq!(
            folder(DROPEFFECT_LINK),
            [
                (DROP_MOVE, false),
                (DROP_COPY, false),
                (DROP_LINK, true),
                (DROP_KEEP, false),
                (DROP_CANCEL, true),
            ]
        );
    }

    #[test]
    fn right_drop_choice_maps_each_entry() {
        assert_eq!(right_drop_choice(DROP_MOVE, DropInto::Space), MOVE);
        assert_eq!(
            right_drop_choice(DROP_LINK, DropInto::Space),
            DropPlan::Shortcuts
        );
        assert_eq!(right_drop_choice(DROP_COPY, DropInto::Folder), COPY);
        assert_eq!(right_drop_choice(DROP_KEEP, DropInto::Folder), KEEP);
        // A space offers no copy and no keep, and Cancel and a dismissed
        // menu (id 0) match no entry.
        for (id, into) in [
            (DROP_COPY, DropInto::Space),
            (DROP_KEEP, DropInto::Space),
            (DROP_CANCEL, DropInto::Folder),
            (0, DropInto::Space),
        ] {
            assert_eq!(right_drop_choice(id, into), DropPlan::None);
        }
    }

    #[test]
    fn a_right_drop_reports_the_effect_of_its_plan() {
        let effect = |plan, kind, into| plan_effect(plan, kind, into, ALL);
        assert_eq!(
            effect(MOVE, DragKind::Files, DropInto::Folder),
            DROPEFFECT_MOVE
        );
        assert_eq!(
            effect(COPY, DragKind::Files, DropInto::Folder),
            DROPEFFECT_COPY
        );
        assert_eq!(
            effect(MOVE, DragKind::ShortcutFiles, DropInto::Space),
            DROPEFFECT_MOVE
        );
        assert_eq!(
            effect(MOVE, DragKind::Files, DropInto::Space),
            DROPEFFECT_LINK
        );
        for into in [DropInto::Space, DropInto::Folder] {
            assert_eq!(
                effect(DropPlan::Shortcuts, DragKind::Files, into),
                DROPEFFECT_LINK
            );
            assert_eq!(
                effect(DropPlan::None, DragKind::Files, into),
                DROPEFFECT_NONE
            );
        }
    }

    #[test]
    fn a_right_file_drag_hovers_as_its_plain_drop() {
        let hover = |kind, keys, allowed, into| drag_effect(kind, true, keys, allowed, into);
        // The menu decides the action, so the hover does not track Shift.
        assert_eq!(
            hover(DragKind::Files, NO_KEYS, ALL, DropInto::Folder),
            DROPEFFECT_MOVE
        );
        assert_eq!(
            hover(DragKind::Files, MK_SHIFT, ALL, DropInto::Folder),
            DROPEFFECT_MOVE
        );
        assert_eq!(
            hover(DragKind::ShortcutFiles, MK_SHIFT, ALL, DropInto::Space),
            DROPEFFECT_MOVE
        );
        assert_eq!(
            hover(DragKind::Files, MK_SHIFT, ALL, DropInto::Space),
            DROPEFFECT_LINK
        );
        // A source that allows no move still shows its own copy.
        assert_eq!(
            hover(DragKind::Files, NO_KEYS, DROPEFFECT_COPY, DropInto::Space),
            DROPEFFECT_COPY
        );
        // Shell items still ask for the shortcut link, never a move.
        assert_eq!(
            hover(DragKind::ShellItems, NO_KEYS, ALL, DropInto::Space),
            DROPEFFECT_LINK
        );
        // A left drag follows the modifiers.
        let left = |keys| drag_effect(DragKind::ShortcutFiles, false, keys, ALL, DropInto::Space);
        assert_eq!(left(NO_KEYS), DROPEFFECT_MOVE);
        assert_eq!(left(MK_SHIFT), DROPEFFECT_LINK);
    }

    #[test]
    fn drop_description_clears_hint_only_when_drop_is_accepted() {
        assert_eq!(
            drop_description_image(DragKind::None, DROPEFFECT_NONE, None),
            None
        );
        assert_eq!(
            drop_description_image(DragKind::Files, DROPEFFECT_NONE, None),
            Some(DROPIMAGE_INVALID)
        );
        assert_eq!(
            drop_description_image(DragKind::Files, DROPEFFECT_MOVE, None),
            Some(DROPIMAGE_NOIMAGE)
        );
        assert_eq!(
            drop_description_image(DragKind::Files, DROPEFFECT_MOVE, Some(DROPIMAGE_NOIMAGE)),
            None
        );
    }

    #[test]
    fn toggling_shift_over_a_folder_flips_effect_and_description() {
        let initial = drag_effect(DragKind::Files, false, NO_KEYS, ALL, DropInto::Folder);
        assert_eq!(initial, DROPEFFECT_MOVE);
        let first_image = drop_description_image(DragKind::Files, initial, None);
        assert_eq!(first_image, Some(DROPIMAGE_NOIMAGE));

        let shifted = drag_effect(DragKind::Files, false, MK_SHIFT, ALL, DropInto::Folder);
        assert_eq!(shifted, DROPEFFECT_NONE);
        let shifted_image = drop_description_image(DragKind::Files, shifted, first_image);
        assert_eq!(shifted_image, Some(DROPIMAGE_INVALID));

        let released = drag_effect(DragKind::Files, false, NO_KEYS, ALL, DropInto::Folder);
        assert_eq!(released, DROPEFFECT_MOVE);
        assert_eq!(
            drop_description_image(DragKind::Files, released, shifted_image),
            Some(DROPIMAGE_NOIMAGE)
        );
    }
}
