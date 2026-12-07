//! ROADMAP D12: does a blur DeskSpace draws itself look and run well enough
//! to replace Windows'? A throwaway check, never shipped: reads each monitor's
//! wallpaper and placement through `IDesktopWallpaper`, blurs it with Direct2D
//! Gaussian blur, adds Acrylic luminosity, tint, and noise, and draws the part
//! under the window.
//!
//! Run it with `cargo run -p deskspace-platform --example own_blur_spike`
//! beside a real Acrylic space. The window is never activated, so it takes no
//! keys; drag anywhere on it to move across wallpapers and monitors, or use:
//!
//! - Ctrl+Alt+Shift+F: fade the whole window out and back (opacity).
//! - Ctrl+Alt+Shift+G: sweep a soft gradient edge down over the blur and back.
//! - Ctrl+Alt+Shift+D: dissolve the blur cell by cell and back.
//! - Ctrl+Alt+Shift+L: toggle dark / light theme.
//! - Ctrl+Alt+Shift+R: reload wallpapers now.
//! - Ctrl+Alt+Shift+T: toggle topmost.
//! - Ctrl+Alt+Shift+Q: quit.

mod placement;
#[cfg(windows)]
mod render;

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    spike::run()
}

#[cfg(windows)]
mod spike {
    use std::cell::RefCell;

    use windows::System::DispatcherQueueController;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions, RO_INIT_SINGLETHREADED, RoInitialize,
    };
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, ReleaseCapture, SetCapture,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, Result, w};

    use super::placement::{TOTAL_TICKS, shown};
    use super::render::{Demo, PaintState, Renderer};

    const LOGICAL_SIZE: (f32, f32) = (480.0, 320.0);
    const TIMER: usize = 1;

    struct DragState {
        start_cursor: POINT,
        start_origin: POINT,
    }

    struct Spike {
        window: HWND,
        state: PaintState,
        drag: Option<DragState>,
        renderer: Renderer,
        _queue: DispatcherQueueController,
    }

    thread_local! {
        static SPIKE: RefCell<Option<Spike>> = const { RefCell::new(None) };
    }

    pub fn run() -> Result<()> {
        // SAFETY: per-monitor DPI awareness and WinRT STA init before window creation.
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            RoInitialize(RO_INIT_SINGLETHREADED)?;
        }
        // SAFETY: initialized options struct on current thread.
        let queue = unsafe {
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            })?
        };
        let window = create_window()?;
        // SAFETY: reading window rect and DPI on a live HWND.
        let (dpi, size) = unsafe {
            let d = GetDpiForWindow(window).max(96);
            let mut wr = RECT::default();
            GetWindowRect(window, &mut wr)?;
            (
                d,
                (
                    (wr.right - wr.left).max(1) as u32,
                    (wr.bottom - wr.top).max(1) as u32,
                ),
            )
        };
        let mut renderer = Renderer::new(window, size)?;
        let _ = renderer.reload_wallpapers();
        let state = PaintState {
            dpi,
            dark: true,
            topmost: false,
            running: None,
        };
        let _ = renderer.paint(window, &state);
        SPIKE.with(|c| {
            *c.borrow_mut() = Some(Spike {
                window,
                state,
                drag: None,
                renderer,
                _queue: queue,
            });
        });
        register_hotkeys(window);
        println!(
            "Own-blur spike running. Drag window to test placement/multi-monitor/DPI.\n\
             Ctrl+Alt+Shift+ F fade, G sweep, D dissolve, L dark/light, R reload, T topmost, Q quit."
        );
        let mut msg = MSG::default();
        // SAFETY: standard message loop; `SPIKE` borrow is never held across GetMessageW/DispatchMessageW.
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }

    fn create_window() -> Result<HWND> {
        // SAFETY: registering class and creating an unactivated tool popup window.
        unsafe {
            let inst = GetModuleHandleW(None)?;
            let class = w!("DeskSpaceOwnBlurSpike");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: inst.into(),
                lpszClassName: class,
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                class,
                w!("Own-blur spike"),
                WS_POPUP | WS_VISIBLE,
                200,
                200,
                LOGICAL_SIZE.0 as i32,
                LOGICAL_SIZE.1 as i32,
                None,
                None,
                Some(inst.into()),
                None,
            )?;
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_BOTTOM),
                0,
                0,
                (LOGICAL_SIZE.0 * scale).round() as i32,
                (LOGICAL_SIZE.1 * scale).round() as i32,
                SWP_NOMOVE | SWP_NOACTIVATE,
            );
            Ok(hwnd)
        }
    }

    fn register_hotkeys(window: HWND) {
        let mods = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        for key in *b"FGDLRTQ" {
            // SAFETY: registering hotkeys owned by `window`.
            if unsafe { RegisterHotKey(Some(window), i32::from(key), mods, u32::from(key)) }
                .is_err()
            {
                println!("Ctrl+Alt+Shift+{} is taken by another app", key as char);
            }
        }
    }

    fn repaint(spike: &mut Spike) {
        let _ = spike.renderer.paint(spike.window, &spike.state);
    }

    fn on_hotkey(key: u8) {
        enum Action {
            None,
            SetTopmost(HWND, bool),
            StartTimer(HWND),
            Quit,
        }
        let action = SPIKE.with(|cell| {
            let mut guard = cell.borrow_mut();
            let Some(spike) = guard.as_mut() else {
                return Action::None;
            };
            match key {
                b'F' | b'G' | b'D' => {
                    let demo = match key {
                        b'F' => Demo::Fade,
                        b'G' => Demo::Sweep,
                        _ => Demo::Dissolve,
                    };
                    let _ = spike.renderer.set_opacity(1.0);
                    spike.state.running = Some((demo, 0));
                    Action::StartTimer(spike.window)
                }
                b'L' => {
                    spike.state.dark = !spike.state.dark;
                    repaint(spike);
                    Action::None
                }
                b'R' => {
                    let _ = spike.renderer.reload_wallpapers();
                    repaint(spike);
                    Action::None
                }
                b'T' => {
                    spike.state.topmost = !spike.state.topmost;
                    Action::SetTopmost(spike.window, spike.state.topmost)
                }
                b'Q' => Action::Quit,
                _ => Action::None,
            }
        });
        match action {
            Action::None => {}
            Action::SetTopmost(hwnd, topmost) => {
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                // SAFETY: re-ordering our own window after releasing `SPIKE` borrow.
                unsafe {
                    if topmost {
                        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
                    } else {
                        let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
                        let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
                    }
                }
                SPIKE.with(|c| {
                    if let Some(s) = c.borrow_mut().as_mut() {
                        repaint(s);
                    }
                });
            }
            // SAFETY: starting animation timer on our own window.
            Action::StartTimer(hwnd) => unsafe {
                let _ = SetTimer(Some(hwnd), TIMER, 16, None);
            },
            // SAFETY: ending our own message loop.
            Action::Quit => unsafe { PostQuitMessage(0) },
        }
    }

    fn on_timer() {
        SPIKE.with(|cell| {
            let mut guard = cell.borrow_mut();
            let Some(spike) = guard.as_mut() else {
                return;
            };
            let Some((demo, tick)) = spike.state.running else {
                return;
            };
            match demo {
                Demo::Fade => {
                    let _ = spike.renderer.set_opacity(shown(tick));
                }
                Demo::Sweep | Demo::Dissolve => repaint(spike),
            }
            if tick >= TOTAL_TICKS {
                spike.state.running = None;
                let _ = spike.renderer.set_opacity(1.0);
                repaint(spike);
                // SAFETY: killing our own window's animation timer.
                unsafe {
                    let _ = KillTimer(Some(spike.window), TIMER);
                }
            } else {
                spike.state.running = Some((demo, tick + 1));
            }
        });
    }

    fn desktop_icon_host() -> Option<HWND> {
        // SAFETY: read-only window lookups; no messages are sent.
        unsafe {
            let shell = GetShellWindow();
            let shell = if !shell.is_invalid() {
                Some(shell)
            } else {
                FindWindowW(w!("Progman"), PCWSTR::null())
                    .ok()
                    .filter(|hwnd| !hwnd.is_invalid())
            };
            let has_def_view = |parent: HWND| {
                FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), PCWSTR::null())
                    .is_ok_and(|view| !view.is_invalid())
            };
            if let Some(shell) = shell
                && has_def_view(shell)
            {
                return Some(shell);
            }
            let mut current = None;
            while let Ok(worker) = FindWindowExW(None, current, w!("WorkerW"), PCWSTR::null()) {
                if worker.is_invalid() {
                    break;
                }
                if has_def_view(worker) {
                    return Some(worker);
                }
                current = Some(worker);
            }
            shell
        }
    }

    fn window_above(window: HWND) -> Option<HWND> {
        // SAFETY: plain z-order and style queries; neither sends a message.
        unsafe {
            let above = GetWindow(window, GW_HWNDPREV).ok()?;
            let style = WINDOW_EX_STYLE(GetWindowLongW(above, GWL_EXSTYLE) as u32);
            (!style.contains(WS_EX_TOPMOST)).then_some(above)
        }
    }

    unsafe fn on_window_pos_changing(window: HWND, lparam: LPARAM) {
        if SPIKE.with(|c| c.borrow().as_ref().is_some_and(|s| s.state.topmost)) {
            return;
        }
        // SAFETY: for WM_WINDOWPOSCHANGING lParam is null or a live WINDOWPOS the
        // system lets us edit.
        unsafe {
            let pos = lparam.0 as *mut WINDOWPOS;
            if pos.is_null() || (*pos).flags.contains(SWP_NOZORDER) {
                return;
            }
            let floor = desktop_icon_host();
            let above_floor = floor.and_then(window_above);
            match (floor, above_floor) {
                (None, _) => (*pos).hwndInsertAfter = HWND_BOTTOM,
                (Some(f), _) if f == window => (*pos).hwndInsertAfter = HWND_BOTTOM,
                (Some(_), Some(above)) if above == window => (*pos).flags |= SWP_NOZORDER,
                (Some(_), Some(above)) => (*pos).hwndInsertAfter = above,
                (Some(_), None) => (*pos).hwndInsertAfter = HWND_TOP,
            }
        }
    }

    unsafe extern "system" fn wndproc(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_WINDOWPOSCHANGING => {
                // SAFETY: `lparam` is the system's `WINDOWPOS` for `WM_WINDOWPOSCHANGING`.
                unsafe { on_window_pos_changing(window, lparam) };
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let (mut cursor, mut rect) = (POINT::default(), RECT::default());
                // SAFETY: reading cursor/window rect and capturing mouse on own HWND.
                unsafe {
                    let _ = GetCursorPos(&mut cursor);
                    let _ = GetWindowRect(window, &mut rect);
                    SetCapture(window);
                }
                SPIKE.with(|c| {
                    if let Some(s) = c.borrow_mut().as_mut() {
                        s.drag = Some(DragState {
                            start_cursor: cursor,
                            start_origin: POINT {
                                x: rect.left,
                                y: rect.top,
                            },
                        });
                    }
                });
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let target = SPIKE.with(|c| {
                    c.borrow()
                        .as_ref()
                        .and_then(|s| s.drag.as_ref().map(|d| (d.start_cursor, d.start_origin)))
                });
                if let Some((sc, so)) = target {
                    let mut cursor = POINT::default();
                    // SAFETY: moving own window with no `SPIKE` borrow held.
                    unsafe {
                        if GetCursorPos(&mut cursor).is_ok() {
                            let _ = SetWindowPos(
                                window,
                                None,
                                so.x + (cursor.x - sc.x),
                                so.y + (cursor.y - sc.y),
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                            );
                        }
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                let was = SPIKE.with(|c| {
                    c.borrow_mut()
                        .as_mut()
                        .and_then(|s| s.drag.take())
                        .is_some()
                });
                if was && message == WM_LBUTTONUP {
                    // SAFETY: releasing mouse capture acquired on `WM_LBUTTONDOWN`.
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                }
                LRESULT(0)
            }
            WM_WINDOWPOSCHANGED => {
                SPIKE.with(|c| {
                    if let Some(s) = c.borrow_mut().as_mut() {
                        repaint(s);
                    }
                });
                // SAFETY: default handling keeps standard WM_MOVE/WM_SIZE generation.
                unsafe { DefWindowProcW(window, message, wparam, lparam) }
            }
            WM_DPICHANGED => {
                let new_dpi = (wparam.0 & 0xFFFF) as u32;
                // SAFETY: `lparam` points to Windows' suggested `RECT` for `WM_DPICHANGED`.
                let r = unsafe { *(lparam.0 as *const RECT) };
                SPIKE.with(|c| {
                    if let Some(s) = c.borrow_mut().as_mut() {
                        s.state.dpi = new_dpi.max(96);
                    }
                });
                // SAFETY: applying Windows' suggested rect after releasing `SPIKE` borrow.
                unsafe {
                    let _ = SetWindowPos(
                        window,
                        None,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                LRESULT(0)
            }
            WM_SETTINGCHANGE if wparam.0 == SPI_SETDESKWALLPAPER.0 as usize => {
                SPIKE.with(|c| {
                    if let Some(s) = c.borrow_mut().as_mut() {
                        let _ = s.renderer.reload_wallpapers();
                        repaint(s);
                    }
                });
                LRESULT(0)
            }
            WM_DISPLAYCHANGE => {
                SPIKE.with(|c| {
                    if let Some(s) = c.borrow_mut().as_mut() {
                        let _ = s.renderer.reload_wallpapers();
                        repaint(s);
                    }
                });
                LRESULT(0)
            }
            WM_HOTKEY => {
                on_hotkey(wparam.0 as u8);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER => {
                on_timer();
                LRESULT(0)
            }
            WM_DESTROY => {
                // SAFETY: ending our own message loop.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            // SAFETY: default handling for everything else.
            _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
        }
    }
}
