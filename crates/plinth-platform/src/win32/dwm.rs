//! Windows 11 window chrome for spaces: blurred material behind the client
//! area, rounded corners, dark mode, and border color.
//!
//! The material is applied with the accent policy
//! (`SetWindowCompositionAttribute`), not `DWMWA_SYSTEMBACKDROP_TYPE`. The
//! documented system backdrops only render while a window is active and fall
//! back to a flat color otherwise; spaces are never activated, so they showed
//! no transparency at all. The accent policy is undocumented but has been
//! stable since Windows 10 1803 and blurs regardless of activation.
//!
//! On Windows 11 spaces usually get their blur from composition instead
//! (`composition`, `Material::Composition`); the frame attributes here apply
//! either way.
//!
//! Every attribute is best-effort: on builds that lack one, the space keeps
//! its translucent tint without blur or rounding.

use std::sync::OnceLock;

use plinth_core::theme::Backdrop;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW,
    DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE, DWMWA_EXCLUDED_FROM_PEEK,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWCP_ROUNDSMALL,
    DWMWINDOWATTRIBUTE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Controls::MARGINS;
use windows::core::{BOOL, s, w};

use crate::render::SpaceStyle;

/// `WINDOWCOMPOSITIONATTRIB::WCA_ACCENT_POLICY` and the `ACCENT_STATE` values
/// used with it. Not in the Windows SDK headers.
const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_DISABLED: u32 = 0;
const ACCENT_ENABLE_TRANSPARENTGRADIENT: u32 = 2;
const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
/// Acrylic needs a non-zero gradient alpha; at zero some builds stop drawing
/// the material. The visible tint is painted by the space itself, so this is
/// the faintest possible tint (0xAABBGGRR).
const ACRYLIC_GRADIENT: u32 = 0x0100_0000;
/// Accent flag that makes the gradient states use `gradient_color`; without
/// it the transparent gradient is filled with the Windows accent color.
const ACCENT_FLAG_GRADIENT_COLOR: u32 = 2;

/// `DWMWA_USE_HOSTBACKDROPBRUSH` (Windows 11), not in the `windows` crate's
/// enum: lets the window's composition tree use a host backdrop brush.
/// https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute
const DWMWA_USE_HOSTBACKDROPBRUSH: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(17);

/// Who draws a window's border.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BorderOwner {
    /// DWM, as `style` asks (the zoom pop-up).
    Dwm,
    /// The window's own painter. DWM draws its border outside the window's
    /// pixels, so it cannot fade or dissolve with them; a space paints its
    /// own, which takes part in every animation.
    Painter,
}

/// What draws the blur behind a top-level window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Material {
    /// DWM, through the accent policy, behind the whole window.
    Accent,
    /// The window's composition tree, with a host backdrop brush.
    Composition,
}

impl Material {
    /// Whether DWM rounds the window's corners, where it has the radius.
    ///
    /// A composition window clips itself to its corners in its visual tree,
    /// so it leaves DWM's off: on Windows 11 they bring the system shadow,
    /// which sits outside the window's pixels and cannot fade with them. It
    /// stayed at full strength through every animation and vanished at the
    /// end, and kept a rolling space from getting thinner than twice its
    /// corner radius (seen 2026-10-19). The accent blur ignores clips and
    /// regions, so it needs DWM's corners.
    pub(crate) fn dwm_rounds(self) -> bool {
        self == Self::Accent
    }
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttributeData {
    attribute: u32,
    data: *mut core::ffi::c_void,
    size: usize,
}

type SetWindowCompositionAttribute =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttributeData) -> BOOL;

fn set_window_composition_attribute() -> Option<SetWindowCompositionAttribute> {
    // Process state: the optional `SetWindowCompositionAttribute` export,
    // resolved once. user32 stays loaded and every space asks for it; first
    // use fills it, and it is never cleared.
    static FUNCTION: OnceLock<Option<SetWindowCompositionAttribute>> = OnceLock::new();
    *FUNCTION.get_or_init(|| {
        // SAFETY: user32 is always loaded in a GUI process. The export, when
        // present, has the signature above.
        unsafe {
            let user32 = GetModuleHandleW(w!("user32.dll")).ok()?;
            let address = GetProcAddress(user32, s!("SetWindowCompositionAttribute"))?;
            Some(std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                SetWindowCompositionAttribute,
            >(address))
        }
    })
}

pub(crate) fn apply_style(hwnd: HWND, style: SpaceStyle, material: Material, border: BorderOwner) {
    // Negative margins extend the frame over the whole client area ("sheet of
    // glass"), so DWM composites the client's per-pixel alpha over the
    // material instead of treating the client as opaque.
    // https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmextendframeintoclientarea
    let glass = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    // SAFETY: `hwnd` is a live top-level window owned by this thread.
    if let Err(error) = unsafe { DwmExtendFrameIntoClientArea(hwnd, &glass) } {
        tracing::debug!(%error, "DwmExtendFrameIntoClientArea failed");
    }

    set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, BOOL::from(style.dark));
    set(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        corner_preference(style, material),
    );
    // Make sure no system backdrop competes with the accent material.
    set::<DWM_SYSTEMBACKDROP_TYPE>(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
    set(hwnd, DWMWA_BORDER_COLOR, border_color(style, border));
    exclude_from_peek(hwnd);
    disable_transitions(hwnd);
    match material {
        Material::Accent => set_accent(hwnd, accent_state(style.backdrop)),
        Material::Composition => set(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, BOOL::from(true)),
    }
}

/// Keeps `hwnd` visible during Aero Peek (`Win+,` or hovering the taskbar's
/// Show Desktop sliver), so desktop spaces, shadows, and overlays behave as
/// part of the desktop rather than turning into glass outlines.
/// https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute
pub(crate) fn exclude_from_peek(hwnd: HWND) {
    set(hwnd, DWMWA_EXCLUDED_FROM_PEEK, BOOL::from(true));
}

/// Suppresses OS minimize/restore/show DWM transitions on `hwnd`: Plinth
/// runs its own animations and must not let system transition effects animate
/// over spaces or shadows.
/// https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute
pub(crate) fn disable_transitions(hwnd: HWND) {
    set(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, BOOL::from(true));
}

/// Gives an activated pop-up (the color picker) rounded corners, a `dark` or
/// light frame, and the Windows 11 acrylic system backdrop behind its
/// client. Unlike a space, the pop-up is active while it shows, which is
/// when the system backdrops draw. Returns whether the backdrop took: it
/// needs Windows 11 22H2, and without it the pop-up paints itself opaque.
/// https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type
pub(crate) fn apply_popup_backdrop(hwnd: HWND, dark: bool) -> bool {
    set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, BOOL::from(dark));
    set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
    set(hwnd, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT);
    let backdrop = DWMSBT_TRANSIENTWINDOW;
    // SAFETY: `backdrop` is the DWM_SYSTEMBACKDROP_TYPE the attribute takes
    // and outlives the call.
    let applied = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&backdrop) as u32,
        )
    }
    .is_ok();
    if applied {
        // As in `apply_style`: DWM then composites the client's per-pixel
        // alpha over the backdrop.
        let glass = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        // SAFETY: `hwnd` is a live top-level window owned by this thread.
        if let Err(error) = unsafe { DwmExtendFrameIntoClientArea(hwnd, &glass) } {
            tracing::debug!(%error, "DwmExtendFrameIntoClientArea failed");
            return false;
        }
    }
    applied
}

/// The border DWM draws for `style`. DWMWA_COLOR_DEFAULT lets Windows pick
/// it (including the accent color when "Show accent color on title bars"
/// is on).
/// https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute
fn border_color(style: SpaceStyle, owner: BorderOwner) -> u32 {
    if owner == BorderOwner::Dwm && style.border && style.dwm_draws_frame() {
        DWMWA_COLOR_DEFAULT
    } else {
        DWMWA_COLOR_NONE
    }
}

/// Steps an accent material aside while an animation leaves the window
/// see-through, or brings it back. A flat material (Windows' "Transparency
/// effects" off) would otherwise stay as a dark box under the fading
/// contents. Aside is the fully transparent gradient Clear uses, not
/// `ACCENT_DISABLED`, which turns a window that had a blur black.
pub(crate) fn show_accent(hwnd: HWND, backdrop: Backdrop, shown: bool) {
    let state = if shown {
        accent_state(backdrop)
    } else {
        ACCENT_ENABLE_TRANSPARENTGRADIENT
    };
    set_accent(hwnd, state);
}

fn accent_state(backdrop: Backdrop) -> u32 {
    match backdrop {
        Backdrop::Acrylic => ACCENT_ENABLE_ACRYLICBLURBEHIND,
        Backdrop::Blur => ACCENT_ENABLE_BLURBEHIND,
        // Not ACCENT_DISABLED: once a window has had a blur accent,
        // disabling it makes DWM ignore the client's alpha and the space
        // turns black until it is recreated. A fully transparent gradient
        // keeps per-pixel alpha working with nothing drawn behind it.
        Backdrop::Clear | Backdrop::Wallpaper => ACCENT_ENABLE_TRANSPARENTGRADIENT,
        Backdrop::Solid => ACCENT_DISABLED,
    }
}

fn set_accent(hwnd: HWND, state: u32) {
    let Some(function) = set_window_composition_attribute() else {
        tracing::debug!("SetWindowCompositionAttribute is unavailable; no blur");
        return;
    };
    let mut policy = AccentPolicy {
        accent_state: state,
        accent_flags: if state == ACCENT_ENABLE_TRANSPARENTGRADIENT {
            ACCENT_FLAG_GRADIENT_COLOR
        } else {
            0
        },
        gradient_color: if state == ACCENT_ENABLE_ACRYLICBLURBEHIND {
            ACRYLIC_GRADIENT
        } else {
            0
        },
        animation_id: 0,
    };
    let mut data = WindowCompositionAttributeData {
        attribute: WCA_ACCENT_POLICY,
        data: &mut policy as *mut AccentPolicy as *mut core::ffi::c_void,
        size: std::mem::size_of::<AccentPolicy>(),
    };
    // SAFETY: `data` points at a correctly sized AccentPolicy that outlives
    // the call; `hwnd` is our live top-level window.
    if !unsafe { function(hwnd, &mut data) }.as_bool() {
        tracing::debug!(state, "accent policy not applied");
    }
}

/// DWM's own corners where it has the radius and the material lets it
/// (`Material::dwm_rounds`); otherwise square, and the space rounds itself
/// (its visual tree, `space_window::update_region`, and the painter).
fn corner_preference(style: SpaceStyle, material: Material) -> DWM_WINDOW_CORNER_PREFERENCE {
    if !material.dwm_rounds() || !style.dwm_draws_frame() {
        return DWMWCP_DONOTROUND;
    }
    match style.corner_radius {
        4 => DWMWCP_ROUNDSMALL,
        8 => DWMWCP_ROUND,
        _ => DWMWCP_DONOTROUND,
    }
}

fn set<T>(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE, value: T) {
    // SAFETY: `value` is a plain value of the size DWM expects for
    // `attribute` and lives for the duration of the call.
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute,
            &value as *const T as *const core::ffi::c_void,
            std::mem::size_of::<T>() as u32,
        )
    };
    if let Err(error) = result {
        tracing::debug!(attribute = attribute.0, %error, "DWM attribute not applied");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_theme_choices_to_accent_and_corner_values() {
        assert_eq!(
            accent_state(Backdrop::Acrylic),
            ACCENT_ENABLE_ACRYLICBLURBEHIND
        );
        assert_eq!(accent_state(Backdrop::Blur), ACCENT_ENABLE_BLURBEHIND);
        assert_eq!(accent_state(Backdrop::Solid), ACCENT_DISABLED);
        assert_eq!(
            accent_state(Backdrop::Clear),
            ACCENT_ENABLE_TRANSPARENTGRADIENT
        );
        assert_eq!(
            accent_state(Backdrop::Wallpaper),
            ACCENT_ENABLE_TRANSPARENTGRADIENT
        );
        let style = |backdrop, corner_radius| SpaceStyle {
            backdrop,
            corner_radius,
            dark: true,
            border: true,
            border_width: 1,
            chrome: true,
            shadow: None,
            ..SpaceStyle::default()
        };
        let accent = |style| corner_preference(style, Material::Accent);
        assert_eq!(accent(style(Backdrop::Acrylic, 8)), DWMWCP_ROUND);
        assert_eq!(accent(style(Backdrop::Blur, 4)), DWMWCP_ROUNDSMALL);
        assert_eq!(accent(style(Backdrop::Acrylic, 0)), DWMWCP_DONOTROUND);
        assert_eq!(accent(style(Backdrop::Acrylic, 12)), DWMWCP_DONOTROUND);
        assert_eq!(accent(style(Backdrop::Clear, 8)), DWMWCP_DONOTROUND);
        assert_eq!(accent(style(Backdrop::Wallpaper, 8)), DWMWCP_DONOTROUND);
    }

    #[test]
    fn dwm_never_rounds_a_composition_window_so_it_casts_no_shadow() {
        let style = SpaceStyle {
            backdrop: Backdrop::Acrylic,
            corner_radius: 8,
            dark: true,
            border: true,
            border_width: 1,
            chrome: true,
            shadow: None,
            ..SpaceStyle::default()
        };
        assert_eq!(
            corner_preference(style, Material::Composition),
            DWMWCP_DONOTROUND
        );
    }

    #[test]
    fn dwm_draws_a_border_only_for_a_window_that_does_not_paint_one() {
        let style = SpaceStyle {
            backdrop: Backdrop::Acrylic,
            corner_radius: 8,
            dark: true,
            border: true,
            border_width: 1,
            chrome: true,
            shadow: None,
            ..SpaceStyle::default()
        };
        assert_eq!(border_color(style, BorderOwner::Dwm), DWMWA_COLOR_DEFAULT);
        assert_eq!(border_color(style, BorderOwner::Painter), DWMWA_COLOR_NONE);
        let borderless = SpaceStyle {
            border: false,
            ..style
        };
        assert_eq!(border_color(borderless, BorderOwner::Dwm), DWMWA_COLOR_NONE);
    }

    #[test]
    fn accent_policy_matches_the_native_layout() {
        assert_eq!(std::mem::size_of::<AccentPolicy>(), 16);
    }
}
