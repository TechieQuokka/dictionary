//! Application state: input, candidates, selection, and detail scrolling.

use ratatui::widgets::ListState;

use crate::model::ArchivedEntry;
use crate::search::{self, Direction, SearchResult};
use crate::store::reader::Dictionary;

/// Maximum number of candidates kept in the list.
pub const MAX_HITS: usize = 50;

/// Maximum number of base words shown below an entry.
pub const MAX_BASES: usize = 3;

pub struct App {
    dict: Dictionary,
    pub input: String,
    pub result: SearchResult,
    pub list_state: ListState,
    /// First visible line of the detail pane. Clamped to the content when drawn.
    pub detail_scroll: usize,
    /// Height of the detail pane's text area, updated when drawn.
    pub detail_height: usize,
    pub should_quit: bool,
}

impl App {
    pub fn new(dict: Dictionary) -> Self {
        Self {
            dict,
            input: String::new(),
            result: SearchResult::empty(),
            list_state: ListState::default(),
            detail_scroll: 0,
            detail_height: 0,
            should_quit: false,
        }
    }

    pub fn push_char(&mut self, c: char) {
        self.input.push(c);
        self.refresh();
    }

    pub fn pop_char(&mut self) {
        if self.input.pop().is_some() {
            self.refresh();
        }
    }

    pub fn clear(&mut self) {
        self.input.clear();
        self.refresh();
    }

    pub fn select_next(&mut self) {
        let last = self.result.hits.len().saturating_sub(1);
        if let Some(i) = self.list_state.selected() {
            self.select((i + 1).min(last));
        }
    }

    pub fn select_previous(&mut self) {
        if let Some(i) = self.list_state.selected() {
            self.select(i.saturating_sub(1));
        }
    }

    /// Selects a candidate; a different word starts its detail from the top.
    fn select(&mut self, index: usize) {
        if self.list_state.selected() != Some(index) {
            self.list_state.select(Some(index));
            self.detail_scroll = 0;
        }
    }

    /// Scrolls the detail pane down by one page.
    pub fn page_down(&mut self) {
        self.detail_scroll = self.detail_scroll.saturating_add(self.page());
    }

    /// Scrolls the detail pane up by one page.
    pub fn page_up(&mut self) {
        self.detail_scroll = self.detail_scroll.saturating_sub(self.page());
    }

    fn page(&self) -> usize {
        self.detail_height.max(1)
    }

    /// Replaces the input with the selected word.
    pub fn accept(&mut self) {
        if let Some(index) = self.list_state.selected()
            && let Some(hit) = self.result.hits.get(index)
        {
            self.input = hit.word.clone();
            self.refresh();
        }
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    /// Lookup direction of the current input.
    pub fn direction(&self) -> Direction {
        search::direction(&self.input)
    }

    /// Entry of the selected candidate.
    pub fn selected_entry(&self) -> Option<&ArchivedEntry> {
        let hit = self.result.hits.get(self.list_state.selected()?)?;
        self.dict.entry(hit.index)
    }

    /// Entries of the base words of the selected candidate (e.g. "child" for "children").
    pub fn selected_bases(&self) -> Vec<&ArchivedEntry> {
        let Some(entry) = self.selected_entry() else {
            return Vec::new();
        };
        entry
            .bases
            .iter()
            .filter_map(|base| self.dict.entry_by_key(base.as_str()))
            .take(MAX_BASES)
            .collect()
    }

    /// Re-runs the search and selects the first candidate.
    fn refresh(&mut self) {
        self.result = search::search(&self.dict, &self.input, MAX_HITS);
        let first = (!self.result.hits.is_empty()).then_some(0);
        self.list_state = ListState::default().with_selected(first);
        self.detail_scroll = 0;
    }
}
