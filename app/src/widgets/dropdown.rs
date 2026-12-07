//! Searchable dropdown state and filtering logic.

/// One selectable dropdown entry. `source_index` is returned on selection.
#[derive(Clone, Debug)]
pub struct DropdownOption {
    pub source_index: usize,
    pub label: String,
    pub search_text: String,
}

/// Persistent interaction state for a dropdown.
#[derive(Default, Debug, Clone)]
pub struct DropdownState {
    open: bool,
    filter: String,
    scroll: usize,
    cursor: usize,
}

impl DropdownState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open = true;
        }
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.filter.clear();
        self.scroll = 0;
        self.cursor = 0;
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn set_filter(&mut self, filter: String) {
        self.filter = filter;
        self.scroll = 0;
        self.cursor = 0;
    }

    pub fn filtered_indices(&self, options: &[DropdownOption]) -> Vec<usize> {
        let filter = self.filter.to_lowercase();
        options
            .iter()
            .enumerate()
            .filter_map(|(index, option)| {
                (filter.is_empty() || option.search_text.to_lowercase().contains(&filter))
                    .then_some(index)
            })
            .collect()
    }

    /// The window of *positions into `filtered`* currently visible, honoring
    /// scroll. Callers index `filtered[position]` to get the option index, so
    /// this returns positions (0..filtered.len()), not the filtered values.
    pub fn visible_range(
        &self,
        filtered_len: usize,
        visible_rows: usize,
    ) -> std::ops::Range<usize> {
        let max_scroll = filtered_len.saturating_sub(visible_rows);
        let scroll = self.scroll.min(max_scroll);
        scroll..(scroll + visible_rows).min(filtered_len)
    }

    pub fn keep_cursor_visible(&mut self, option_count: usize, visible_rows: usize) {
        if option_count <= visible_rows {
            self.scroll = 0;
        } else if self.cursor < self.scroll {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll + visible_rows {
            self.scroll = self.cursor + 1 - visible_rows;
        }
        self.scroll = self.scroll.min(option_count.saturating_sub(visible_rows));
    }
}

#[cfg(test)]
mod tests {
    use super::{DropdownOption, DropdownState};

    #[test]
    fn filtering_matches_label_search_text_case_insensitively() {
        let options = [
            DropdownOption {
                source_index: 1,
                label: "KJGX — Robins AFB".to_string(),
                search_text: "KJGX Robins AFB".to_string(),
            },
            DropdownOption {
                source_index: 2,
                label: "KTLX — Oklahoma City".to_string(),
                search_text: "KTLX Oklahoma City".to_string(),
            },
        ];
        let state = DropdownState {
            filter: "oklahoma".to_string(),
            ..DropdownState::default()
        };
        assert_eq!(state.filtered_indices(&options), vec![1]);
    }

    #[test]
    fn visible_range_maps_through_filtered_without_out_of_bounds() {
        let opt = |i: usize, s: &str| DropdownOption {
            source_index: i,
            label: format!("opt{i}"),
            search_text: s.to_string(),
        };
        let options = [
            opt(0, "alpha"),
            opt(1, "bravo match"),
            opt(2, "charlie"),
            opt(3, "delta"),
            opt(4, "echo match"),
        ];
        let state = DropdownState {
            filter: "match".to_string(),
            ..DropdownState::default()
        };
        let filtered = state.filtered_indices(&options);
        assert_eq!(filtered, vec![1, 4]);
        let visible = state.visible_range(filtered.len(), 10);
        let picked: Vec<usize> = visible
            .map(|position| options[filtered[position]].source_index)
            .collect();
        assert_eq!(picked, vec![1, 4]);
    }

    #[test]
    fn cursor_scrolling_keeps_selection_visible() {
        let mut state = DropdownState {
            cursor: 7,
            ..DropdownState::default()
        };
        state.keep_cursor_visible(20, 5);
        assert_eq!(state.scroll, 3);

        state.cursor = 2;
        state.keep_cursor_visible(20, 5);
        assert_eq!(state.scroll, 2);
    }

    #[test]
    fn close_resets_open_filter_scroll_and_cursor() {
        let mut state = DropdownState {
            open: true,
            filter: "atl".to_string(),
            scroll: 4,
            cursor: 6,
        };
        assert!(state.is_open());
        state.close();
        assert!(!state.is_open());
        assert!(state.filter.is_empty());
        assert_eq!(state.scroll, 0);
        assert_eq!(state.cursor, 0);
    }

    #[test]
    fn empty_filter_returns_all_indices_and_short_list_resets_scroll() {
        let options = [
            DropdownOption {
                source_index: 0,
                label: "A".into(),
                search_text: "Alpha".into(),
            },
            DropdownOption {
                source_index: 1,
                label: "B".into(),
                search_text: "Bravo".into(),
            },
        ];
        let mut state = DropdownState {
            scroll: 3,
            cursor: 1,
            ..DropdownState::default()
        };
        assert_eq!(state.filtered_indices(&options), vec![0, 1]);
        state.keep_cursor_visible(2, 5);
        assert_eq!(state.scroll, 0);
    }
}
