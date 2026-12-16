//! The settings window's navigation rail and scopes pane: rows, selection,
//! and the events they report.

use super::build::Builder;
use super::commands::show_page;
use super::paint::scope_label_clipped;
use super::*;
use crate::win32::dialog::ControlSpec;
use crate::win32::system::{hiword, loword};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Controls::{NMHDR, NMTTDISPINFOW, TTM_POP, TTN_GETDISPINFOW};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    LB_GETITEMRECT, LB_GETTOPINDEX, LB_ITEMFROMPOINT, LB_SETTOPINDEX, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_SETREDRAW,
};
use windows::core::PWSTR;

/// One row of the navigation rail. A group title is never selected: a click
/// on it collapses or expands its group, and the keyboard steps over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum NavRow {
    Title {
        label: String,
        collapsed: bool,
    },
    /// `nested` entries sit under a group title and are indented below it;
    /// `entry` is the entry's index in `SettingsNav::entries`.
    Entry {
        label: String,
        nested: bool,
        entry: usize,
    },
}

impl NavRow {
    pub(super) fn label(&self) -> &str {
        match self {
            Self::Title { label, .. } | Self::Entry { label, .. } => label,
        }
    }

    pub(super) fn is_entry(&self) -> bool {
        matches!(self, Self::Entry { .. })
    }
}

/// The rail's rows: each group's title (untitled groups have none), then its
/// entries unless the title is in `collapsed`.
pub(super) fn nav_rows(nav: &SettingsNav, collapsed: &[String]) -> Vec<NavRow> {
    let mut rows = Vec::new();
    let mut entry = 0;
    for group in &nav.groups {
        let titled = !group.title.is_empty();
        let hidden = titled && collapsed.contains(&group.title);
        if titled {
            rows.push(NavRow::Title {
                label: group.title.clone(),
                collapsed: hidden,
            });
        }
        for each in &group.entries {
            if !hidden {
                rows.push(NavRow::Entry {
                    label: each.label.clone(),
                    nested: titled,
                    entry,
                });
            }
            entry += 1;
        }
    }
    rows
}

/// The flattened entry index of rail row `row`, or `None` for a title.
fn row_entry(rows: &[NavRow], row: usize) -> Option<usize> {
    match rows.get(row)? {
        NavRow::Entry { entry, .. } => Some(*entry),
        NavRow::Title { .. } => None,
    }
}

/// The rail row showing flattened entry `entry`; `None` while its group is
/// collapsed, so the rail shows no selection.
pub(super) fn entry_row(rows: &[NavRow], entry: usize) -> Option<usize> {
    rows.iter()
        .position(|row| matches!(row, NavRow::Entry { entry: each, .. } if *each == entry))
}

/// `collapsed` with `title` flipped between collapsed and expanded.
fn toggled(collapsed: &[String], title: &str) -> Vec<String> {
    if collapsed.iter().any(|each| each == title) {
        collapsed
            .iter()
            .filter(|each| *each != title)
            .cloned()
            .collect()
    } else {
        let mut collapsed = collapsed.to_vec();
        collapsed.push(title.to_owned());
        collapsed
    }
}

/// Creates an owner-drawn list box for a rail pane (scopes or categories).
pub(super) unsafe fn rail_list(
    builder: &Builder,
    parent: HWND,
    bounds: (i32, i32, i32, i32),
    id: usize,
) -> Option<HWND> {
    // SAFETY: creating and configuring a child list box of our own window.
    unsafe {
        let list = builder.control(
            parent,
            ControlSpec {
                class: WC_LISTBOXW,
                text: "",
                style: (LBS_OWNERDRAWFIXED | LBS_NOTIFY | LBS_HASSTRINGS) as u32
                    | WS_VSCROLL.0
                    | WS_TABSTOP.0,
                ex_style: WINDOW_EX_STYLE(0),
                bounds,
                id,
            },
        )?;
        SendMessageW(
            list,
            LB_SETITEMHEIGHT,
            Some(WPARAM(0)),
            Some(LPARAM(builder.s(NAV_ROW_HEIGHT) as isize)),
        );
        Some(list)
    }
}

/// Replaces a rail list's rows with `labels`.
pub(super) unsafe fn fill_list<'a>(list: HWND, labels: impl Iterator<Item = &'a str>) {
    // SAFETY: `list` is a live list box; each string outlives its message.
    unsafe {
        SendMessageW(list, LB_RESETCONTENT, None, None);
        for label in labels {
            let text = wide(label);
            SendMessageW(
                list,
                LB_ADDSTRING,
                None,
                Some(LPARAM(text.as_ptr() as isize)),
            );
        }
    }
}

/// Replaces a rail list's rows with `labels`, restores its selection and
/// optional top scroll index without intermediate redraws, and repaints both
/// the client area and non-client frame (including scroll bars).
pub(super) unsafe fn refill_list<'a>(
    list: HWND,
    labels: impl Iterator<Item = &'a str>,
    selected: Option<usize>,
    top_index: Option<usize>,
) {
    // SAFETY: `list` is a live leaf list box of the settings window.
    unsafe {
        SendMessageW(list, WM_SETREDRAW, Some(WPARAM(0)), None);
        fill_list(list, labels);
        // -1 (usize::MAX) clears the selection.
        SendMessageW(
            list,
            LB_SETCURSEL,
            Some(WPARAM(selected.unwrap_or(usize::MAX))),
            None,
        );
        if let Some(top) = top_index {
            SendMessageW(list, LB_SETTOPINDEX, Some(WPARAM(top)), None);
        }
        SendMessageW(list, WM_SETREDRAW, Some(WPARAM(1)), None);
        let _ = RedrawWindow(
            Some(list),
            None,
            None,
            RDW_INVALIDATE | RDW_ERASE | RDW_FRAME,
        );
    }
}

/// Collapses or expands the group titled `title` and fills the rail again,
/// keeping its scroll and the selected entry (none while that entry's group
/// is collapsed). The shown page does not change. Returns the new rows.
unsafe fn toggle_group(window: HWND, title: &str) -> Option<Vec<NavRow>> {
    // SAFETY: the borrow only updates the rows; the list is filled after it.
    unsafe {
        let (list, rows, selected) = with_state(window, |state| {
            state.collapsed = toggled(&state.collapsed, title);
            let rows = nav_rows(&state.form.nav, &state.collapsed);
            state.nav_rows = rows.clone();
            let selected = entry_row(&rows, state.form.nav.selected);
            (state.list, rows, selected)
        })?;
        let list = list?;
        let top = SendMessageW(list, LB_GETTOPINDEX, None, None).0;
        refill_list(
            list,
            rows.iter().map(NavRow::label),
            selected,
            Some(top.max(0) as usize),
        );
        Some(rows)
    }
}

/// The subclass's id on the rail (`SetWindowSubclass`).
const TITLE_CLICKS: usize = 1;

/// Makes a click on one of the rail's group titles collapse or expand it,
/// rather than reach the list box, which would select the title.
pub(super) fn watch_title_clicks(list: HWND) {
    // SAFETY: `list` is the live rail; the subclass removes itself in
    // WM_NCDESTROY.
    unsafe {
        let _ = SetWindowSubclass(list, Some(rail_subclass), TITLE_CLICKS, 0);
    }
}

unsafe extern "system" fn rail_subclass(
    list: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: comctl32 calls this for the live rail with its message's own
    // arguments; its parent is the settings window, which owns the rows.
    unsafe {
        match message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                // LB_ITEMFROMPOINT takes client coordinates, as the click
                // carries them, and sets the high word outside every row.
                // https://learn.microsoft.com/en-us/windows/win32/controls/lb-itemfrompoint
                let hit = SendMessageW(list, LB_ITEMFROMPOINT, None, Some(lparam)).0;
                let window = GetParent(list).unwrap_or_default();
                let title = (hiword(hit) == 0)
                    .then(|| {
                        with_state(window, |state| {
                            match state.nav_rows.get(loword(hit) as usize) {
                                Some(NavRow::Title { label, .. }) => Some(label.clone()),
                                _ => None,
                            }
                        })
                        .flatten()
                    })
                    .flatten();
                match title {
                    Some(title) => {
                        toggle_group(window, &title);
                        LRESULT(0)
                    }
                    None => DefSubclassProc(list, message, wparam, lparam),
                }
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(list, Some(rail_subclass), id);
                DefSubclassProc(list, message, wparam, lparam)
            }
            _ => DefSubclassProc(list, message, wparam, lparam),
        }
    }
}

/// Handles a rail selection change. A click never lands on a group title
/// (`rail_subclass` takes it), so a title selected here came from the
/// keyboard: a collapsed group opens, and the selection moves on to the
/// nearest entry in the direction it was going. Shows that entry's page,
/// then tells the app last, because the handler may rebuild the form.
pub(super) unsafe fn on_nav_changed(window: HWND) {
    // SAFETY: the list and pages are live children of `window`; the state
    // borrow ends before the list messages and the dispatch.
    unsafe {
        let Some((Some(list), mut rows, pages, nav)) = with_state(window, |state| {
            (
                state.list,
                state.nav_rows.clone(),
                state.pages.clone(),
                state.form.nav.clone(),
            )
        }) else {
            return;
        };
        let current = SendMessageW(list, LB_GETCURSEL, None, None).0;
        if current < 0 {
            return;
        }
        let mut selected = current as usize;
        let upward = entry_row(&rows, nav.selected).is_some_and(|before| selected < before);
        if row_entry(&rows, selected).is_none() {
            let opened = title_to_open(&rows, selected, upward).map(str::to_owned);
            if let Some(title) = &opened
                && let Some(new_rows) = toggle_group(window, title)
            {
                rows = new_rows;
            }
            let Some(target) = keyboard_target(&rows, selected, upward, opened.as_deref()) else {
                return;
            };
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(target)), None);
            let _ = InvalidateRect(Some(list), None, true);
            selected = target;
        }
        let entry = row_entry(&rows, selected).expect("moved to an entry row");
        // The window switches pages itself; the app only records the choice,
        // so its next form already agrees and shows no page again.
        with_state(window, |state| state.form.nav.selected = entry);
        if let Some(page) = nav.page_of(entry) {
            let started = std::time::Instant::now();
            show_page(window, &pages, page);
            super::header::sync_header(window);
            tracing::debug!(
                page,
                elapsed_us = started.elapsed().as_micros(),
                "settings: switched page"
            );
        }
        settings_event(SettingsEvent::NavChanged { entry });
    }
}

/// The collapsed group the keyboard opens on landing on title row `row`:
/// moving down, that title's own group; moving up, which lands on the title
/// of the group just left, the group above it when that one is collapsed.
fn title_to_open(rows: &[NavRow], row: usize, upward: bool) -> Option<&str> {
    let candidate = if upward { row.checked_sub(1)? } else { row };
    match rows.get(candidate)? {
        NavRow::Title {
            label,
            collapsed: true,
        } => Some(label),
        _ => None,
    }
}

/// Where the keyboard's selection goes from title row `row`. Moving down it
/// is the next entry, moving up the one before; a group the move just opened
/// (`opened`) is entered at its first entry going down and its last going
/// up. At either end of the rail it turns back.
fn keyboard_target(
    rows: &[NavRow],
    row: usize,
    upward: bool,
    opened: Option<&str>,
) -> Option<usize> {
    let is_entry = |row: &usize| rows[*row].is_entry();
    if let Some(title) = opened {
        let at = rows
            .iter()
            .position(|each| matches!(each, NavRow::Title { label, .. } if label == title))?;
        let group = (at + 1..rows.len()).take_while(is_entry);
        return if upward {
            group.last()
        } else {
            group.into_iter().next()
        };
    }
    let mut below = row + 1..rows.len();
    let mut above = (0..row).rev();
    if upward {
        above.find(is_entry).or_else(|| below.find(is_entry))
    } else {
        below.find(is_entry).or_else(|| above.find(is_entry))
    }
}

/// The subclass's id on the scopes list (`SetWindowSubclass`).
const SCOPE_HOVER: usize = 2;

/// Watches pointer movement over the scopes list so moving from one row to
/// another pops the tooltip and makes it ask for the new row's label.
pub(super) fn watch_scope_hover(list: HWND) {
    // SAFETY: `list` is the live scopes list; the subclass removes itself in
    // WM_NCDESTROY.
    unsafe {
        let _ = SetWindowSubclass(list, Some(scope_hover_subclass), SCOPE_HOVER, 0);
    }
}

unsafe extern "system" fn scope_hover_subclass(
    list: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: comctl32 calls this for the live scopes list with its message's
    // own arguments; its parent is the settings window.
    unsafe {
        match message {
            WM_MOUSEMOVE => {
                let hit = SendMessageW(list, LB_ITEMFROMPOINT, None, Some(lparam)).0;
                let row = (hiword(hit) == 0).then_some(loword(hit) as usize);
                let window = GetParent(list).unwrap_or_default();
                let pop = with_state(window, |state| {
                    let changed = state.scope_tip_row != row;
                    state.scope_tip_row = row;
                    changed.then_some(state.header.tooltip).flatten()
                })
                .flatten();
                if let Some(tooltip) = pop {
                    SendMessageW(tooltip, TTM_POP, None, None);
                }
                DefSubclassProc(list, message, wparam, lparam)
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(list, Some(scope_hover_subclass), id);
                DefSubclassProc(list, message, wparam, lparam)
            }
            _ => DefSubclassProc(list, message, wparam, lparam),
        }
    }
}

/// Answers `TTN_GETDISPINFOW` for the scopes pane's tooltip: gives the hovered
/// row's full label only when it is wider than the row's text area, as
/// `on_draw_scope` measures it.
pub(super) unsafe fn on_scope_tip_notify(window: HWND, lparam: LPARAM) -> Option<LRESULT> {
    let header = lparam.0 as *const NMHDR;
    if header.is_null() {
        return None;
    }
    // SAFETY: Windows passes a live NMHDR with WM_NOTIFY, which starts an
    // NMTTDISPINFOW when its code is TTN_GETDISPINFOW. Every state borrow ends
    // before any Win32 call that sends messages.
    unsafe {
        if (*header).code != TTN_GETDISPINFOW {
            return None;
        }
        let info = &mut *(lparam.0 as *mut NMTTDISPINFOW);
        let (list, font, glyph_font, dpi) = with_state(window, |state| {
            let list = state.scopes_list?;
            (info.hdr.idFrom == list.0 as usize).then_some((
                list,
                state.font,
                state.glyph_font,
                state.dpi,
            ))
        })
        .flatten()?;
        let mut point = POINT::default();
        if GetCursorPos(&mut point).is_err() || !ScreenToClient(list, &mut point).as_bool() {
            return Some(LRESULT(0));
        }
        if point.x < 0 || point.y < 0 {
            return Some(LRESULT(0));
        }
        let packed = LPARAM(((point.y as u16 as usize) << 16 | (point.x as u16 as usize)) as isize);
        let hit = SendMessageW(list, LB_ITEMFROMPOINT, None, Some(packed)).0;
        if hiword(hit) != 0 {
            return Some(LRESULT(0));
        }
        let index = loword(hit) as usize;
        let row = with_state(window, |state| state.scope_rows.get(index).cloned()).flatten();
        let Some(row) = row else {
            return Some(LRESULT(0));
        };
        let mut row_rect = RECT::default();
        if SendMessageW(
            list,
            LB_GETITEMRECT,
            Some(WPARAM(index)),
            Some(LPARAM(&mut row_rect as *mut RECT as isize)),
        )
        .0 < 0
        {
            return Some(LRESULT(0));
        }
        let dc = GetDC(Some(list));
        let clipped = scope_label_clipped(dc, font, glyph_font, row_rect, &row, dpi);
        ReleaseDC(Some(list), dc);
        if clipped {
            let ptr = with_state(window, |state| {
                state.scope_tip_text = wide(&row.label);
                state.scope_tip_text.as_mut_ptr()
            });
            if let Some(ptr) = ptr {
                info.lpszText = PWSTR(ptr);
            }
        }
        Some(LRESULT(0))
    }
}

/// Handles a scopes-pane selection change. The app answers with a form for
/// that scope, so this only reports it, as the last thing done.
pub(super) unsafe fn on_scope_changed(window: HWND) {
    // SAFETY: the list is a live child of `window`; the borrow ends first.
    unsafe {
        let Some(Some(list)) = with_state(window, |state| state.scopes_list) else {
            return;
        };
        let current = SendMessageW(list, LB_GETCURSEL, None, None).0;
        if current >= 0 {
            settings_event(SettingsEvent::ScopeChanged {
                scope: current as usize,
                target: None,
            });
        }
    }
}

/// A setting found by its label, section, scope or available choices.
#[derive(Clone)]
struct Hit {
    label: String,
    scope: usize,
    page: usize,
    field: u32,
}

fn matches(form: &SettingsForm, query: &str) -> Vec<Hit> {
    let lower = query.to_lowercase();
    let words: Vec<_> = lower.split_whitespace().collect();
    let mut hits = Vec::new();
    for &(scope, page) in &form.nav.search_pages {
        let (Some(owner), Some(sheet)) = (form.nav.scopes.get(scope), form.pages.get(page)) else {
            continue;
        };
        let mut heading = "";
        for field in &sheet.fields {
            let (label, options) = match &field.kind {
                FieldKind::Heading => {
                    heading = &field.label;
                    continue;
                }
                FieldKind::Note | FieldKind::SpacePreview(_) => continue,
                FieldKind::Button { caption } => (caption, String::new()),
                FieldKind::Choice { options, .. } => (&field.label, options.join(" ")),
                _ => (&field.label, String::new()),
            };
            let title = &sheet.title;
            let terms =
                format!("{label} {heading} {title} {options} {}", owner.label).to_lowercase();
            if !words.iter().all(|word| terms.contains(word)) {
                continue;
            }
            let context = if heading.is_empty() || heading == title {
                title.as_str()
            } else {
                heading
            };
            hits.push(Hit {
                label: format!("{label}  ·  {context}  ·  {}", owner.label),
                scope,
                page,
                field: field.id,
            });
        }
    }
    hits.sort_by_key(|hit| !hit.label.to_lowercase().starts_with(lower.trim()));
    hits
}

pub(super) struct Search {
    pub(super) edit: HWND,
    pub(super) results: HWND,
    hits: Vec<Hit>,
}

impl Search {
    pub(super) unsafe fn create(
        builder: &Builder,
        window: HWND,
        margin: i32,
        height: i32,
    ) -> Option<Self> {
        // SAFETY: both controls belong to this settings window. The cue is copied synchronously.
        unsafe {
            let width = builder.s(SCOPE_WIDTH) + builder.s(6) + builder.s(NAV_WIDTH);
            let edit = builder.control(
                window,
                ControlSpec {
                    class: WC_EDITW,
                    text: "",
                    style: ES_AUTOHSCROLL as u32 | WS_TABSTOP.0,
                    ex_style: WS_EX_CLIENTEDGE,
                    bounds: (margin, margin, width, builder.s(28)),
                    id: ID_SEARCH,
                },
            )?;
            SendMessageW(
                edit,
                windows::Win32::UI::Controls::EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(w!("Search settings (Ctrl+F)").as_ptr() as isize)),
            );
            let offset = builder.s(36);
            let bounds = (margin, margin + offset, width, height - offset);
            let Some(results) = rail_list(builder, window, bounds, ID_RESULTS) else {
                let _ = DestroyWindow(edit);
                return None;
            };
            let _ = ShowWindow(results, SW_HIDE);
            Some(Self {
                edit,
                results,
                hits: Vec::new(),
            })
        }
    }

    pub(super) fn row(&self, index: usize) -> Option<NavRow> {
        let label = if self.hits.is_empty() && index == 0 {
            "No matching settings".to_owned()
        } else {
            self.hits.get(index)?.label.clone()
        };
        Some(NavRow::Entry {
            label,
            nested: false,
            entry: index,
        })
    }
}

/// While typing, results take the place of both lists. Clearing the text
/// restores the original lists with their selections and scroll positions.
pub(super) unsafe fn filter(window: HWND) {
    // SAFETY: borrow state only between messages to live controls.
    unsafe {
        let Some(Some(edit)) = with_state(window, |s| s.search.as_ref().map(|search| search.edit))
        else {
            return;
        };
        let query = commands::window_text(edit);
        let active = !query.trim().is_empty();
        let Some(Some((panes, results, labels))) = with_state(window, |s| {
            let search = s.search.as_mut()?;
            search.hits = if active {
                matches(&s.form, &query)
            } else {
                Vec::new()
            };
            let labels: Vec<_> = (0..search.hits.len().max(1))
                .filter_map(|index| search.row(index))
                .collect();
            Some(([s.scopes_list, s.list], search.results, labels))
        }) else {
            return;
        };
        if !active {
            let _ = ShowWindow(results, SW_HIDE);
        }
        for pane in panes.into_iter().flatten() {
            let _ = ShowWindow(pane, if active { SW_HIDE } else { SW_SHOW });
        }
        if active {
            refill_list(results, labels.iter().map(NavRow::label), None, Some(0));
            let _ = ShowWindow(results, SW_SHOW);
        }
    }
}

/// A click or Enter navigates without applying the form.
pub(super) unsafe fn choose(window: HWND) {
    // SAFETY: take a copy of the destination before clearing the edit,
    // which synchronously sends EN_CHANGE and discards all results.
    unsafe {
        let Some(Some(list)) =
            with_state(window, |s| s.search.as_ref().map(|search| search.results))
        else {
            return;
        };
        let index = SendMessageW(list, LB_GETCURSEL, None, None).0.max(0) as usize;
        let Some(Some((edit, hit))) = with_state(window, |s| {
            let search = s.search.as_ref()?;
            let hit = search.hits.get(index)?.clone();
            s.collapsed.clear();
            Some((search.edit, hit))
        }) else {
            return;
        };
        let _ = SetWindowTextW(edit, w!(""));
        settings_event(SettingsEvent::ScopeChanged {
            scope: hit.scope,
            target: Some((hit.page, hit.field)),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{SettingsNavEntry, SettingsNavGroup};

    #[test]
    fn search_matches_labels_options_and_buttons_without_indexing_text_values() {
        let form = SettingsForm {
            title: "Settings".into(),
            apply_enabled: false,
            nav: SettingsNav {
                scopes: vec![SettingsScope {
                    label: "All spaces".into(),
                    glyph: None,
                    icon: None,
                    indent: false,
                    marked: false,
                }],
                search_pages: vec![(0, 0)],
                ..Default::default()
            },
            pages: vec![crate::ui::SettingsPage {
                title: "Folding".into(),
                fields: vec![
                    Field::heading(1, "Behavior"),
                    Field::choice(2, "Open when folded", &["Manual", "Hover"], 0),
                    Field::button(3, "", "Restore defaults"),
                    Field::text(4, "Title", "Private"),
                ],
            }],
        };
        for (query, expected) in [
            ("HOVER fold", 2),
            ("restore behavior", 3),
            ("spaces title", 4),
        ] {
            let hits = matches(&form, query);
            assert_eq!(hits.len(), 1);
            assert_eq!(
                (hits[0].scope, hits[0].page, hits[0].field),
                (0, 0, expected)
            );
        }
        assert!(matches(&form, "Private").is_empty());
    }

    fn group(title: &str, labels: &[&str]) -> SettingsNavGroup {
        SettingsNavGroup {
            title: title.into(),
            entries: labels
                .iter()
                .map(|label| SettingsNavEntry {
                    label: (*label).into(),
                    page: 0,
                    banner: Default::default(),
                })
                .collect(),
        }
    }

    fn nav() -> SettingsNav {
        SettingsNav {
            groups: vec![
                group("Look", &["Appearance", "Labels"]),
                group("Fonts", &["Spaces", "Windows"]),
                group("Plinth", &["General"]),
            ],
            selected: 1,
            ..Default::default()
        }
    }

    fn labels(rows: &[NavRow]) -> Vec<&str> {
        rows.iter().map(NavRow::label).collect()
    }

    fn collapsed(titles: &[&str]) -> Vec<String> {
        titles.iter().map(|title| (*title).to_owned()).collect()
    }

    #[test]
    fn nav_rows_put_a_title_before_each_group() {
        let rows = nav_rows(&nav(), &[]);
        assert_eq!(
            labels(&rows),
            [
                "Look",
                "Appearance",
                "Labels",
                "Fonts",
                "Spaces",
                "Windows",
                "Plinth",
                "General"
            ]
        );
        assert!(!rows[0].is_entry());
        assert!(rows[1].is_entry());
    }

    #[test]
    fn untitled_groups_have_no_title_row_and_are_not_nested() {
        let mut nav = nav();
        nav.groups[0].title.clear();
        let rows = nav_rows(&nav, &[]);
        assert_eq!(labels(&rows)[..3], ["Appearance", "Labels", "Fonts"]);
        assert_eq!(row_entry(&rows, 0), Some(0));
        assert!(matches!(rows[0], NavRow::Entry { nested: false, .. }));
        assert!(matches!(rows[3], NavRow::Entry { nested: true, .. }));
    }

    #[test]
    fn a_collapsed_group_shows_only_its_title_and_keeps_the_entry_numbers() {
        let rows = nav_rows(&nav(), &collapsed(&["Fonts"]));
        assert_eq!(
            labels(&rows),
            ["Look", "Appearance", "Labels", "Fonts", "Plinth", "General"]
        );
        assert!(matches!(
            rows[3],
            NavRow::Title {
                collapsed: true,
                ..
            }
        ));
        assert!(matches!(
            rows[0],
            NavRow::Title {
                collapsed: false,
                ..
            }
        ));
        assert_eq!(row_entry(&rows, 5), Some(4), "General is still entry 4");
        assert_eq!(entry_row(&rows, 4), Some(5));
        assert_eq!(entry_row(&rows, 2), None, "Spaces is hidden");
        // An untitled group cannot collapse.
        let mut untitled = nav();
        untitled.groups[1].title.clear();
        assert_eq!(nav_rows(&untitled, &collapsed(&[""])).len(), 7);
    }

    #[test]
    fn toggling_a_title_flips_it_alone() {
        let once = toggled(&collapsed(&["Look"]), "Fonts");
        assert_eq!(once, ["Look", "Fonts"]);
        assert_eq!(toggled(&once, "Look"), ["Fonts"]);
    }

    #[test]
    fn the_keyboard_steps_over_an_open_title() {
        let rows = nav_rows(&nav(), &[]);
        // Down from Labels onto Fonts: Spaces. Up from Spaces onto Fonts:
        // Labels.
        assert_eq!(title_to_open(&rows, 3, false), None);
        assert_eq!(keyboard_target(&rows, 3, false, None), Some(4));
        assert_eq!(keyboard_target(&rows, 3, true, None), Some(2));
        // Up from Appearance onto the first title turns back.
        assert_eq!(keyboard_target(&rows, 0, true, None), Some(1));
    }

    #[test]
    fn the_keyboard_opens_a_collapsed_group_it_moves_into() {
        let rows = nav_rows(&nav(), &collapsed(&["Fonts"]));
        // Down from Labels onto collapsed Fonts opens it at Spaces.
        assert_eq!(title_to_open(&rows, 3, false), Some("Fonts"));
        let opened = nav_rows(&nav(), &[]);
        assert_eq!(keyboard_target(&opened, 3, false, Some("Fonts")), Some(4));
        // Up from General onto Plinth, under collapsed Fonts, opens Fonts
        // at its last entry, Windows.
        assert_eq!(title_to_open(&rows, 4, true), Some("Fonts"));
        assert_eq!(keyboard_target(&opened, 6, true, Some("Fonts")), Some(5));
    }
}
