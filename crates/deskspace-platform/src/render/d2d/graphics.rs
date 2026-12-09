//! Shared Direct2D, DirectWrite, and WIC factories and the text formats
//! built from them (`text_formats`), cached per UI thread.

use windows::Win32::Foundation::{E_POINTER, HMODULE};
use windows::Win32::Graphics::Direct2D::ID2D1Factory1;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::core::Interface;

use super::text_formats::{Families, TextFormats, glyph_format};
use super::*;
use crate::render::BASE_DPI;
use crate::win32::system::wide;
use crate::win32::typography;
use deskspace_core::typography::Role;

/// Device-independent resources shared by every painter on the UI thread.
pub(super) struct Graphics {
    pub(super) d2d: ID2D1Factory,
    pub(super) dwrite: IDWriteFactory,
    pub(super) wic: IWICImagingFactory,
    /// The text formats made so far, by display DPI; the 96-DPI set is always
    /// there (`text_at`).
    text: RefCell<HashMap<u32, Rc<TextFormats>>>,
    base_text: Rc<TextFormats>,
    /// The 96-DPI glyph format, for painters that scale what they draw.
    pub(super) glyph_format: Option<IDWriteTextFormat>,
    /// The zoom pop-up's title, percentage/view readout, and button text.
    pub(super) zoom_title_format: IDWriteTextFormat,
    pub(super) zoom_percent_format: IDWriteTextFormat,
    pub(super) zoom_label_format: IDWriteTextFormat,
    /// A dotted stroke for the keyboard focus rectangle.
    pub(super) focus_stroke: ID2D1StrokeStyle,
    /// The text families, for painters that make their own formats.
    pub(super) families: Families,
}

thread_local! {
    // Process state: the Direct2D factories and brushes, shared by every
    // painter on this thread. Windows' window procedures get no context
    // pointer. `graphics` fills it and `release_graphics` drops it before OLE.
    pub(super) static GRAPHICS: RefCell<Option<Rc<Graphics>>> = const { RefCell::new(None) };
}

pub(super) fn graphics() -> Result<Rc<Graphics>, PlatformError> {
    if let Some(existing) = GRAPHICS.with(|cell| cell.borrow().clone()) {
        return Ok(existing);
    }
    let created = Rc::new(Graphics::new()?);
    GRAPHICS.with(|cell| *cell.borrow_mut() = Some(created.clone()));
    Ok(created)
}

/// Builds every text format again from the type scale in force, keeping this
/// thread's factories.
///
/// The factories must outlive a type-scale change. The composition device,
/// and each window's render target, were made from this thread's Direct2D
/// factory when they were first needed. A stroke style from a new factory
/// made every draw of a focused item fail with `D2DERR_WRONG_FACTORY`, and a
/// composition surface's EndDraw reported nothing on its own, so the window went on showing an old
/// frame, another space's, or nothing. Every startup sets the type scale
/// after composition has made its device, so it happened on every run.
pub(crate) fn rebuild_text_formats() {
    GRAPHICS.with(|cell| {
        // DirectWrite sends no window messages, so nothing re-enters this
        // borrow.
        let mut kept = cell.borrow_mut();
        let Some(current) = kept.as_ref() else {
            return;
        };
        match current.with_formats_rebuilt() {
            Ok(rebuilt) => *kept = Some(Rc::new(rebuilt)),
            Err(error) => {
                tracing::warn!(%error, "could not rebuild the text formats; keeping the old ones");
            }
        }
    });
}

impl Graphics {
    pub(super) fn new() -> Result<Self, PlatformError> {
        // SAFETY: plain factory creation; COM is initialised on this thread by
        // `runtime::run` before any window paints.
        let (d2d, dwrite, wic) = unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(
                D2D1_FACTORY_TYPE_SINGLE_THREADED,
                Some(&D2D1_FACTORY_OPTIONS::default()),
            )?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            (d2d, dwrite, wic)
        };
        Self::with_factories(d2d, dwrite, wic)
    }

    /// These factories, with every format made again from the type scale in
    /// force (`rebuild_text_formats`).
    fn with_formats_rebuilt(&self) -> Result<Self, PlatformError> {
        Self::with_factories(self.d2d.clone(), self.dwrite.clone(), self.wic.clone())
    }

    /// The formats and stroke styles made from `d2d` and `dwrite`, from the
    /// type scale in force.
    fn with_factories(
        d2d: ID2D1Factory,
        dwrite: IDWriteFactory,
        wic: IWICImagingFactory,
    ) -> Result<Self, PlatformError> {
        // SAFETY: plain DirectWrite and Direct2D resource creation on live
        // factories.
        unsafe {
            let mut fonts = None;
            dwrite.GetSystemFontCollection(&mut fonts, false)?;
            let fonts = fonts.ok_or(PlatformError::InvalidFormat("system font collection"))?;
            let (text_family, default_family) =
                if typography::is_installed(&fonts, w!("Segoe UI Variable Text")) {
                    (w!("Segoe UI Variable Text"), "Segoe UI Variable Text")
                } else {
                    (w!("Segoe UI"), "Segoe UI")
                };
            let families = Families {
                text: text_family,
                default: default_family,
                glyph: first_installed(
                    &fonts,
                    &[w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets")],
                ),
            };
            let base_text = Rc::new(TextFormats::new(&dwrite, families, BASE_DPI)?);
            let glyph_format = glyph_format(&dwrite, families, 1.0)?;

            let zoom_title_format =
                elided_leading_role_format(&dwrite, Role::Body, default_family)?;

            let zoom_percent_format = centered_role_format(&dwrite, Role::Zoom, default_family)?;
            let ellipsis = dwrite.CreateEllipsisTrimmingSign(&zoom_percent_format)?;
            zoom_percent_format.SetTrimming(&character_trimming(), Some(&ellipsis))?;

            let zoom_label_format = centered_role_format(&dwrite, Role::Body, default_family)?;

            let focus_stroke = d2d.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    dashStyle: D2D1_DASH_STYLE_DOT,
                    ..Default::default()
                },
                None,
            )?;

            Ok(Self {
                d2d,
                dwrite,
                wic,
                text: RefCell::new(HashMap::new()),
                base_text,
                glyph_format,
                zoom_title_format,
                zoom_percent_format,
                zoom_label_format,
                focus_stroke,
                families,
            })
        }
    }

    /// A Direct2D device over a new Direct3D 11 device, for composition
    /// drawing surfaces. It comes from this factory, as every resource the
    /// painters draw with must. The hardware device, else WARP (the
    /// software rasterizer), as when no GPU driver is installed.
    /// https://learn.microsoft.com/en-us/windows/win32/direct2d/devices-and-device-contexts
    pub(super) fn create_device(&self) -> Result<ID2D1Device, PlatformError> {
        let factory: ID2D1Factory1 = self.d2d.cast()?;
        let d3d = create_d3d_device(D3D_DRIVER_TYPE_HARDWARE)
            .or_else(|_| create_d3d_device(D3D_DRIVER_TYPE_WARP))?;
        let dxgi: IDXGIDevice = d3d.cast()?;
        // SAFETY: `dxgi` is a live device made for Direct2D (BGRA support).
        Ok(unsafe { factory.CreateDevice(&dxgi)? })
    }

    /// The text formats for a display of `dpi`, made the first time one is
    /// drawn on. A set that cannot be made draws at 96 DPI instead.
    pub(super) fn text_at(&self, dpi: u32) -> Rc<TextFormats> {
        if dpi == BASE_DPI {
            return self.base_text.clone();
        }
        // DirectWrite sends no window messages, so nothing re-enters this
        // borrow.
        self.text
            .borrow_mut()
            .entry(dpi)
            .or_insert_with(|| {
                TextFormats::new(&self.dwrite, self.families, dpi).map_or_else(
                    |error| {
                        tracing::warn!(%error, dpi, "could not make the text formats");
                        self.base_text.clone()
                    },
                    Rc::new,
                )
            })
            .clone()
    }
}

/// Direct2D draws only on a Direct3D device made with BGRA support.
fn create_d3d_device(driver: D3D_DRIVER_TYPE) -> windows::core::Result<ID3D11Device> {
    let mut device = None;
    // SAFETY: the out-pointer is a valid local; no adapter or module.
    unsafe {
        D3D11CreateDevice(
            None,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
    }
    device.ok_or_else(|| E_POINTER.into())
}

pub(super) fn character_trimming() -> DWRITE_TRIMMING {
    DWRITE_TRIMMING {
        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
        delimiter: 0,
        delimiterCount: 0,
    }
}

/// `role`'s format at `scale` times its configured size. The family is the
/// role's own, or `default_family` when it names none.
pub(super) fn role_format(
    dwrite: &IDWriteFactory,
    role: Role,
    scale: f32,
    default_family: &str,
) -> Result<IDWriteTextFormat, PlatformError> {
    let typography = typography::current();
    let font = typography.font(role);
    let family = wide(if font.family.is_empty() {
        default_family
    } else {
        font.family.as_str()
    });
    // SAFETY: `family` outlives the call, which copies what it needs.
    unsafe {
        make_format(
            dwrite,
            PCWSTR(family.as_ptr()),
            DWRITE_FONT_WEIGHT(i32::from(font.weight)),
            font.size * scale,
        )
    }
}

pub(super) unsafe fn make_format(
    dwrite: &IDWriteFactory,
    family: PCWSTR,
    weight: DWRITE_FONT_WEIGHT,
    size: f32,
) -> Result<IDWriteTextFormat, PlatformError> {
    // SAFETY: `family` is a static wide string; the locale is a literal.
    unsafe {
        Ok(dwrite.CreateTextFormat(
            family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!(""),
        )?)
    }
}

/// A one-line format centered horizontally and vertically.
pub(super) unsafe fn centered_format(
    dwrite: &IDWriteFactory,
    family: PCWSTR,
    weight: DWRITE_FONT_WEIGHT,
    size: f32,
) -> Result<IDWriteTextFormat, PlatformError> {
    // SAFETY: as in `make_format`.
    unsafe {
        let format = make_format(dwrite, family, weight, size)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        Ok(format)
    }
}

/// `role`'s format, leading-aligned, vertically centered, single-line with
/// ellipsis trimming.
fn elided_leading_role_format(
    dwrite: &IDWriteFactory,
    role: Role,
    default_family: &str,
) -> Result<IDWriteTextFormat, PlatformError> {
    let typography = typography::current();
    let font = typography.font(role);
    let family = wide(if font.family.is_empty() {
        default_family
    } else {
        font.family.as_str()
    });
    // SAFETY: `family` outlives the call and DirectWrite resources are owned by
    // the live factory.
    unsafe {
        let format = make_format(
            dwrite,
            PCWSTR(family.as_ptr()),
            DWRITE_FONT_WEIGHT(i32::from(font.weight)),
            font.size,
        )?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let ellipsis = dwrite.CreateEllipsisTrimmingSign(&format)?;
        format.SetTrimming(&character_trimming(), Some(&ellipsis))?;
        Ok(format)
    }
}

/// `role`'s format, centered both ways.
fn centered_role_format(
    dwrite: &IDWriteFactory,
    role: Role,
    default_family: &str,
) -> Result<IDWriteTextFormat, PlatformError> {
    let typography = typography::current();
    let font = typography.font(role);
    let family = wide(if font.family.is_empty() {
        default_family
    } else {
        font.family.as_str()
    });
    // SAFETY: `family` outlives the call.
    unsafe {
        centered_format(
            dwrite,
            PCWSTR(family.as_ptr()),
            DWRITE_FONT_WEIGHT(i32::from(font.weight)),
            font.size,
        )
    }
}

unsafe fn first_installed(fonts: &IDWriteFontCollection, families: &[PCWSTR]) -> Option<PCWSTR> {
    families.iter().copied().find(|family| {
        let mut index = 0;
        let mut exists = BOOL::default();
        // SAFETY: out-pointers are valid locals.
        unsafe { fonts.FindFamilyName(*family, &mut index, &mut exists) }.is_ok()
            && exists.as_bool()
    })
}

#[cfg(test)]
mod tests {
    use windows::Win32::Graphics::Direct2D::{
        D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
        ID2D1Image,
    };
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    use super::*;
    use crate::render::d2d::geometry::{PIXEL_DPI, PREMULTIPLIED_BGRA};

    #[test]
    fn a_type_scale_change_keeps_drawing_on_a_device_made_before_it() {
        // SAFETY: initialises COM on the test thread; a repeat call is
        // harmless.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // Made first, as composition makes its device at startup.
        let device = create_device().expect("a device");
        let before = graphics().expect("graphics");

        rebuild_text_formats();
        let after = graphics().expect("graphics");
        assert!(!Rc::ptr_eq(&before, &after), "the formats are new");

        // SAFETY: drawing on a live context and bitmap made here, between
        // its own BeginDraw and EndDraw.
        let drawn = unsafe {
            let context = device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .expect("a context");
            let target = context
                .CreateBitmap(
                    D2D_SIZE_U {
                        width: 16,
                        height: 16,
                    },
                    None,
                    0,
                    &D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: PREMULTIPLIED_BGRA,
                        dpiX: PIXEL_DPI,
                        dpiY: PIXEL_DPI,
                        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                        ..Default::default()
                    },
                )
                .expect("a target");
            context.SetTarget(Some(&target.cast::<ID2D1Image>().expect("an image")));
            let brush = context
                .CreateSolidColorBrush(&color_f(Color::rgb(255, 0, 0)), None)
                .expect("a brush");
            context.BeginDraw();
            // The focus rectangle, the one draw that needs the factory.
            context.DrawRectangle(
                &rect_f(1.0, 1.0, 15.0, 15.0),
                &brush,
                1.0,
                Some(&after.focus_stroke),
            );
            let drawn = context.EndDraw(None, None);
            context.SetTarget(None::<&ID2D1Image>);
            drawn
        };
        release_graphics();
        assert_eq!(drawn, Ok(()), "the focus stroke draws on the old device");
    }
}
