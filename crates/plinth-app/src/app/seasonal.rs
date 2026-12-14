use plinth_core::app_icon_for_date;
use plinth_platform::{Ui, local_today};

use super::update::now_unix;
use super::{App, Timer};

const SECONDS_PER_DAY: u64 = 86_400;
const MIDNIGHT_SLACK_SECS: u64 = 5;
const MIN_CHECK_MS: u64 = 5_000;
const MAX_CHECK_MS: u64 = 3_600_000;

/// Milliseconds until the next seasonal-icon check: just after the next local
/// midnight, capped at one hour so sleep/resume or DST transitions also catch up.
fn next_icon_check_ms(now_unix: u64, midnight_unix: u64) -> u32 {
    let target = midnight_unix.saturating_add(SECONDS_PER_DAY + MIDNIGHT_SLACK_SECS);
    let ms = target.saturating_sub(now_unix).saturating_mul(1_000);
    u32::try_from(ms.clamp(MIN_CHECK_MS, MAX_CHECK_MS)).unwrap_or(MAX_CHECK_MS as u32)
}

impl App {
    /// Syncs the tray, Settings, and Debug icons with today's local date and
    /// schedules the next check.
    pub(super) fn sync_seasonal_icon(&mut self, ui: &mut Ui) {
        let today = local_today();
        let wanted = app_icon_for_date(today.month, today.day);
        if wanted != self.app_icon {
            self.app_icon = wanted;
            ui.set_app_icon(wanted);
            tracing::info!(
                ?wanted,
                month = today.month,
                day = today.day,
                "switched seasonal app icon"
            );
        }
        Self::set_timer(
            ui,
            Timer::SeasonalIcon,
            next_icon_check_ms(now_unix(), today.midnight),
        );
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use plinth_core::SEASONAL_ICONS;

    use super::*;

    #[test]
    fn next_icon_check_caps_at_one_hour_and_fires_just_after_midnight() {
        let midnight = 1_700_000_000;
        assert_eq!(next_icon_check_ms(midnight + 3600, midnight), 3_600_000);
        assert_eq!(
            next_icon_check_ms(midnight + SECONDS_PER_DAY - 120, midnight),
            125_000
        );
        assert_eq!(
            next_icon_check_ms(midnight + SECONDS_PER_DAY + 20, midnight),
            5_000
        );
    }

    #[test]
    fn seasonal_assets_exist_for_every_app_icon_variant() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets");
        let default_ico = root.join("plinth.ico");
        let pride_ico = root.join("plinth-pride.ico");
        assert!(default_ico.is_file(), "missing {}", default_ico.display());
        assert!(pride_ico.is_file(), "missing {}", pride_ico.display());
        assert!(std::fs::metadata(&default_ico).unwrap().len() > 0);
        assert!(std::fs::metadata(&pride_ico).unwrap().len() > 0);

        assert!(
            SEASONAL_ICONS
                .iter()
                .any(|entry| entry.icon == plinth_core::AppIcon::Pride)
        );
    }
}
