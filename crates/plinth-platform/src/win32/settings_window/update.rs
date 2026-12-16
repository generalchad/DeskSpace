//! Refreshes an open settings window in place from a new SettingsForm.

use super::commands::{show_page, window_text};
use super::header::sync_header;
use super::nav::{NavRow, entry_row, nav_rows, refill_list};
use super::*;
use windows::Win32::UI::WindowsAndMessaging::CB_RESETCONTENT;

/// Selects `row` in a rail list, or nothing for `None` (an entry inside a
/// collapsed group). Edits arrive on every slider tick; touching the list
/// only when it changed keeps it from repainting each time.
unsafe fn sync_selection(list: HWND, row: Option<usize>) {
    // -1 (usize::MAX) is "no selection" to LB_SETCURSEL and LB_GETCURSEL.
    let row = row.unwrap_or(usize::MAX);
    // SAFETY: `list` is a live list box of the settings window.
    unsafe {
        let current = SendMessageW(list, LB_GETCURSEL, None, None).0;
        if current != row as isize {
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None);
            let _ = InvalidateRect(Some(list), None, false);
        }
    }
}

/// Enables or disables a field's input control and repaints its labels,
/// which take their color from the field's enabled state.
pub(super) unsafe fn apply_enabled(controls: &FieldControls, enabled: bool) {
    // SAFETY: the handles are live controls of the settings window.
    unsafe {
        if let Some(main) = controls.main {
            let _ = EnableWindow(main, enabled);
        }
        if let Some(edit) = controls.value_edit {
            let _ = EnableWindow(edit, enabled);
        }
        for label in controls.labels() {
            let _ = InvalidateRect(Some(label), None, true);
        }
    }
}

/// An edit the window must make to a control, collected under the state
/// borrow and applied after it, because control messages can re-enter
/// `wndproc` (for example SetWindowText raises EN_CHANGE).
pub(super) enum Update {
    /// The field's main control, an optional value edit, and its labels (see
    /// `apply_enabled`).
    Enable(Option<HWND>, Option<HWND>, Vec<HWND>, bool),
    Text(HWND, String),
    Choice(HWND, usize),
    /// A drop-down whose list changed, and its new selection.
    Options(HWND, Vec<String>, usize),
    Check(HWND, bool),
    Slider(HWND, i32),
    Repaint(HWND),
}

/// The controls to update after a plan is made, collected so no state borrow
/// is held while control messages run.
struct UpdatePlan {
    updates: Vec<Update>,
    apply: Option<HWND>,
    rail: Option<(HWND, Vec<NavRow>, bool, Option<usize>)>,
    page: Option<usize>,
    pages: Vec<HWND>,
    scopes: Option<(HWND, Vec<SettingsScope>, bool, usize)>,
    /// Whether the lines above the page changed.
    header: bool,
}

/// Refreshes control values, labels, and enabled state from `form`. Returns
/// false when `form` has a different shape and the window must be rebuilt.
/// The panes, the header, and the shown page are touched only when they
/// change, because a slider drag sends an update per tick.
pub(crate) fn update(hwnd: HWND, form: &SettingsForm) -> bool {
    // SAFETY: `plan_update` only borrows the window's state and handles.
    let Some(plan) = (unsafe { plan_update(hwnd, form) }) else {
        return false;
    };
    // SAFETY: every handle in the plan is a live control of this window.
    unsafe {
        // An icon arriving or a renamed space can rebuild a hidden list.
        // Keep search destinations and list visibility in sync with the form.
        let rebuilt = plan
            .rail
            .as_ref()
            .is_some_and(|(_, _, rebuild, _)| *rebuild)
            || plan
                .scopes
                .as_ref()
                .is_some_and(|(_, _, rebuild, _)| *rebuild);
        update_pages(plan.updates, plan.apply, form);
        update_panes(hwnd, plan.rail, plan.page, plan.pages, plan.scopes);
        if plan.header {
            sync_header(hwnd);
        }
        with_state(hwnd, |state| state.updating = false);
        if rebuilt
            && let Some(Some(edit)) =
                with_state(hwnd, |s| s.search.as_ref().map(|search| search.edit))
            && !commands::window_text(edit).trim().is_empty()
        {
            nav::filter(hwnd);
        }
    }
    true
}

/// Collects the changes `form` makes, or `None` when the window must be
/// rebuilt because its shape changed.
unsafe fn plan_update(hwnd: HWND, form: &SettingsForm) -> Option<UpdatePlan> {
    // SAFETY: the borrow only reads/writes state and creates brushes; control
    // messages are sent after it ends.
    unsafe {
        with_state(hwnd, |state| {
            if !state.form.same_shape(form) {
                return None;
            }
            let mut updates = Vec::new();
            for ((old, controls), new) in state
                .fields
                .iter_mut()
                .zip(form.pages.iter().flat_map(|page| page.fields.iter()))
            {
                plan_field(old, controls, new, &mut updates);
                *old = new.clone();
            }
            let new_rows = nav_rows(&form.nav, &state.collapsed);
            let rebuild = state.nav_rows != new_rows;
            let selected_row = entry_row(&new_rows, form.nav.selected);
            let page = form.nav.page_of(form.nav.selected);
            let old_page = state.form.nav.page_of(state.form.nav.selected);
            // Re-showing the same page on every edit would hide and show the
            // pages for nothing.
            let page = page.filter(|page| rebuild || Some(*page) != old_page);
            let new_scopes = form.nav.scopes.clone();
            let scopes = state.scopes_list.map(|list| {
                let rebuild = state.scope_rows != new_scopes;
                let selected = form.nav.selected_scope;
                (list, new_scopes.clone(), rebuild, selected)
            });
            let old_nav = &state.form.nav;
            let header = old_nav.header != form.nav.header
                || old_nav.selected_entry() != form.nav.selected_entry();
            state.nav_rows = new_rows.clone();
            if state.scope_rows != new_scopes {
                state.scope_tip_row = None;
            }
            state.scope_rows = new_scopes;
            state.form = form.clone();
            state.updating = true;
            let rail = state
                .list
                .map(|list| (list, new_rows, rebuild, selected_row));
            Some(UpdatePlan {
                updates,
                apply: state.apply,
                rail,
                page,
                pages: state.pages.clone(),
                scopes,
                header,
            })
        })
        .flatten()
    }
}

/// Applies the planned field updates and the Apply button's state.
unsafe fn update_pages(updates: Vec<Update>, apply: Option<HWND>, form: &SettingsForm) {
    // SAFETY: every handle is a live control of this window.
    unsafe {
        for update in updates {
            match update {
                Update::Enable(main, edit, labels, enabled) => {
                    if let Some(main) = main {
                        let _ = EnableWindow(main, enabled);
                    }
                    if let Some(edit) = edit {
                        let _ = EnableWindow(edit, enabled);
                    }
                    for label in labels {
                        let _ = InvalidateRect(Some(label), None, true);
                    }
                }
                Update::Text(control, text) => {
                    if window_text(control) != text {
                        let text = wide(&text);
                        let _ = SetWindowTextW(control, PCWSTR(text.as_ptr()));
                    }
                }
                Update::Choice(control, index) => {
                    if SendMessageW(control, CB_GETCURSEL, None, None).0 != index as isize {
                        SendMessageW(control, CB_SETCURSEL, Some(WPARAM(index)), None);
                    }
                }
                Update::Options(control, options, index) => {
                    SendMessageW(control, CB_RESETCONTENT, None, None);
                    for option in options {
                        let text = wide(&option);
                        SendMessageW(
                            control,
                            CB_ADDSTRING,
                            None,
                            Some(LPARAM(text.as_ptr() as isize)),
                        );
                    }
                    SendMessageW(control, CB_SETCURSEL, Some(WPARAM(index)), None);
                }
                Update::Check(control, on) => {
                    SendMessageW(control, BM_SETCHECK, Some(WPARAM(on as usize)), None);
                }
                Update::Slider(control, value) => {
                    SendMessageW(
                        control,
                        TBM_SETPOS,
                        Some(WPARAM(1)),
                        Some(LPARAM(value as isize)),
                    );
                }
                Update::Repaint(control) => {
                    let _ = InvalidateRect(Some(control), None, true);
                }
            }
        }
        if let Some(apply) = apply {
            let _ = EnableWindow(apply, form.apply_enabled);
        }
    }
}

/// Rebuilds or selects the rail and scopes pane, and shows the named page.
unsafe fn update_panes(
    settings: HWND,
    rail: Option<(HWND, Vec<NavRow>, bool, Option<usize>)>,
    page: Option<usize>,
    pages: Vec<HWND>,
    scopes: Option<(HWND, Vec<SettingsScope>, bool, usize)>,
) {
    // SAFETY: every handle is a live control of this window.
    unsafe {
        if let Some((list, rows, rebuild, selected_row)) = rail {
            if rebuild {
                refill_list(list, rows.iter().map(NavRow::label), selected_row, None);
            } else {
                sync_selection(list, selected_row);
            }
            if let Some(page) = page {
                show_page(settings, &pages, page);
            }
        }
        if let Some((list, scopes, rebuild, selected)) = scopes {
            if rebuild {
                refill_list(
                    list,
                    scopes.iter().map(|scope| scope.label.as_str()),
                    Some(selected),
                    None,
                );
            } else {
                sync_selection(list, Some(selected));
            }
        }
    }
}

fn plan_field(old: &Field, controls: &mut FieldControls, new: &Field, updates: &mut Vec<Update>) {
    if old.enabled != new.enabled {
        updates.push(Update::Enable(
            controls.main,
            controls.value_edit,
            controls.labels(),
            new.enabled,
        ));
    }
    if old.label != new.label {
        let target = match new.kind {
            FieldKind::Toggle { .. } => controls.main,
            _ => controls.label,
        };
        if let Some(target) = target {
            updates.push(Update::Text(target, new.label.clone()));
        }
    }
    let Some(main) = controls.main else {
        return;
    };
    match (&old.kind, &new.kind) {
        // A font's list holds its current size or family when no preset
        // does, so it can change with the value; an index alone would then
        // name another option.
        (
            FieldKind::Choice { options: a, .. },
            FieldKind::Choice {
                options: b,
                selected,
            },
        ) if a != b => {
            updates.push(Update::Options(main, b.clone(), *selected));
        }
        (FieldKind::Choice { selected: a, .. }, FieldKind::Choice { selected: b, .. })
            if a != b =>
        {
            updates.push(Update::Choice(main, *b));
        }
        (FieldKind::Toggle { on: a }, FieldKind::Toggle { on: b }) if a != b => {
            updates.push(Update::Check(main, *b));
        }
        (
            FieldKind::Slider { value: a, .. },
            FieldKind::Slider {
                value: b, suffix, ..
            },
        ) if a != b => {
            updates.push(Update::Slider(main, *b));
            if let Some(edit) = controls.value_edit {
                updates.push(Update::Text(edit, b.to_string()));
            } else if let Some(text) = controls.value_text {
                updates.push(Update::Text(text, format!("{b}{suffix}")));
            }
        }
        (FieldKind::Color { color: a }, FieldKind::Color { color: b }) if a != b => {
            set_swatch(controls, *b, updates);
        }
        (FieldKind::Text { value: a, .. }, FieldKind::Text { value: b, .. }) if a != b => {
            updates.push(Update::Text(main, b.clone()));
        }
        (FieldKind::Button { caption: a }, FieldKind::Button { caption: b }) if a != b => {
            updates.push(Update::Text(main, b.clone()));
        }
        // The preview paints from the field, which the caller replaces with
        // the new one, so a repaint shows the change.
        (FieldKind::SpacePreview(a), FieldKind::SpacePreview(b)) if a != b => {
            updates.push(Update::Repaint(main));
        }
        _ => {}
    }
}

pub(super) fn set_swatch(controls: &mut FieldControls, color: Color, updates: &mut Vec<Update>) {
    if let Some(swatch) = controls.swatch {
        updates.push(Update::Repaint(swatch));
    }
    if let Some(text) = controls.value_text {
        updates.push(Update::Text(text, color.to_rgb_hex()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{
        SettingsBanner, SettingsHeader, SettingsNavEntry, SettingsNavGroup, SettingsPage,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    use windows::Win32::Graphics::Gdi::{UpdateWindow, ValidateRect};
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        IsWindowVisible, LB_GETCOUNT, SW_SHOWNOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };

    const TEST_PAINT_WATCH: usize = 99;

    struct TestWindow(HWND);

    impl Drop for TestWindow {
        fn drop(&mut self) {
            // SAFETY: owns the live test window created below.
            unsafe {
                let _ = DestroyWindow(self.0);
            }
        }
    }

    unsafe extern "system" fn count_paints(
        control: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        id: usize,
        data: usize,
    ) -> LRESULT {
        // SAFETY: `data` points to an `AtomicUsize` on the test stack that
        // outlives `TestWindow`, and the subclass removes itself in `WM_NCDESTROY`.
        unsafe {
            if message == WM_PAINT && data != 0 {
                let counter = &*(data as *const AtomicUsize);
                counter.fetch_add(1, Ordering::Relaxed);
            }
            if message == WM_NCDESTROY {
                let _ = RemoveWindowSubclass(control, Some(count_paints), id);
            }
            DefSubclassProc(control, message, wparam, lparam)
        }
    }

    fn test_form(selected_scope: usize) -> SettingsForm {
        let scopes = vec![
            SettingsScope {
                label: "Plinth".into(),
                glyph: None,
                icon: None,
                indent: false,
                marked: false,
            },
            SettingsScope {
                label: "All spaces".into(),
                glyph: None,
                icon: None,
                indent: false,
                marked: false,
            },
        ];
        let (groups, header_title) = if selected_scope == 0 {
            (
                vec![SettingsNavGroup {
                    title: String::new(),
                    entries: vec![SettingsNavEntry {
                        label: "General".into(),
                        page: 1,
                        banner: SettingsBanner {
                            text: "These settings are for Plinth itself.".into(),
                            button: None,
                        },
                    }],
                }],
                "Plinth",
            )
        } else {
            (
                vec![SettingsNavGroup {
                    title: "Look".into(),
                    entries: vec![
                        SettingsNavEntry {
                            label: "Theme & colors".into(),
                            page: 0,
                            banner: SettingsBanner {
                                text: "Spaces follow this look.".into(),
                                button: None,
                            },
                        },
                        SettingsNavEntry {
                            label: "Background".into(),
                            page: 1,
                            banner: SettingsBanner {
                                text: "Spaces follow this look.".into(),
                                button: None,
                            },
                        },
                    ],
                }],
                "All spaces",
            )
        };
        SettingsForm {
            title: "Plinth Settings".into(),
            pages: vec![
                SettingsPage {
                    title: "Theme & colors".into(),
                    fields: vec![Field::toggle(1, "Use custom colors", false)],
                },
                SettingsPage {
                    title: "General".into(),
                    fields: vec![Field::toggle(2, "Start with Windows", false)],
                },
            ],
            apply_enabled: false,
            nav: SettingsNav {
                search_pages: vec![(0, 1), (1, 0)],
                scopes,
                selected_scope,
                groups,
                selected: 0,
                header: Some(SettingsHeader {
                    title: header_title.into(),
                    button: None,
                    button_tip: String::new(),
                    icon: None,
                    renamable: false,
                }),
            },
        }
    }

    /// Creates a real off-screen settings window without stealing focus.
    unsafe fn create_test_window(form: &SettingsForm) -> TestWindow {
        // SAFETY: Win32 window creation on the test thread; ownership passes to
        // `WM_NCCREATE` and `TestWindow::drop` destroys the window.
        unsafe {
            let instance = window_class::instance().expect("module instance");
            ensure_classes().expect("settings classes");
            let mut state = SettingsState {
                form: form.clone(),
                fields: Vec::new(),
                roles: Vec::new(),
                cards: Vec::new(),
                pages: Vec::new(),
                scrolls: Vec::new(),
                list: None,
                nav_rows: Vec::new(),
                collapsed: Vec::new(),
                search: None,
                scopes_list: None,
                scope_rows: Vec::new(),
                scope_tip_row: None,
                scope_tip_text: Vec::new(),
                header: header::HeaderControls::default(),
                header_layout: header::HeaderLayout::default(),
                title_motion: None,
                glyphs: crate::win32::glyphs::GlyphCache::new(),
                dividers: Vec::new(),
                apply: None,
                font: HFONT::default(),
                heading_font: HFONT::default(),
                strong_font: HFONT::default(),
                glyph_font: HFONT::default(),
                dpi: 0,
                command_bar_top: 0,
                updating: true,
                last_focus: HWND::default(),
                renaming: false,
                colors: UiColors::for_system(false),
                body_brush: HBRUSH::default(),
                card_brush: HBRUSH::default(),
                command_bar_brush: HBRUSH::default(),
                accent_brush: HBRUSH::default(),
                icons: WindowIcons::default(),
            };
            state.set_colors(UiColors::for_system(false));
            let state = Box::into_raw(Box::new(state));
            let title = wide(&form.title);
            let hwnd = CreateWindowExW(
                WS_EX_CONTROLPARENT,
                CLASS_NAME,
                PCWSTR(title.as_ptr()),
                window_style(),
                -32000,
                -32000,
                100,
                100,
                None,
                None,
                Some(instance),
                Some(state as *const core::ffi::c_void),
            )
            .expect("settings test window");
            build::build(hwnd, form).expect("build settings test window");
            let _ = SetWindowPos(
                hwnd,
                None,
                -32000,
                -32000,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            TestWindow(hwnd)
        }
    }

    #[test]
    fn search_replaces_both_lists_and_clearing_keeps_the_original_selection() {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_DOWN;
        use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_KEYDOWN};

        // SAFETY: the off-screen window and its child controls live on this thread.
        unsafe {
            let form = test_form(0);
            let window = create_test_window(&form);
            let (edit, results, scopes, rail) = with_state(window.0, |s| {
                let search = s.search.as_ref().unwrap();
                (
                    search.edit,
                    search.results,
                    s.scopes_list.unwrap(),
                    s.list.unwrap(),
                )
            })
            .unwrap();
            SetWindowTextW(edit, w!("COLORS spaces")).unwrap();
            let mut refreshed = form.clone();
            refreshed.nav.scopes[0].label = "Plinth app".into();
            assert!(update(window.0, &refreshed));
            assert!(IsWindowVisible(results).as_bool());
            assert!(!IsWindowVisible(scopes).as_bool());
            assert!(!IsWindowVisible(rail).as_bool());
            assert_eq!(SendMessageW(results, LB_GETCOUNT, None, None).0, 1);
            let down = MSG {
                hwnd: edit,
                message: WM_KEYDOWN,
                wParam: WPARAM(VK_DOWN.0.into()),
                ..Default::default()
            };
            assert!(on_page_key(window.0, &down));
            assert_eq!(SendMessageW(results, LB_GETCURSEL, None, None).0, 0);
            SetWindowTextW(edit, w!("")).unwrap();
            assert!(!IsWindowVisible(results).as_bool());
            for pane in [scopes, rail] {
                assert!(IsWindowVisible(pane).as_bool());
                assert_eq!(SendMessageW(pane, LB_GETCURSEL, None, None).0, 0);
            }
        }
    }

    #[test]
    fn wheel_steps_a_closed_choice_one_item_per_notch_without_focus() {
        use windows::Win32::UI::WindowsAndMessaging::WHEEL_DELTA;

        let mut form = test_form(1);
        form.pages[0].fields = vec![Field::choice(1, "Theme", &["A", "B", "C"], 1)];
        // SAFETY: the test window owns the combo on this thread. Release the
        // state borrow before sending messages that can notify its parent.
        unsafe {
            let window = create_test_window(&form);
            let combo = with_state(window.0, |state| state.fields[0].1.main)
                .flatten()
                .expect("choice control");
            let up = WHEEL_DELTA as i16;
            for (delta, expected) in [(-up, 2), (-up, 2), (up, 1), (up, 0), (up, 0)] {
                let wheel = WPARAM((delta as u16 as usize) << 16);
                SendMessageW(combo, WM_MOUSEWHEEL, Some(wheel), None);
                assert_eq!(SendMessageW(combo, CB_GETCURSEL, None, None).0, expected);
            }
        }
    }

    #[test]
    fn scope_switch_repaints_categories_rail_and_header_title() {
        let initial = test_form(1);
        let plinth = test_form(0);
        let list_paints = AtomicUsize::new(0);
        let title_paints = AtomicUsize::new(0);
        // SAFETY: `window` is a live test settings window owned by this thread,
        // and both counters outlive `window`.
        unsafe {
            let window = create_test_window(&initial);
            let (list, scopes_list, title, pages) = with_state(window.0, |state| {
                (
                    state.list.expect("categories list"),
                    state.scopes_list.expect("scopes list"),
                    state.header.title.expect("header title"),
                    state.pages.clone(),
                )
            })
            .expect("window state");
            let _ = SetWindowSubclass(
                list,
                Some(count_paints),
                TEST_PAINT_WATCH,
                (&raw const list_paints) as usize,
            );
            let _ = SetWindowSubclass(
                title,
                Some(count_paints),
                TEST_PAINT_WATCH,
                (&raw const title_paints) as usize,
            );
            for each in [window.0, list, scopes_list, title, pages[0], pages[1]] {
                let _ = ValidateRect(Some(each), None);
            }
            list_paints.store(0, Ordering::Relaxed);
            title_paints.store(0, Ordering::Relaxed);

            assert!(update(window.0, &plinth));
            let _ = UpdateWindow(list);
            let _ = UpdateWindow(title);

            assert!(!IsWindowVisible(pages[0]).as_bool());
            assert!(IsWindowVisible(pages[1]).as_bool());
            assert_eq!(SendMessageW(list, LB_GETCOUNT, None, None).0, 1);
            assert!(list_paints.load(Ordering::Relaxed) >= 1);
            assert!(title_paints.load(Ordering::Relaxed) >= 1);
            assert_eq!(window_text(title), "Plinth \u{203A} General");
        }
    }

    #[test]
    fn page_switch_does_not_discard_pending_sibling_invalidations() {
        let initial = test_form(1);
        let list_paints = AtomicUsize::new(0);
        // SAFETY: `window` is a live test settings window owned by this thread,
        // and `list_paints` outlives `window`.
        unsafe {
            let window = create_test_window(&initial);
            let (list, pages) = with_state(window.0, |state| {
                (state.list.expect("categories list"), state.pages.clone())
            })
            .expect("window state");
            let _ = SetWindowSubclass(
                list,
                Some(count_paints),
                TEST_PAINT_WATCH,
                (&raw const list_paints) as usize,
            );
            for each in [window.0, list, pages[0], pages[1]] {
                let _ = ValidateRect(Some(each), None);
            }
            list_paints.store(0, Ordering::Relaxed);
            let _ = InvalidateRect(Some(list), None, true);

            show_page(window.0, &pages, 1);
            let _ = UpdateWindow(list);

            assert!(!IsWindowVisible(pages[0]).as_bool());
            assert!(IsWindowVisible(pages[1]).as_bool());
            assert!(list_paints.load(Ordering::Relaxed) >= 1);
        }
    }
}
