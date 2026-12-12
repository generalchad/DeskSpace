use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use deskspace_platform::{Placement, VERBS, Verb, VerbError};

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
    name = "deskspace",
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
        help = "Show spaces: signal a running DeskSpace, or start with them shown"
    )]
    pub show: bool,

    #[arg(
        long,
        help = "Open a new space: signal a running DeskSpace, or start with one"
    )]
    pub new_space: bool,

    #[arg(
        long,
        help = "Open settings: signal a running DeskSpace, or start with them open"
    )]
    pub settings: bool,

    #[arg(
        long,
        value_name = "VERB",
        num_args = 1..,
        help = "Send a verb and its arguments to the running DeskSpace, or start and do it",
        long_help = verb_help()
    )]
    pub verb: Option<Vec<String>>,

    #[arg(long, help = "Do not populate spaces from the desktop folder")]
    pub no_icons: bool,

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
    /// icons and drawing the loose items on DeskSpace's own layer (M2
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
        "Send a verb and its arguments to the running DeskSpace for this settings \
         file, or start DeskSpace and do it when none is running.\n\nVerbs:",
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
        Cli::try_parse_from(std::iter::once("deskspace").chain(args.iter().copied()))
            .unwrap_or_else(|error| panic!("{args:?}: {error}"))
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
        assert!(Cli::try_parse_from(["deskspace", "--verb"]).is_err());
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
