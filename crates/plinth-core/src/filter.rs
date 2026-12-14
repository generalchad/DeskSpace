//! In-memory case-insensitive label filtering and display-index projection.

const NOT_SHOWN: u32 = u32::MAX;

/// Pre-processed case-insensitive substring query for matching displayed item
/// labels without per-item heap allocations on ASCII names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterQuery {
    ascii_lower: Option<Vec<u8>>,
    lower: String,
}

impl FilterQuery {
    /// Builds a query from the user's raw filter text.
    pub fn new(raw: &str) -> Self {
        let lower = raw.to_lowercase();
        let ascii_lower = raw
            .is_ascii()
            .then(|| raw.bytes().map(|b| b.to_ascii_lowercase()).collect());
        Self { ascii_lower, lower }
    }

    /// Whether the query is empty and matches every item.
    pub fn is_empty(&self) -> bool {
        self.lower.is_empty()
    }

    /// Whether `label` contains this query, ignoring case.
    pub fn matches(&self, label: &str) -> bool {
        if self.lower.is_empty() {
            return true;
        }
        if let Some(needle) = &self.ascii_lower
            && label.is_ascii()
        {
            let hay = label.as_bytes();
            return hay.len() >= needle.len()
                && hay.windows(needle.len()).any(|w| {
                    w.iter()
                        .zip(needle)
                        .all(|(a, b)| a.to_ascii_lowercase() == *b)
                });
        }
        label.to_lowercase().contains(&self.lower)
    }
}

/// Bidirectional mapping between compact display positions and stored item
/// indices for an active inline filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterProjection {
    order: Vec<u32>,
    positions: Vec<u32>,
}

impl FilterProjection {
    /// Builds a projection over `0..item_count` keeping indices where `keep(i)`
    /// returns `true`, preserving stored order.
    pub fn from_matches(item_count: usize, mut keep: impl FnMut(usize) -> bool) -> Self {
        let mut order = Vec::new();
        let mut positions = vec![NOT_SHOWN; item_count];
        for (index, slot) in positions.iter_mut().enumerate() {
            if keep(index) {
                *slot = order.len() as u32;
                order.push(index as u32);
            }
        }
        Self { order, positions }
    }

    /// Builds a projection over `0..item_count` from an explicit sequence of
    /// stored item indices in display order, ignoring out-of-range or duplicate
    /// entries.
    pub fn from_indices(item_count: usize, indices: impl IntoIterator<Item = usize>) -> Self {
        let mut order = Vec::new();
        let mut positions = vec![NOT_SHOWN; item_count];
        for index in indices {
            if let Some(slot) = positions.get_mut(index)
                && *slot == NOT_SHOWN
            {
                *slot = order.len() as u32;
                order.push(index as u32);
            }
        }
        Self { order, positions }
    }

    /// Number of matched items shown in display order.
    pub fn matched_count(&self) -> usize {
        self.order.len()
    }

    /// Total number of stored items before filtering.
    pub fn total(&self) -> usize {
        self.positions.len()
    }

    /// Whether zero items matched the active filter.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// Stored item index at compact display `position`, if in range.
    pub fn item_at(&self, position: usize) -> Option<usize> {
        self.order.get(position).map(|index| *index as usize)
    }

    /// Compact display position of stored item `item`, or `None` if filtered out.
    pub fn position_of(&self, item: usize) -> Option<usize> {
        self.positions
            .get(item)
            .copied()
            .filter(|position| *position != NOT_SHOWN)
            .map(|position| position as usize)
    }

    /// Whether stored item `item` matched the filter.
    pub fn contains(&self, item: usize) -> bool {
        self.position_of(item).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_matches_everything() {
        let query = FilterQuery::new("");
        assert!(query.is_empty());
        assert!(query.matches("Report.pdf"));
        assert!(query.matches(""));
    }

    #[test]
    fn query_matches_ascii_and_unicode_case_insensitively() {
        let ascii = FilterQuery::new("ReAd");
        assert!(!ascii.is_empty());
        assert!(ascii.matches("README.md"));
        assert!(ascii.matches("my_readme_v2.txt"));
        assert!(!ascii.matches("notes.txt"));
        assert!(ascii.matches("Café_readme"));

        let unicode = FilterQuery::new("CAFÉ");
        assert!(unicode.matches("Menu (café).pdf"));
        assert!(!unicode.matches("Menu.pdf"));
    }

    #[test]
    fn projection_maps_bidirectional_indices() {
        let labels = ["alpha.txt", "Beta.png", "gamma.pdf", "alphabet.md"];
        let query = FilterQuery::new("alp");
        let proj = FilterProjection::from_matches(labels.len(), |i| query.matches(labels[i]));

        assert_eq!(proj.total(), 4);
        assert_eq!(proj.matched_count(), 2);
        assert!(!proj.is_empty());
        assert_eq!(proj.item_at(0), Some(0));
        assert_eq!(proj.item_at(1), Some(3));
        assert_eq!(proj.item_at(2), None);
        assert_eq!(proj.position_of(0), Some(0));
        assert_eq!(proj.position_of(1), None);
        assert_eq!(proj.position_of(2), None);
        assert_eq!(proj.position_of(3), Some(1));
        assert!(proj.contains(0));
        assert!(!proj.contains(1));
        assert!(proj.contains(3));
    }

    #[test]
    fn zero_match_projection_reports_empty() {
        let proj = FilterProjection::from_matches(3, |_| false);
        assert!(proj.is_empty());
        assert_eq!(proj.matched_count(), 0);
        assert_eq!(proj.total(), 3);
        assert_eq!(proj.item_at(0), None);
        assert_eq!(proj.position_of(0), None);
    }

    #[test]
    fn from_indices_skips_duplicates_and_out_of_range() {
        let proj = FilterProjection::from_indices(5, [3, 1, 3, 99]);
        assert_eq!(proj.matched_count(), 2);
        assert_eq!(proj.total(), 5);
        assert_eq!(proj.item_at(0), Some(3));
        assert_eq!(proj.item_at(1), Some(1));
        assert_eq!(proj.position_of(3), Some(0));
        assert_eq!(proj.position_of(1), Some(1));
        assert_eq!(proj.position_of(2), None);
    }
}
