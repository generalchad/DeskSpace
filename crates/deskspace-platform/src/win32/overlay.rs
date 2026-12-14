//! The windows an effect draws on beside the space's own (ROADMAP D12,
//! amended 2026-10-19): what an effect draws past the space's frame, where
//! the space's own window would put blur behind it. Burn's flames are one;
//! a lamp effect would be another. `kind_for` says which effect draws on
//! which, with a match that holds every effect to an answer.

use deskspace_core::animation::Effect;
use deskspace_core::geometry::Rect;
use windows::Win32::Foundation::HWND;

use crate::render::{Mask, Play, TransitionFrame};
use crate::win32::black_hole_overlay::BlackHoleOverlay;
use crate::win32::flame_overlay::FlameOverlay;
use crate::win32::lamp_overlay::LampOverlay;

/// Which overlay an effect draws on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverlayKind {
    /// Burn's flames, rising past the space's frame.
    Flames,
    /// Magic lamp's poured slices (and flying title), drawn while the window is hidden.
    Lamp,
    /// Black hole's centered event-horizon disk above the spiraling space.
    BlackHole,
}

/// The overlay `effect` draws on, if any. A new effect is a compile error
/// here until it says.
fn kind_for(effect: Effect) -> Option<OverlayKind> {
    match effect {
        Effect::Burn => Some(OverlayKind::Flames),
        Effect::MagicLamp => Some(OverlayKind::Lamp),
        Effect::BlackHole => Some(OverlayKind::BlackHole),
        Effect::None
        | Effect::Roll
        | Effect::Fade
        | Effect::Pixelate
        | Effect::Gradient
        | Effect::Dissolve
        | Effect::Fly
        | Effect::Crt
        | Effect::Bounce
        | Effect::Scroll => None,
    }
}

/// An overlay window, made when its effect starts and dropped, window and
/// all, when it ends.
pub(crate) enum Overlay {
    Flames(Box<FlameOverlay>),
    Lamp(LampOverlay),
    BlackHole(BlackHoleOverlay),
}

impl Overlay {
    /// The overlay `play`'s effect draws on, for the space window `owner` at
    /// `rect` (screen coordinates) on a display of `dpi`. `None` for an
    /// effect with none, or when Windows refuses the window.
    pub(crate) fn for_play(
        owner: HWND,
        rect: Rect,
        dpi: u32,
        play: &Play,
        folded: Option<Rect>,
    ) -> Option<Self> {
        match kind_for(play.effect)? {
            OverlayKind::Flames => FlameOverlay::create(owner, rect, dpi, play.detail, play.seed)
                .map(Box::new)
                .map(Self::Flames),
            OverlayKind::Lamp => LampOverlay::create(owner, rect, folded).map(Self::Lamp),
            OverlayKind::BlackHole => BlackHoleOverlay::create(owner, rect).map(Self::BlackHole),
        }
    }

    /// Whether this overlay paints the whole space itself and needs the
    /// space's own window hidden while running.
    pub(crate) fn hides_window(&self) -> bool {
        matches!(self, Self::Lamp(_))
    }

    /// Re-captures any start snapshot held by this overlay after a live scene
    /// change and redraws it when `redraw` carries the active frame and clock.
    pub(crate) fn refresh_snapshot(
        &mut self,
        owner: HWND,
        redraw: Option<(&TransitionFrame, f32)>,
    ) {
        if let Self::Lamp(lamp) = self {
            lamp.refresh_snapshot(owner);
            if let Some((frame, time)) = redraw {
                self.draw(frame, time);
            }
        }
    }

    /// Draws `frame`, `time` seconds into any clock.
    pub(crate) fn draw(&mut self, frame: &TransitionFrame, time: f32) {
        match self {
            Self::Flames(flames) => {
                if let Mask::Burn { gone, .. } = frame.mask {
                    flames.draw(gone, time);
                }
            }
            Self::Lamp(lamp) => lamp.draw(1.0 - frame.shown),
            Self::BlackHole(hole) => hole.draw(1.0 - frame.shown, time),
        }
    }

    /// Follows the space to `rect`, where its window now ends up. Returns
    /// false when the overlay must be made again for it (another size).
    pub(crate) fn follow(&mut self, rect: Rect) -> bool {
        match self {
            Self::Flames(flames) => flames.follow(rect),
            Self::Lamp(lamp) => lamp.follow(rect),
            Self::BlackHole(hole) => hole.follow(rect),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deskspace_core::animation::EFFECTS;

    #[test]
    fn only_overlay_effects_report_an_overlay_kind() {
        for spec in EFFECTS {
            let expected = match spec.effect {
                Effect::Burn => Some(OverlayKind::Flames),
                Effect::MagicLamp => Some(OverlayKind::Lamp),
                Effect::BlackHole => Some(OverlayKind::BlackHole),
                _ => None,
            };
            assert_eq!(kind_for(spec.effect), expected, "{:?}", spec.effect);
        }
    }
}
