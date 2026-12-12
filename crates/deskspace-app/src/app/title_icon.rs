//! The title icon as a button while a space's title is renamed (ROADMAP D16,
//! D26): a press on it opens the icon picker and leaves the rename open
//! behind it.

use deskspace_core::SpaceId;
use deskspace_core::geometry::Point;
use deskspace_platform::{MouseButton, SpaceEvent, Ui};

use super::rename::EditTarget;
use super::{App, Surface};

impl App {
    /// Whether `event` is a left press on the title icon button of `surface`.
    /// When it is, opens the icon picker and returns true, so the caller does
    /// not commit the rename.
    pub(super) fn title_icon_pressed(
        &mut self,
        ui: &mut Ui,
        surface: Surface,
        event: &SpaceEvent,
    ) -> bool {
        let Some(id) = self.title_icon_press_target(surface, event) else {
            return false;
        };
        self.pick_space_icon(ui, id);
        true
    }

    fn title_icon_press_target(&self, surface: Surface, event: &SpaceEvent) -> Option<SpaceId> {
        let SpaceEvent::MouseDown {
            x,
            y,
            button: MouseButton::Left,
            ..
        } = event
        else {
            return None;
        };
        let Surface::Space(id) = surface else {
            return None;
        };
        self.title_icon_button_at(id, Point::new(*x, *y))
            .then_some(id)
    }

    /// Whether `point` is on the title icon button of `id`, which exists only
    /// while that space's title is being renamed.
    pub(super) fn title_icon_button_at(&self, id: SpaceId, point: Point) -> bool {
        let renaming = self.edit.session().is_some_and(|session| {
            session.surface == Surface::Space(id) && session.target == EditTarget::Title
        });
        let Some((space, rect)) = self.config.desktop.space(id).zip(self.title_icon_rect(id))
        else {
            return false;
        };
        let origin = space.rect().origin();
        renaming && rect.offset(origin.x, origin.y).contains(point)
    }
}

#[cfg(test)]
mod tests {
    use deskspace_config::{Config, ConfigStore};
    use deskspace_core::Rect;
    use deskspace_platform::TextEdit;

    use crate::app::rename::{EditSession, EditTarget};
    use crate::fixtures;

    use super::*;

    fn app_renaming_title() -> (App, SpaceId, Rect) {
        let store = ConfigStore::with_path("C:/nowhere/deskspace.toml");
        let mut app = App::new(Config::new(), store, false);
        let id = fixtures::create_space(
            &mut app.config.desktop,
            "Work",
            Rect::new(100, 200, 300, 180),
        );
        app.edit.begin(EditSession {
            surface: Surface::Space(id),
            target: EditTarget::Title,
            text: TextEdit::new("Work"),
        });
        let rect = app.title_icon_rect(id).expect("the space has a title icon");
        (app, id, rect)
    }

    #[test]
    fn the_title_icon_is_a_button_only_during_that_titles_rename() {
        let (mut app, id, rect) = app_renaming_title();
        let origin = app.config.desktop.space(id).unwrap().rect().origin();
        let on_icon = Point::new(origin.x + rect.x + 1, origin.y + rect.y + 1);
        let outside = Point::new(origin.x + rect.right(), origin.y + rect.y + 1);

        assert!(app.title_icon_button_at(id, on_icon));
        assert!(!app.title_icon_button_at(id, outside), "outside the button");

        let other = fixtures::create_space(
            &mut app.config.desktop,
            "Other",
            Rect::new(500, 200, 300, 180),
        );
        app.edit.begin(EditSession {
            surface: Surface::Space(other),
            target: EditTarget::Title,
            text: TextEdit::new("Other"),
        });
        assert!(!app.title_icon_button_at(id, on_icon), "another title");

        app.edit.take();
        assert!(!app.title_icon_button_at(id, on_icon), "no rename");
    }

    #[test]
    fn only_a_left_press_on_the_icon_has_a_title_icon_target() {
        let (app, id, rect) = app_renaming_title();
        let origin = app.config.desktop.space(id).unwrap().rect().origin();
        let x = origin.x + rect.x + 1;
        let y = origin.y + rect.y + 1;

        let left = SpaceEvent::MouseDown {
            x,
            y,
            button: MouseButton::Left,
            ctrl: false,
            shift: false,
        };
        assert_eq!(
            app.title_icon_press_target(Surface::Space(id), &left),
            Some(id)
        );
        assert_eq!(
            app.title_icon_press_target(Surface::Desktop, &left),
            None,
            "the desktop has no title icon"
        );

        let right = SpaceEvent::MouseDown {
            x,
            y,
            button: MouseButton::Right,
            ctrl: false,
            shift: false,
        };
        assert_eq!(
            app.title_icon_press_target(Surface::Space(id), &right),
            None,
            "only the left button opens the picker"
        );
        assert_eq!(
            app.title_icon_press_target(Surface::Space(id), &SpaceEvent::MouseMove { x, y }),
            None,
            "hovering is not a press"
        );
    }
}
