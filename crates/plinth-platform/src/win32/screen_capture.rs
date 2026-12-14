//! Keeping a space out of screenshots and screen shares (ROADMAP D34, F-98):
//! Windows still shows an excluded window on screen, but leaves it out of
//! what a capture sees. A space window follows its scene's
//! `exclude_capture`, and the windows drawn beside it (its shadow, an
//! animation's overlay) copy the space window's setting when they are made.
//! https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowDisplayAffinity, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    WINDOW_DISPLAY_AFFINITY,
};

/// Keeps `hwnd` out of captures while `excluded`, or lets them see it again;
/// a window already set so is left alone. Windows refuses it for a child
/// window (a desktop-hosted space), and Windows 10 before version 2004 has
/// no exclusion: such a window stays in captures.
pub(crate) fn set_excluded(hwnd: HWND, excluded: bool) {
    let wanted = if excluded {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    apply(hwnd, wanted);
}

/// Gives `hwnd` the capture setting of `owner`, the space window it is drawn
/// beside.
pub(crate) fn follow(hwnd: HWND, owner: HWND) {
    apply(hwnd, affinity(owner));
}

/// `hwnd`'s setting, or `WDA_NONE` when Windows cannot say.
fn affinity(hwnd: HWND) -> WINDOW_DISPLAY_AFFINITY {
    let mut affinity = WDA_NONE.0;
    // SAFETY: a query on a window of this process; `affinity` outlives it.
    match unsafe { GetWindowDisplayAffinity(hwnd, &mut affinity) } {
        Ok(()) => WINDOW_DISPLAY_AFFINITY(affinity),
        Err(_) => WDA_NONE,
    }
}

fn apply(hwnd: HWND, wanted: WINDOW_DISPLAY_AFFINITY) {
    if affinity(hwnd) == wanted {
        return;
    }
    // SAFETY: `hwnd` is a live window of this process.
    if let Err(error) = unsafe { SetWindowDisplayAffinity(hwnd, wanted) } {
        tracing::debug!(%error, "capture exclusion not changed");
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
    };
    use windows::core::w;

    use super::*;

    fn popup() -> HWND {
        // SAFETY: a hidden window on this thread, destroyed by the caller.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!("capture test"),
                WS_POPUP,
                -30000,
                -30000,
                100,
                100,
                None,
                None,
                None,
                None,
            )
        }
        .expect("a test window")
    }

    #[test]
    fn a_window_leaves_captures_and_its_companions_follow_it() {
        let (space, shadow) = (popup(), popup());
        set_excluded(space, true);
        assert_eq!(affinity(space), WDA_EXCLUDEFROMCAPTURE);
        follow(shadow, space);
        assert_eq!(
            affinity(shadow),
            WDA_EXCLUDEFROMCAPTURE,
            "made while excluded"
        );

        set_excluded(space, false);
        assert_eq!(affinity(space), WDA_NONE);
        follow(shadow, space);
        assert_eq!(affinity(shadow), WDA_NONE);
        set_excluded(space, false);
        assert_eq!(
            affinity(space),
            WDA_NONE,
            "setting it again changes nothing"
        );
        // SAFETY: both windows were made on this thread above.
        unsafe {
            let _ = DestroyWindow(shadow);
            let _ = DestroyWindow(space);
        }
    }
}
