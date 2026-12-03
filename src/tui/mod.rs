//! Terminal user interface.

pub mod app;
pub mod event;
pub mod ui;

use std::path::Path;

use anyhow::{Context, Result};
use ratatui::DefaultTerminal;

use crate::store::reader::Dictionary;
use app::App;

/// Loads the dictionary from `data_dir` and runs the TUI until the user quits.
pub fn run(data_dir: &Path) -> Result<()> {
    let dict = Dictionary::open(data_dir).with_context(|| {
        format!(
            "failed to load dictionary from {} (build it first with `build_dict`)",
            data_dir.display()
        )
    })?;

    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, App::new(dict));
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, mut app: App) -> Result<()> {
    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, &mut app))?;
        event::handle(&mut app, crossterm::event::read()?);
    }
    Ok(())
}
