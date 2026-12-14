//! Application icon variants and the calendar schedule for seasonal swaps.

/// An embedded application icon variant compiled into the executable.
///
/// Resource IDs must stay aligned with the icon table in `crates/plinth-app/build.rs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppIcon {
    /// The regular Roman Pompeian blue column plinth icon (executable icon resource 1).
    #[default]
    Default,
    /// The Pride Month diagonal rainbow column plinth icon (resource 2).
    Pride,
}

impl AppIcon {
    /// Win32 integer icon resource identifier embedded by `build.rs`.
    pub const fn resource_id(self) -> u16 {
        match self {
            Self::Default => 1,
            Self::Pride => 2,
        }
    }
}

/// An inclusive local-calendar month/day span, including spans that wrap
/// across New Year's Eve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarWindow {
    pub start_month: u32,
    pub start_day: u32,
    pub end_month: u32,
    pub end_day: u32,
}

impl CalendarWindow {
    /// Whether `month` (`1..=12`) and `day` (`1..=31`) fall inside this window.
    pub const fn contains(&self, month: u32, day: u32) -> bool {
        if month < 1 || month > 12 || day < 1 || day > 31 {
            return false;
        }
        let date = month * 100 + day;
        let start = self.start_month * 100 + self.start_day;
        let end = self.end_month * 100 + self.end_day;
        if start <= end {
            start <= date && date <= end
        } else {
            date >= start || date <= end
        }
    }
}

/// One seasonal or holiday application icon override.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeasonalIcon {
    /// Human-readable name for logs and tests.
    pub name: &'static str,
    /// Inclusive local-date window during which `icon` is active.
    pub window: CalendarWindow,
    /// Icon variant shown while `window` contains today's local date.
    pub icon: AppIcon,
}

/// Active seasonal icon overrides, checked in order; the first match wins.
pub const SEASONAL_ICONS: &[SeasonalIcon] = &[SeasonalIcon {
    name: "Pride Month",
    window: CalendarWindow {
        start_month: 6,
        start_day: 1,
        end_month: 6,
        end_day: 30,
    },
    icon: AppIcon::Pride,
}];

/// Which application icon should be shown for local calendar `month` and `day`.
pub fn app_icon_for_date(month: u32, day: u32) -> AppIcon {
    SEASONAL_ICONS
        .iter()
        .find(|entry| entry.window.contains(month, day))
        .map_or(AppIcon::Default, |entry| entry.icon)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn default_icon_has_resource_id_one_and_ids_are_unique() {
        assert_eq!(AppIcon::default(), AppIcon::Default);
        assert_eq!(AppIcon::Default.resource_id(), 1);

        let all = [AppIcon::Default, AppIcon::Pride];
        let ids: HashSet<u16> = all.iter().map(|icon| icon.resource_id()).collect();
        assert_eq!(ids.len(), all.len());
        assert!(!ids.contains(&0));
    }

    #[test]
    fn pride_month_is_active_throughout_june_and_not_adjacent_days() {
        assert_eq!(app_icon_for_date(5, 31), AppIcon::Default);
        for day in 1..=30 {
            assert_eq!(app_icon_for_date(6, day), AppIcon::Pride, "June {day}");
        }
        assert_eq!(app_icon_for_date(7, 1), AppIcon::Default);
        assert_eq!(app_icon_for_date(12, 14), AppIcon::Default);
    }

    #[test]
    fn calendar_window_handles_single_day_and_year_wrapping_spans() {
        let single = CalendarWindow {
            start_month: 10,
            start_day: 31,
            end_month: 10,
            end_day: 31,
        };
        assert!(!single.contains(10, 30));
        assert!(single.contains(10, 31));
        assert!(!single.contains(11, 1));

        let winter = CalendarWindow {
            start_month: 12,
            start_day: 20,
            end_month: 1,
            end_day: 2,
        };
        assert!(!winter.contains(12, 19));
        assert!(winter.contains(12, 20));
        assert!(winter.contains(12, 31));
        assert!(winter.contains(1, 1));
        assert!(winter.contains(1, 2));
        assert!(!winter.contains(1, 3));

        assert!(!winter.contains(0, 1));
        assert!(!winter.contains(13, 1));
        assert!(!winter.contains(1, 0));
        assert!(!winter.contains(1, 32));
    }
}
