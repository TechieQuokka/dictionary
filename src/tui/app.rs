//! Application state: input, candidates, and selection.

use ratatui::widgets::ListState;

use crate::model::ArchivedEntry;
use crate::search::{self, SearchResult};
use crate::store::reader::Dictionary;

/// Maximum number of candidates kept in the list.
pub const MAX_HITS: usize = 50;

pub struct App {
    dict: Dictionary,
    pub input: String,
    pub result: SearchResult,
    pub list_state: ListState,
    pub should_quit: bool,
}

impl App {
    pub fn new(dict: Dictionary) -> Self {
        Self {
            dict,
            input: String::new(),
            result: SearchResult::empty(),
            list_state: ListState::default(),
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
            self.list_state.select(Some((i + 1).min(last)));
        }
    }

    pub fn select_previous(&mut self) {
        if let Some(i) = self.list_state.selected() {
            self.list_state.select(Some(i.saturating_sub(1)));
        }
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

    /// Entry of the selected candidate.
    pub fn selected_entry(&self) -> Option<&ArchivedEntry> {
        let hit = self.result.hits.get(self.list_state.selected()?)?;
        self.dict.entry(hit.index)
    }

    /// Re-runs the search and selects the first candidate.
    fn refresh(&mut self) {
        self.result = search::search(&self.dict, &self.input, MAX_HITS);
        let first = (!self.result.hits.is_empty()).then_some(0);
        self.list_state = ListState::default().with_selected(first);
    }
}
