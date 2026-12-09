//! Pure view, size, DPI, and cloud-status gating for item thumbnails.

use deskspace_core::{CloudStatus, ViewMode};
use deskspace_platform::{ItemMetrics, ThumbnailMode};

use super::ViewState;

/// Minimum logical icon size in pixels that renders thumbnails rather than
/// icons.
pub(crate) const THUMBNAIL_MIN_LOGICAL_PX: i32 = 32;

/// Chooses whether an item asks for an Explorer-style thumbnail, an already-cached
/// thumbnail only (`CacheOnly` for OneDrive `OnlineOnly` placeholders), or an icon.
pub(crate) fn thumbnail_mode(
    show_thumbnails: bool,
    mode: ViewMode,
    icon_size_px: i32,
    display_scale: f32,
    cloud_status: CloudStatus,
) -> ThumbnailMode {
    if !show_thumbnails {
        return ThumbnailMode::IconOnly;
    }
    let eligible = matches!(
        mode,
        ViewMode::Icons
            | ViewMode::ExtraLargeIcons
            | ViewMode::LargeIcons
            | ViewMode::MediumIcons
            | ViewMode::Tiles
    );
    if !eligible {
        return ThumbnailMode::IconOnly;
    }
    let min_px = (THUMBNAIL_MIN_LOGICAL_PX as f32 * display_scale.max(0.1)).round() as i32;
    if icon_size_px < min_px {
        return ThumbnailMode::IconOnly;
    }
    if cloud_status == CloudStatus::OnlineOnly {
        ThumbnailMode::CacheOnly
    } else {
        ThumbnailMode::Full
    }
}

/// Computes the `ThumbnailMode` for a scene item from the surface's `view`,
/// `mode`, `metrics` (using `metrics.text_dpi` so spaces and the desktop layer
/// both reflect monitor DPI), and `cloud_status`.
pub(super) fn mode_for(
    view: &ViewState,
    mode: ViewMode,
    metrics: ItemMetrics,
    cloud_status: CloudStatus,
) -> ThumbnailMode {
    let display_scale = metrics.text_dpi as f32 / 96.0;
    thumbnail_mode(
        view.show_thumbnails,
        mode,
        metrics.icon_size,
        display_scale,
        cloud_status,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_thumbnails_always_return_icon_only() {
        for mode in [
            ViewMode::Icons,
            ViewMode::ExtraLargeIcons,
            ViewMode::LargeIcons,
            ViewMode::MediumIcons,
            ViewMode::Tiles,
        ] {
            assert_eq!(
                thumbnail_mode(false, mode, 96, 1.0, CloudStatus::None),
                ThumbnailMode::IconOnly,
                "{mode:?}"
            );
        }
    }

    #[test]
    fn view_mode_gating_allows_icon_and_tile_views_only() {
        for mode in [
            ViewMode::Icons,
            ViewMode::ExtraLargeIcons,
            ViewMode::LargeIcons,
            ViewMode::MediumIcons,
            ViewMode::Tiles,
        ] {
            assert_eq!(
                thumbnail_mode(true, mode, 48, 1.0, CloudStatus::None),
                ThumbnailMode::Full,
                "{mode:?}"
            );
        }
        for mode in [
            ViewMode::SmallIcons,
            ViewMode::List,
            ViewMode::Details,
            ViewMode::Content,
        ] {
            assert_eq!(
                thumbnail_mode(true, mode, 256, 1.0, CloudStatus::None),
                ThumbnailMode::IconOnly,
                "{mode:?}"
            );
        }
    }

    #[test]
    fn threshold_scales_with_display_dpi() {
        assert_eq!(
            thumbnail_mode(true, ViewMode::Icons, 31, 1.0, CloudStatus::None),
            ThumbnailMode::IconOnly
        );
        assert_eq!(
            thumbnail_mode(true, ViewMode::Icons, 32, 1.0, CloudStatus::None),
            ThumbnailMode::Full
        );
        assert_eq!(
            thumbnail_mode(true, ViewMode::LargeIcons, 47, 1.5, CloudStatus::None),
            ThumbnailMode::IconOnly
        );
        assert_eq!(
            thumbnail_mode(true, ViewMode::LargeIcons, 48, 1.5, CloudStatus::None),
            ThumbnailMode::Full
        );
    }

    #[test]
    fn online_only_placeholders_request_cache_only() {
        assert_eq!(
            thumbnail_mode(true, ViewMode::Icons, 64, 1.0, CloudStatus::OnlineOnly),
            ThumbnailMode::CacheOnly
        );
        assert_eq!(
            thumbnail_mode(true, ViewMode::Icons, 64, 1.0, CloudStatus::Available),
            ThumbnailMode::Full
        );
        assert_eq!(
            thumbnail_mode(true, ViewMode::Icons, 64, 1.0, CloudStatus::AlwaysAvailable),
            ThumbnailMode::Full
        );
    }

    #[test]
    fn mode_for_uses_metrics_text_dpi_for_scale() {
        let view = ViewState {
            show_thumbnails: true,
            ..ViewState::default()
        };
        let below = ItemMetrics {
            icon_size: 47,
            text_dpi: 144,
            ..ItemMetrics::for_scale(1.5)
        };
        assert_eq!(
            mode_for(&view, ViewMode::Icons, below, CloudStatus::None),
            ThumbnailMode::IconOnly
        );

        let at_limit = ItemMetrics {
            icon_size: 48,
            ..below
        };
        assert_eq!(
            mode_for(&view, ViewMode::Icons, at_limit, CloudStatus::None),
            ThumbnailMode::Full
        );
    }
}
