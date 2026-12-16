//! The settings window's pages, and the categories pane's groups: which pages
//! each scope lists, under which titles, in order. The groups are the one
//! source for both the pane's rows and `listed_pages`, so the two cannot
//! disagree.

use super::ScopeKind;

/// A settings page. Every page is built for every scope, in `ALL`'s order, so
/// the form keeps its shape; `nav_groups` says which a scope lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    // A look's pages, which a space can override.
    Theme,
    Background,
    Border,
    Icons,
    // All spaces' other pages.
    Fonts,
    NewSpaces,
    NewLenses,
    // Existing page indices stay stable across category changes.
    General,
    Desktop,
    Animations,
    Hotkeys,
    About,
    // A space's own pages; Folder is a lens's.
    Folder,
    View,
    Tabs,
    Items,
    Backup,
    Moving,
    Zoom,
    SpaceIcons,
    Privacy,
    SpacePrivacy,
    Folding,
    SpaceFolding,
}

impl Page {
    pub const ALL: [Self; 24] = [
        Self::Theme,
        Self::Background,
        Self::Border,
        Self::Icons,
        Self::Fonts,
        Self::NewSpaces,
        Self::NewLenses,
        Self::General,
        Self::Desktop,
        Self::Animations,
        Self::Hotkeys,
        Self::About,
        Self::Folder,
        Self::View,
        Self::Tabs,
        Self::Items,
        Self::Backup,
        Self::Moving,
        Self::Zoom,
        Self::SpaceIcons,
        Self::Privacy,
        Self::SpacePrivacy,
        Self::Folding,
        Self::SpaceFolding,
    ];

    /// The look pages, which a space can override.
    pub const LOOK: [Self; 4] = [Self::Theme, Self::Background, Self::Border, Self::Icons];

    /// The page's index in the form.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// One titled group of the categories pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NavGroup {
    /// Empty leaves out the title row.
    pub(super) title: &'static str,
    /// In the order the pane lists them.
    pub(super) pages: Vec<Page>,
}

impl NavGroup {
    fn new(title: &'static str, pages: impl IntoIterator<Item = Page>) -> Self {
        Self {
            title,
            pages: pages.into_iter().collect(),
        }
    }
}

/// The groups `scope` lists. A space lists its own pages first, then its
/// look; a lens's own pages start with its folder, which makes it that lens.
pub(super) fn nav_groups(scope: ScopeKind) -> Vec<NavGroup> {
    use Page::{
        About, Animations, Backup, Desktop, Folder, Folding, Fonts, General, Hotkeys, Items,
        Moving, NewLenses, NewSpaces, Privacy, SpaceFolding, SpaceIcons, SpacePrivacy, Tabs, View,
        Zoom,
    };
    let look = NavGroup::new("Appearance", Page::LOOK);
    match scope {
        ScopeKind::App => vec![NavGroup::new(
            "",
            [General, Desktop, Hotkeys, Backup, About],
        )],
        ScopeKind::AllSpaces => vec![
            NavGroup::new(
                "Appearance",
                Page::LOOK.into_iter().chain([Fonts, SpaceIcons]),
            ),
            NavGroup::new("Behavior", [Animations, Folding, Moving, Zoom]),
            NavGroup::new("Privacy", [Privacy]),
            NavGroup::new("Defaults", [NewSpaces, NewLenses]),
        ],
        ScopeKind::Space => vec![
            NavGroup::new(
                "This space",
                [View, SpaceFolding, Tabs, Items, SpacePrivacy, Animations],
            ),
            look,
        ],
        ScopeKind::Lens => vec![
            NavGroup::new(
                "This space",
                [
                    Folder,
                    View,
                    SpaceFolding,
                    Tabs,
                    Items,
                    SpacePrivacy,
                    Animations,
                ],
            ),
            look,
        ],
    }
}

/// The pages the categories pane lists for `scope`, in the pane's order.
pub fn listed_pages(scope: ScopeKind) -> Vec<Page> {
    nav_groups(scope)
        .into_iter()
        .flat_map(|group| group.pages)
        .collect()
}

/// Search a page in the current scope first. For pages it lacks, prefer
/// shared settings, then the first compatible space or lens.
pub(super) fn search_pages(config: &super::Config, selected: usize) -> Vec<(usize, usize)> {
    let mut routes = Vec::new();
    let mut seen = [false; Page::ALL.len()];
    let spaces = config.desktop.spaces();
    let candidates = [
        Some(selected),
        Some(0),
        Some(1),
        (!spaces.is_empty()).then_some(super::FIRST_SPACE),
        spaces
            .iter()
            .position(plinth_core::Space::is_lens)
            .map(|i| super::FIRST_SPACE + i),
    ];
    for scope in candidates.into_iter().flatten() {
        for page in listed_pages(super::scope_at(config, scope).kind(config)) {
            if !std::mem::replace(&mut seen[page.index()], true) {
                routes.push((scope, page.index()));
            }
        }
    }
    routes
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCOPES: [ScopeKind; 4] = [
        ScopeKind::App,
        ScopeKind::AllSpaces,
        ScopeKind::Space,
        ScopeKind::Lens,
    ];

    #[test]
    fn a_page_s_index_is_its_place_in_the_form() {
        for (index, page) in Page::ALL.into_iter().enumerate() {
            assert_eq!(page.index(), index, "{page:?}");
        }
    }

    #[test]
    fn every_page_is_listed_by_some_scope_and_once_per_scope() {
        for page in Page::ALL {
            assert!(
                SCOPES
                    .iter()
                    .any(|scope| listed_pages(*scope).contains(&page)),
                "{page:?} cannot be reached"
            );
        }
        for scope in SCOPES {
            let listed = listed_pages(scope);
            for page in &listed {
                let times = listed.iter().filter(|each| *each == page).count();
                assert_eq!(times, 1, "{scope:?} lists {page:?} {times} times");
            }
        }
    }

    #[test]
    fn desk_space_s_own_pages_are_listed_only_there() {
        for page in listed_pages(ScopeKind::App) {
            for scope in [ScopeKind::AllSpaces, ScopeKind::Space, ScopeKind::Lens] {
                assert!(!listed_pages(scope).contains(&page), "{scope:?} {page:?}");
            }
        }
    }

    #[test]
    fn every_group_has_a_page() {
        for scope in SCOPES {
            for group in nav_groups(scope) {
                assert!(!group.pages.is_empty(), "{}", group.title);
            }
        }
    }
}
