//! Black hole event-horizon overlay on a layered popup window (ROADMAP D12).

use deskspace_core::geometry::Rect;
use windows::Win32::Foundation::HWND;

use crate::render::black_hole;
use crate::render::flames::Rows;
use crate::win32::layered_overlay::LayeredOverlay;

/// Dark event-horizon disk and swirling rim drawn centered above a space while
/// its composition visual spirals underneath.
pub(crate) struct BlackHoleOverlay {
    surface: LayeredOverlay,
    drawn: Rows,
}

impl BlackHoleOverlay {
    /// Creates an overlay covering `rect` directly above `owner`. Returns `None`
    /// for child windows, empty rects, or when Windows refuses the layered window.
    pub(crate) fn create(owner: HWND, rect: Rect) -> Option<Self> {
        let surface = LayeredOverlay::create(owner, rect)?;
        Some(Self {
            surface,
            drawn: Rows::ALL,
        })
    }

    /// Follows the space window to `rect`, returning `false` when its size changed.
    pub(crate) fn follow(&mut self, rect: Rect) -> bool {
        self.surface.follow(rect)
    }

    /// Draws one frame of the disk when `gone` (`0.0..=1.0`) of the way through.
    pub(crate) fn draw(&mut self, gone: f32, time: f32) {
        let (width, height) = self.surface.pixel_size();
        self.drawn.clear(self.surface.pixels(), width, height);
        let touched = black_hole::paint(
            self.surface.pixels(),
            (width as i32, height as i32),
            gone,
            time,
        );
        let dirty = self.drawn.union(touched);
        self.drawn = touched;
        self.surface.present(dirty);
    }
}
