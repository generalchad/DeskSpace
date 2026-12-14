//! The registered global hotkeys, one slot per `settings::HOTKEY_BINDINGS`
//! row. Start, Apply, and close share these bodies. Apply changes the
//! bindings as one set: two bindings can trade keys, and when one cannot be
//! registered every binding goes back to what it held.

use std::fmt::Display;

use deskspace_config::WindowSettings;
use deskspace_platform::{Hotkey, HotkeySpec, PlatformError, Ui, hotkey_id, parse_hotkey};

use crate::settings::HOTKEY_BINDINGS;

const HOTKEY_COUNT: usize = HOTKEY_BINDINGS.len();

/// The reason shown under each binding's field, in `HOTKEY_BINDINGS` order;
/// `None` for a binding that is fine. Boxed, as a `Result`'s error.
pub(super) type HotkeyErrors = Box<[Option<String>; HOTKEY_COUNT]>;

/// What registers and releases global hotkeys: `Ui` while DeskSpace runs, an
/// in-memory stand-in in tests.
pub(super) trait Registrar {
    type Error: Display;

    /// Registers `spec` under the platform registration `index`. Fails when
    /// any hotkey, DeskSpace's own included, already holds those keys.
    fn register(&mut self, index: i32, spec: HotkeySpec) -> Result<Hotkey, Self::Error>;

    fn unregister(&mut self, hotkey: Hotkey);
}

impl Registrar for Ui {
    type Error = PlatformError;

    fn register(&mut self, index: i32, spec: HotkeySpec) -> Result<Hotkey, PlatformError> {
        self.register_hotkey(index, spec)
    }

    fn unregister(&mut self, hotkey: Hotkey) {
        self.unregister_hotkey(hotkey);
    }
}

/// A hotkey Windows holds for a binding, and the keys it holds.
#[derive(Debug, Clone, Copy)]
struct Registration {
    hotkey: Hotkey,
    spec: HotkeySpec,
}

/// What each binding slot holds, if anything. A binding whose saved text is
/// set holds nothing when its keys were taken or the text is not a hotkey.
#[derive(Debug, Default)]
pub(super) struct Hotkeys([Option<Registration>; HOTKEY_COUNT]);

impl Hotkeys {
    /// Registers every binding from the saved settings. A binding that cannot
    /// be registered is logged and left unbound; the others still register.
    pub(super) fn register_all(&mut self, registrar: &mut impl Registrar, window: &WindowSettings) {
        self.unregister_all(registrar);
        for (slot, binding) in HOTKEY_BINDINGS.iter().enumerate() {
            let text = binding.text(window).trim();
            if text.is_empty() {
                continue;
            }
            let Some(spec) = parse_hotkey(text) else {
                tracing::warn!(hotkey = text, slot, "not a valid hotkey");
                continue;
            };
            if let Err(error) = self.try_register(registrar, slot, spec) {
                tracing::warn!(%error, hotkey = text, slot, "hotkey unavailable");
            }
        }
    }

    /// Unregisters every hotkey, as DeskSpace closes.
    pub(super) fn unregister_all(&mut self, registrar: &mut impl Registrar) {
        for registration in self.0.iter_mut().filter_map(Option::take) {
            registrar.unregister(registration.hotkey);
        }
    }

    /// Changes the bindings to `proposed`, one text per slot, as one set, and
    /// stores the texts in `window` once every binding holds its keys.
    ///
    /// Each binding whose keys change lets go of its old ones before any
    /// registers, so two bindings can trade keys. A text that is not a
    /// hotkey, or keys another binding keeps, refuses the set before anything
    /// changes. Keys another app holds undo every change made so far. Either
    /// way `window` keeps the texts in force, and the error names each field
    /// at fault, including a binding whose old keys were taken while it had
    /// let go of them, which is left unbound.
    pub(super) fn apply(
        &mut self,
        registrar: &mut impl Registrar,
        window: &mut WindowSettings,
        proposed: &[String; HOTKEY_COUNT],
    ) -> Result<(), HotkeyErrors> {
        let texts: [&str; HOTKEY_COUNT] = std::array::from_fn(|slot| proposed[slot].trim());
        let specs = self.validate(&texts)?;
        let changed: Vec<usize> = (0..HOTKEY_COUNT)
            .filter(|&slot| specs[slot] != self.spec(slot))
            .collect();
        let released: Vec<(usize, Registration)> = changed
            .iter()
            .filter_map(|&slot| Some((slot, self.0[slot].take()?)))
            .collect();
        for (_, registration) in &released {
            registrar.unregister(registration.hotkey);
        }
        for &slot in &changed {
            let Some(spec) = specs[slot] else {
                continue;
            };
            if let Err(error) = self.try_register(registrar, slot, spec) {
                let text = texts[slot];
                tracing::warn!(%error, hotkey = text, slot, "could not register hotkey");
                let mut errors = HotkeyErrors::default();
                errors[slot] = Some(format!("{text} is already in use by another app."));
                self.roll_back(registrar, &changed, released, window, &mut errors);
                return Err(errors);
            }
        }
        for (binding, text) in HOTKEY_BINDINGS.iter().zip(texts) {
            binding.set_text(window, text.to_owned());
        }
        Ok(())
    }

    /// Each proposed text as keys, or the reason under every field that
    /// cannot be used: text that is not a hotkey, or keys another binding
    /// keeps. A binding whose keys stay as registered keeps them, so the
    /// reason goes to the binding asking for them anew.
    fn validate(
        &self,
        texts: &[&str; HOTKEY_COUNT],
    ) -> Result<[Option<HotkeySpec>; HOTKEY_COUNT], HotkeyErrors> {
        let mut specs = [None; HOTKEY_COUNT];
        let mut errors = HotkeyErrors::default();
        for (slot, text) in texts.iter().enumerate() {
            if text.is_empty() {
                continue;
            }
            match parse_hotkey(text) {
                Some(spec) => specs[slot] = Some(spec),
                None => errors[slot] = Some(format!("\"{text}\" is not a valid hotkey.")),
            }
        }
        let (mut claimed, asking): (Vec<usize>, Vec<usize>) = (0..HOTKEY_COUNT)
            .filter(|&slot| specs[slot].is_some())
            .partition(|&slot| specs[slot] == self.spec(slot));
        for slot in asking {
            match claimed.iter().find(|&&owner| specs[owner] == specs[slot]) {
                Some(&owner) => {
                    let (text, label) = (texts[slot], HOTKEY_BINDINGS[owner].label);
                    errors[slot] = Some(format!("{text} is already used for \"{label}\"."));
                }
                None => claimed.push(slot),
            }
        }
        if errors.iter().any(Option::is_some) {
            Err(errors)
        } else {
            Ok(specs)
        }
    }

    /// Undoes a refused `apply`: releases what it registered, then registers
    /// the keys each `released` binding held. One whose keys another app took
    /// meanwhile is left unbound, and its field in `errors` says so.
    fn roll_back(
        &mut self,
        registrar: &mut impl Registrar,
        changed: &[usize],
        released: Vec<(usize, Registration)>,
        window: &WindowSettings,
        errors: &mut HotkeyErrors,
    ) {
        for &slot in changed {
            if let Some(registration) = self.0[slot].take() {
                registrar.unregister(registration.hotkey);
            }
        }
        for (slot, registration) in released {
            if let Err(error) = self.try_register(registrar, slot, registration.spec) {
                let text = HOTKEY_BINDINGS[slot].text(window).trim();
                tracing::warn!(%error, hotkey = text, slot, "could not restore hotkey");
                let lost = format!(
                    "{text} could not be restored and no longer works. \
                     Another app may be using it."
                );
                errors[slot] = Some(match errors[slot].take() {
                    Some(reason) => format!("{reason} {lost}"),
                    None => lost,
                });
            }
        }
    }

    fn try_register<R: Registrar>(
        &mut self,
        registrar: &mut R,
        slot: usize,
        spec: HotkeySpec,
    ) -> Result<(), R::Error> {
        let hotkey = registrar.register(hotkey_index(slot), spec)?;
        self.0[slot] = Some(Registration { hotkey, spec });
        Ok(())
    }

    /// The keys the binding in `slot` holds, if any.
    fn spec(&self, slot: usize) -> Option<HotkeySpec> {
        self.0[slot].map(|registration| registration.spec)
    }

    pub(super) fn is_registered(&self, slot: usize) -> bool {
        self.0[slot].is_some()
    }

    /// The binding slot whose hotkey has the platform id `id`.
    pub(super) fn slot_for(id: i32) -> Option<usize> {
        (0..HOTKEY_COUNT).find(|slot| hotkey_id(hotkey_index(*slot)) == id)
    }
}

/// The platform registration index of the binding in `slot`.
fn hotkey_index(slot: usize) -> i32 {
    i32::try_from(slot).expect("a handful of hotkey bindings")
}

/// Hotkeys held in memory the way Windows holds them: keys one hotkey holds
/// refuse every other, and keys in `others` belong to other apps.
#[cfg(test)]
#[derive(Debug, Default)]
pub(super) struct FakeRegistrar {
    /// What DeskSpace holds, by platform id.
    live: Vec<(i32, HotkeySpec)>,
    /// Keys other apps hold.
    pub(super) others: Vec<HotkeySpec>,
    /// Keys another app takes the moment DeskSpace lets go of them.
    pub(super) snatch: Vec<HotkeySpec>,
    /// Every register and unregister call, counted.
    pub(super) calls: usize,
}

#[cfg(test)]
impl FakeRegistrar {
    /// The keys DeskSpace holds for the binding in `slot`.
    pub(super) fn keys(&self, slot: usize) -> Option<HotkeySpec> {
        let id = hotkey_id(hotkey_index(slot));
        self.live
            .iter()
            .find(|(live, _)| *live == id)
            .map(|(_, spec)| *spec)
    }
}

#[cfg(test)]
impl Registrar for FakeRegistrar {
    type Error = &'static str;

    fn register(&mut self, index: i32, spec: HotkeySpec) -> Result<Hotkey, &'static str> {
        self.calls += 1;
        let id = hotkey_id(index);
        assert!(
            self.live.iter().all(|(live, _)| *live != id),
            "id {id} registered twice"
        );
        let held = self.live.iter().any(|(_, keys)| *keys == spec);
        if held || self.others.contains(&spec) {
            return Err("hotkey is already registered");
        }
        self.live.push((id, spec));
        Ok(Hotkey { id })
    }

    fn unregister(&mut self, hotkey: Hotkey) {
        self.calls += 1;
        let at = self
            .live
            .iter()
            .position(|(id, _)| *id == hotkey.id)
            .expect("only a registered hotkey is released");
        let (_, spec) = self.live.remove(at);
        if self.snatch.contains(&spec) {
            self.others.push(spec);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> HotkeySpec {
        parse_hotkey(text).expect("a hotkey")
    }

    /// A window whose first bindings hold `texts`, the rest unbound.
    fn window_with(texts: &[&str]) -> WindowSettings {
        let mut window = WindowSettings::default();
        for (slot, binding) in HOTKEY_BINDINGS.iter().enumerate() {
            let text = texts.get(slot).copied().unwrap_or_default();
            binding.set_text(&mut window, text.to_owned());
        }
        window
    }

    /// Bindings 0 and 1 registered as Ctrl+F1 and Ctrl+F2.
    fn two_bound() -> (Hotkeys, FakeRegistrar, WindowSettings) {
        started(FakeRegistrar::default())
    }

    fn started(mut registrar: FakeRegistrar) -> (Hotkeys, FakeRegistrar, WindowSettings) {
        let window = window_with(&["Ctrl+F1", "Ctrl+F2"]);
        let mut hotkeys = Hotkeys::default();
        hotkeys.register_all(&mut registrar, &window);
        (hotkeys, registrar, window)
    }

    /// The window's texts with `changes` made, as the session proposes them.
    fn proposal(window: &WindowSettings, changes: &[(usize, &str)]) -> [String; HOTKEY_COUNT] {
        let mut texts = std::array::from_fn(|slot| HOTKEY_BINDINGS[slot].text(window).to_owned());
        for &(slot, text) in changes {
            texts[slot] = text.to_owned();
        }
        texts
    }

    fn texts(window: &WindowSettings) -> Vec<&str> {
        HOTKEY_BINDINGS
            .iter()
            .map(|binding| binding.text(window))
            .collect()
    }

    #[test]
    fn slot_for_finds_each_binding_by_its_platform_id() {
        for slot in 0..HOTKEY_COUNT {
            assert_eq!(Hotkeys::slot_for(hotkey_id(hotkey_index(slot))), Some(slot));
        }
        assert_eq!(
            Hotkeys::slot_for(hotkey_id(hotkey_index(HOTKEY_COUNT))),
            None
        );
    }

    #[test]
    fn a_set_refused_on_its_second_change_puts_every_binding_back() {
        let (mut hotkeys, mut registrar, mut window) = two_bound();
        registrar.others.push(keys("Ctrl+F12"));
        let proposed = proposal(&window, &[(0, "Ctrl+F11"), (1, "Ctrl+F12")]);

        let errors = hotkeys
            .apply(&mut registrar, &mut window, &proposed)
            .unwrap_err();

        assert_eq!(errors[0], None);
        assert_eq!(
            errors[1].as_deref(),
            Some("Ctrl+F12 is already in use by another app.")
        );
        assert_eq!(
            registrar.keys(0),
            Some(keys("Ctrl+F1")),
            "the first is back"
        );
        assert_eq!(registrar.keys(1), Some(keys("Ctrl+F2")));
        assert!(hotkeys.is_registered(0) && hotkeys.is_registered(1));
        assert_eq!(texts(&window)[..2], ["Ctrl+F1", "Ctrl+F2"]);
    }

    #[test]
    fn two_bindings_can_trade_keys() {
        let (mut hotkeys, mut registrar, mut window) = two_bound();
        let proposed = proposal(&window, &[(0, "Ctrl+F2"), (1, "Ctrl+F1")]);

        hotkeys
            .apply(&mut registrar, &mut window, &proposed)
            .unwrap();

        assert_eq!(registrar.keys(0), Some(keys("Ctrl+F2")));
        assert_eq!(registrar.keys(1), Some(keys("Ctrl+F1")));
        assert_eq!(texts(&window)[..2], ["Ctrl+F2", "Ctrl+F1"]);
    }

    #[test]
    fn keys_two_bindings_ask_for_are_refused_on_the_field_that_asks() {
        let (mut hotkeys, mut registrar, mut window) = two_bound();
        let calls = registrar.calls;

        let later = proposal(&window, &[(1, "ctrl+f1")]);
        let errors = hotkeys
            .apply(&mut registrar, &mut window, &later)
            .unwrap_err();
        assert_eq!(errors[0], None, "the binding keeping its keys is fine");
        assert_eq!(
            errors[1].as_deref(),
            Some("ctrl+f1 is already used for \"Show or hide spaces\".")
        );

        let earlier = proposal(&window, &[(0, "Ctrl+F2")]);
        let errors = hotkeys
            .apply(&mut registrar, &mut window, &earlier)
            .unwrap_err();
        assert_eq!(
            errors[0].as_deref(),
            Some("Ctrl+F2 is already used for \"Create a new space\".")
        );
        assert_eq!(errors[1], None);

        let both = proposal(&window, &[(2, "Ctrl+F9"), (3, "Ctrl+F9")]);
        let errors = hotkeys
            .apply(&mut registrar, &mut window, &both)
            .unwrap_err();
        assert_eq!(errors[2], None, "the first to ask gets the keys");
        assert_eq!(
            errors[3].as_deref(),
            Some("Ctrl+F9 is already used for \"Open settings\".")
        );

        assert_eq!(registrar.calls, calls, "nothing was registered or released");
        assert_eq!(texts(&window)[..4], ["Ctrl+F1", "Ctrl+F2", "", ""]);
    }

    #[test]
    fn text_that_is_not_a_hotkey_changes_nothing() {
        let (mut hotkeys, mut registrar, mut window) = two_bound();
        let calls = registrar.calls;
        let proposed = proposal(&window, &[(0, "Bogus"), (1, "Ctrl+F3")]);

        let errors = hotkeys
            .apply(&mut registrar, &mut window, &proposed)
            .unwrap_err();

        assert_eq!(
            errors[0].as_deref(),
            Some("\"Bogus\" is not a valid hotkey.")
        );
        assert_eq!(errors[1], None);
        assert_eq!(registrar.calls, calls);
        assert_eq!(
            registrar.keys(1),
            Some(keys("Ctrl+F2")),
            "the valid change waits"
        );
        assert_eq!(texts(&window)[..2], ["Ctrl+F1", "Ctrl+F2"]);
    }

    #[test]
    fn clearing_a_binding_releases_its_keys() {
        let (mut hotkeys, mut registrar, mut window) = two_bound();
        let proposed = proposal(&window, &[(0, "  ")]);

        hotkeys
            .apply(&mut registrar, &mut window, &proposed)
            .unwrap();

        assert_eq!(registrar.keys(0), None);
        assert!(!hotkeys.is_registered(0));
        assert_eq!(texts(&window)[..2], ["", "Ctrl+F2"]);
    }

    #[test]
    fn a_binding_kept_as_it_is_is_not_registered_again() {
        let (mut hotkeys, mut registrar, mut window) = two_bound();
        let calls = registrar.calls;
        let proposed = proposal(&window, &[(0, " ctrl+f1 ")]);

        hotkeys
            .apply(&mut registrar, &mut window, &proposed)
            .unwrap();

        assert_eq!(registrar.calls, calls);
        assert_eq!(texts(&window)[0], "ctrl+f1", "the text is kept as typed");
    }

    #[test]
    fn a_binding_unavailable_at_start_is_tried_again_on_apply() {
        let held = FakeRegistrar {
            others: vec![keys("Ctrl+F1")],
            ..FakeRegistrar::default()
        };
        let (mut hotkeys, mut registrar, mut window) = started(held);
        assert!(!hotkeys.is_registered(0));
        let proposed = proposal(&window, &[(1, "Ctrl+F3")]);

        let errors = hotkeys
            .apply(&mut registrar, &mut window, &proposed)
            .unwrap_err();
        assert_eq!(
            errors[0].as_deref(),
            Some("Ctrl+F1 is already in use by another app.")
        );
        assert_eq!(errors[1], None);
        assert_eq!(registrar.keys(0), None, "it stays unbound, as it was");
        assert_eq!(registrar.keys(1), Some(keys("Ctrl+F2")));
        assert_eq!(texts(&window)[..2], ["Ctrl+F1", "Ctrl+F2"]);

        registrar.others.clear();
        hotkeys
            .apply(&mut registrar, &mut window, &proposed)
            .unwrap();
        assert_eq!(registrar.keys(0), Some(keys("Ctrl+F1")));
        assert_eq!(registrar.keys(1), Some(keys("Ctrl+F3")));
    }

    #[test]
    fn a_corrected_set_applies_after_a_refusal() {
        let (mut hotkeys, mut registrar, mut window) = two_bound();
        registrar.others.push(keys("Ctrl+F12"));
        let refused = proposal(&window, &[(0, "Ctrl+F11"), (1, "Ctrl+F12")]);
        hotkeys
            .apply(&mut registrar, &mut window, &refused)
            .unwrap_err();

        let corrected = proposal(&window, &[(0, "Ctrl+F11"), (1, "Ctrl+F3")]);
        hotkeys
            .apply(&mut registrar, &mut window, &corrected)
            .unwrap();

        assert_eq!(registrar.keys(0), Some(keys("Ctrl+F11")));
        assert_eq!(registrar.keys(1), Some(keys("Ctrl+F3")));
        assert_eq!(texts(&window)[..2], ["Ctrl+F11", "Ctrl+F3"]);
    }

    #[test]
    fn old_keys_taken_while_released_are_reported_and_left_unbound() {
        let (mut hotkeys, mut registrar, mut window) = two_bound();
        registrar.snatch.extend([keys("Ctrl+F1"), keys("Ctrl+F2")]);
        registrar.others.push(keys("Ctrl+F12"));
        let proposed = proposal(&window, &[(0, "Ctrl+F11"), (1, "Ctrl+F12")]);

        let errors = hotkeys
            .apply(&mut registrar, &mut window, &proposed)
            .unwrap_err();

        assert_eq!(
            errors[0].as_deref(),
            Some(
                "Ctrl+F1 could not be restored and no longer works. \
                 Another app may be using it."
            )
        );
        assert_eq!(
            errors[1].as_deref(),
            Some(
                "Ctrl+F12 is already in use by another app. \
                 Ctrl+F2 could not be restored and no longer works. \
                 Another app may be using it."
            )
        );
        assert!(!hotkeys.is_registered(0) && !hotkeys.is_registered(1));
        assert_eq!(registrar.keys(0), None);
        assert_eq!(registrar.keys(1), None);
        assert_eq!(
            texts(&window)[..2],
            ["Ctrl+F1", "Ctrl+F2"],
            "nothing applied"
        );
    }
}
