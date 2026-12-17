use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use plinth_platform::{Placement, VERBS, Verb, VerbError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PlacementArg {
    TopLevel,
    DesktopBackground,
    DesktopForeground,
}

impl From<PlacementArg> for Placement {
    fn from(value: PlacementArg) -> Self {
        match value {
            PlacementArg::TopLevel => Placement::TopLevel,
            PlacementArg::DesktopBackground => Placement::DesktopBackground,
            PlacementArg::DesktopForeground => Placement::DesktopForeground,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "plinth",
    version,
    about = "A free and open-source desktop space organizer for Windows"
)]
pub struct Cli {
    #[arg(
        long,
        value_name = "FILE",
        help = "Path to an explicit configuration file"
    )]
    pub config: Option<PathBuf>,

    #[arg(
        long,
        value_enum,
        help = "Where space windows live; defaults to top-level (desktop-hosted \
                spaces are opaque, with no blur)"
    )]
    pub placement: Option<PlacementArg>,

    #[arg(long, help = "Ignore the saved configuration and start fresh")]
    pub reset: bool,

    #[arg(long, help = "Start with spaces hidden")]
    pub hidden: bool,

    #[arg(
        long,
        help = "Show spaces: signal a running Plinth, or start with them shown"
    )]
    pub show: bool,

    #[arg(
        long,
        help = "Open a new space: signal a running Plinth, or start with one"
    )]
    pub new_space: bool,

    #[arg(
        long,
        help = "Open settings: signal a running Plinth, or start with them open"
    )]
    pub settings: bool,

    #[arg(
        long,
        value_name = "VERB",
        num_args = 1..,
        help = "Send a verb and its arguments to the running Plinth, or start and do it",
        long_help = verb_help()
    )]
    pub verb: Option<Vec<String>>,

    #[arg(
        long,
        help = "Skip welcome and leave desktop items in place on first launch"
    )]
    pub no_icons: bool,

    /// Let dev.ps1 exercise first launch without prompting other --config callers.
    #[arg(long, hide = true)]
    pub welcome: bool,

    #[arg(
        long,
        help = "Make spaces click-through (display only, no interaction)"
    )]
    pub click_through: bool,

    /// Development aid: keep spaces above other windows so their appearance
    /// can be checked without uncovering the desktop.
    #[arg(long, hide = true)]
    pub on_top: bool,

    /// Development aid: open the debug window, with a live log console and
    /// test tools (ROADMAP D14).
    #[arg(long, hide = true)]
    pub debug: bool,

    /// Development aid: draw the loose desktop items on a chrome-less layer
    /// window (M2 takeover). Additive: Explorer still draws its own icons.
    #[arg(long, hide = true)]
    pub takeover_layer: bool,

    /// Development aid: take over the desktop icon layer, hiding Explorer's
    /// icons and drawing the loose items on Plinth's own layer (M2
    /// takeover).
    #[arg(long, hide = true)]
    pub takeover: bool,

    #[arg(short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,
}

impl Cli {
    /// The placement from `--placement`, if the user chose one.
    pub fn placement(&self) -> Option<Placement> {
        self.placement.map(Placement::from)
    }

    /// Rebuild the launch context after a failed install. Destructure every
    /// field so a new option has to choose whether it survives a restart.
    pub fn relaunch_args(&self) -> Vec<OsString> {
        let Self {
            config,
            placement,
            hidden,
            no_icons,
            click_through,
            on_top,
            debug,
            takeover_layer,
            takeover,
            verbose,
            reset: _,
            welcome: _,
            show: _,
            new_space: _,
            settings: _,
            verb: _,
        } = self;
        let mut args = Vec::new();
        if let Some(path) = config {
            let mut option = OsString::from("--config=");
            option.push(path);
            args.push(option);
        }
        if let Some(placement) = placement {
            args.push("--placement".into());
            args.push(
                placement
                    .to_possible_value()
                    .expect("placement CLI value")
                    .get_name()
                    .into(),
            );
        }
        for (enabled, flag) in [
            (hidden, "--hidden"),
            (no_icons, "--no-icons"),
            (click_through, "--click-through"),
            (on_top, "--on-top"),
            (debug, "--debug"),
            (takeover_layer, "--takeover-layer"),
            (takeover, "--takeover"),
        ] {
            if *enabled {
                args.push(flag.into());
            }
        }
        args.extend(std::iter::repeat_n(
            OsString::from("-v"),
            usize::from(*verbose),
        ));
        args
    }

    /// The verbs this launch asks for, in the order they are sent: `--show`,
    /// `--new-space`, `--settings`, then `--verb`'s.
    pub fn verbs(&self) -> Result<Vec<Verb>, VerbError> {
        let mut verbs = Vec::new();
        if self.show {
            verbs.push(Verb::Show);
        }
        if self.new_space {
            verbs.push(Verb::NewSpace);
        }
        if self.settings {
            verbs.push(Verb::Settings);
        }
        if let Some(args) = &self.verb {
            verbs.push(Verb::parse(args)?);
        }
        Ok(verbs)
    }
}

/// `--verb`'s long help, which lists `VERBS`.
fn verb_help() -> String {
    let width = VERBS
        .iter()
        .map(|spec| spec.usage().len())
        .max()
        .unwrap_or(0);
    let mut help = String::from(
        "Send a verb and its arguments to the running Plinth for this settings \
         file, or start Plinth and do it when none is running.\n\nVerbs:",
    );
    for spec in VERBS {
        help.push_str(&format!("\n  {:<width$}  {}", spec.usage(), spec.help));
    }
    help
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("plinth").chain(args.iter().copied()))
            .unwrap_or_else(|error| panic!("{args:?}: {error}"))
    }

    #[test]
    fn relaunch_round_trips_options_without_repeating_actions() {
        for verb in ["import-settings", "export-settings", "apply-theme"] {
            let cli = parse(&[
                "--reset",
                "--new-space",
                "--show",
                "--settings",
                "--verb",
                verb,
                "a folder/a pack.toml",
                "--config",
                "another folder/my layout.toml",
                "--placement",
                "desktop-background",
                "-vv",
                "--verbose",
                "--hidden",
                "--no-icons",
                "--click-through",
                "--on-top",
                "--debug",
                "--takeover-layer",
                "--takeover",
            ]);
            assert_eq!(cli.verbs().unwrap().len(), 4);
            let restarted = restart(&cli);
            assert_eq!(restarted.config, cli.config);
            assert_eq!(restarted.placement, cli.placement);
            assert_eq!(restarted.verbose, 3);
            assert!(restarted.hidden && restarted.no_icons && restarted.click_through);
            assert!(
                restarted.on_top
                    && restarted.debug
                    && restarted.takeover_layer
                    && restarted.takeover
            );
        }
        for args in [
            &["--verb", "new-space"][..],
            &["--verb", "hide"],
            &["--reset"],
            &[],
        ] {
            let cli = parse(args);
            assert!(cli.relaunch_args().is_empty());
            restart(&cli);
        }
    }

    fn restart(cli: &Cli) -> Cli {
        let restarted = Cli::try_parse_from(
            std::iter::once(OsString::from("plinth")).chain(cli.relaunch_args()),
        )
        .unwrap();
        assert!(!restarted.reset);
        assert_eq!(restarted.verbs(), Ok(Vec::new()));
        restarted
    }

    #[test]
    fn relaunch_preserves_native_config_paths_even_when_they_look_like_flags() {
        use std::os::windows::ffi::OsStringExt;
        let mut arg = OsString::from("--config=--");
        arg.push(OsString::from_wide(&[0xd800]));
        arg.push(".toml");
        let cli = Cli::try_parse_from([OsString::from("plinth"), arg]).unwrap();
        assert_eq!(restart(&cli).config, cli.config);
    }

    #[test]
    fn a_plain_launch_asks_for_no_verb() {
        assert_eq!(parse(&[]).verbs(), Ok(Vec::new()));
    }

    #[test]
    fn the_flags_are_verbs() {
        assert_eq!(parse(&["--show"]).verbs(), Ok(vec![Verb::Show]));
        assert_eq!(parse(&["--new-space"]).verbs(), Ok(vec![Verb::NewSpace]));
        assert_eq!(parse(&["--settings"]).verbs(), Ok(vec![Verb::Settings]));
    }

    #[test]
    fn a_verb_is_read_from_its_name() {
        assert_eq!(parse(&["--verb", "show"]).verbs(), Ok(vec![Verb::Show]));
        assert_eq!(
            parse(&["--verb", "new-space"]).verbs(),
            Ok(vec![Verb::NewSpace])
        );
    }

    #[test]
    fn the_flags_go_first_then_the_verb() {
        assert_eq!(
            parse(&["--verb", "show", "--settings", "--new-space"]).verbs(),
            Ok(vec![Verb::NewSpace, Verb::Settings, Verb::Show])
        );
    }

    #[test]
    fn a_verb_ends_at_the_next_flag() {
        let cli = parse(&["--verb", "new-space", "--config", "scratch.toml"]);
        assert_eq!(cli.verbs(), Ok(vec![Verb::NewSpace]));
        assert_eq!(cli.config, Some(PathBuf::from("scratch.toml")));
    }

    #[test]
    fn an_unknown_verb_or_a_wrong_count_is_an_error() {
        assert!(matches!(
            parse(&["--verb", "shw"]).verbs(),
            Err(VerbError::Unknown(_))
        ));
        assert!(matches!(
            parse(&["--verb", "show", "now"]).verbs(),
            Err(VerbError::Arguments(_))
        ));
    }

    #[test]
    fn verb_needs_a_name() {
        assert!(Cli::try_parse_from(["plinth", "--verb"]).is_err());
    }

    #[test]
    fn the_help_lists_every_verb() {
        let help = verb_help();
        for spec in VERBS {
            assert!(help.contains(&spec.usage()), "{help}");
            assert!(help.contains(spec.help), "{help}");
        }
    }
}
