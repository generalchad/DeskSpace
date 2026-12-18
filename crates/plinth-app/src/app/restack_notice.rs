//! The one-time tray notification when re-stacking pauses because another app
//! keeps moving windows over the desktop.

use std::time::Duration;

use plinth_platform::Ui;

use super::App;

/// The notification's title and body for the app in front, if it could be
/// read, and how long re-stacking paused.
fn restack_notice(app: Option<&str>, paused_for: Duration) -> (String, String) {
    let seconds = paused_for.as_secs();
    let subject = app.unwrap_or("Another app");
    let body = format!(
        "{subject} kept moving windows over the desktop, so Plinth stopped keeping spaces in place for {seconds} seconds. They settle again at the next window switch."
    );
    ("Plinth paused to stop flickering".to_string(), body)
}

impl App {
    /// Handles `Event::RestackPaused`: logs the app that tripped the breaker
    /// and, once per session, notifies the user from the tray.
    pub(crate) fn on_restack_paused(
        &mut self,
        ui: &mut Ui,
        app: Option<&str>,
        paused_for: Duration,
    ) {
        tracing::warn!(
            app = app.unwrap_or("unknown"),
            seconds = paused_for.as_secs(),
            "re-stacking paused"
        );
        if !self.restack_notice_shown {
            self.restack_notice_shown = true;
            let (title, body) = restack_notice(app, paused_for);
            ui.notify(&title, &body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restack_notice_names_the_app_and_the_pause() {
        let (title, body) = restack_notice(Some("CrimsonDesert.exe"), Duration::from_secs(30));
        assert_eq!(title, "Plinth paused to stop flickering");
        assert!(body.starts_with("CrimsonDesert.exe kept moving windows"));
        assert!(body.contains("30 seconds"));
        assert!(body.ends_with("They settle again at the next window switch."));
    }

    #[test]
    fn restack_notice_without_an_app_still_names_the_pause() {
        let (title, body) = restack_notice(None, Duration::from_secs(30));
        assert_eq!(title, "Plinth paused to stop flickering");
        assert!(body.starts_with("Another app kept moving windows"));
        assert!(body.contains("30 seconds"));
    }

    #[test]
    fn a_long_app_name_still_fits_the_tray_body() {
        let app = "a".repeat(60);
        let (_, body) = restack_notice(Some(&app), Duration::from_secs(30));
        assert!(body.encode_utf16().count() <= 255);
    }
}
