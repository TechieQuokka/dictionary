//! Screen rendering.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, Paragraph, Wrap};

use super::app::App;
use crate::model::ArchivedEntry;
use crate::search::{MatchKind, ResultKind};

const PROMPT: &str = "> ";
const HELP: &str = " ↑↓ Move  Enter Select  Esc Clear  Ctrl+C Quit";

pub fn draw(frame: &mut Frame, app: &mut App) {
    let [input_area, body_area, help_area] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let [list_area, detail_area] =
        Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)])
            .areas(body_area);

    draw_input(frame, app, input_area);
    draw_list(frame, app, list_area);
    draw_detail(frame, app, detail_area);
    frame.render_widget(Line::from(HELP).dim(), help_area);
}

fn draw_input(frame: &mut Frame, app: &App, area: Rect) {
    let line = Line::from(vec![
        Span::from(PROMPT).bold(),
        Span::from(app.input.as_str()),
    ]);
    let cursor_x = area.x + 1 + u16::try_from(line.width()).unwrap_or(u16::MAX);
    frame.render_widget(
        Paragraph::new(line).block(Block::bordered().title(" Dictionary ")),
        area,
    );
    frame.set_cursor_position(Position::new(
        cursor_x.min(area.right().saturating_sub(2)),
        area.y + 1,
    ));
}

fn draw_list(frame: &mut Frame, app: &mut App, area: Rect) {
    let corrections = app.result.kind == ResultKind::Corrections;
    let block = Block::bordered().title(if corrections {
        " Did you mean? "
    } else {
        " Words "
    });

    if app.result.hits.is_empty() {
        let message = if app.input.trim().is_empty() {
            Line::from("Type a word").dim()
        } else {
            Line::from(format!("No results for \"{}\"", app.input.trim())).dim()
        };
        frame.render_widget(
            Paragraph::new(message)
                .wrap(Wrap { trim: true })
                .block(block),
            area,
        );
        return;
    }

    let items: Vec<ListItem> = app
        .result
        .hits
        .iter()
        .map(|hit| {
            let mut spans = vec![Span::from(hit.word.as_str())];
            let label = match hit.kind {
                MatchKind::Prefix => None,
                MatchKind::Spelling => Some("  spell"),
                MatchKind::Sound => Some("  sound"),
            };
            if let Some(label) = label {
                spans.push(Span::from(label).dim());
            }
            ListItem::new(Line::from(spans))
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_symbol("▶ ")
        .highlight_style(Style::new().bold().cyan());
    frame.render_stateful_widget(list, area, &mut app.list_state);
}

fn draw_detail(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::bordered();
    let lines = app.selected_entry().map(detail_lines).unwrap_or_default();
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block),
        area,
    );
}

/// Formats an entry: headword and IPA, then senses grouped by part of speech.
fn detail_lines(entry: &ArchivedEntry) -> Vec<Line<'_>> {
    let mut header = vec![Span::from(entry.word.as_str()).bold()];
    if let Some(ipa) = entry.ipa.as_ref() {
        header.push(Span::from("  "));
        header.push(Span::from(ipa.as_str()).dim());
    }
    let mut lines = vec![Line::from(header)];

    let mut current_pos: Option<&str> = None;
    let mut number = 0;
    for sense in entry.senses.iter() {
        let pos = sense.pos.as_str();
        if current_pos != Some(pos) {
            current_pos = Some(pos);
            number = 0;
            lines.push(Line::default());
            lines.push(Line::from(format!("[{pos}]")).cyan());
        }
        number += 1;

        let glosses: Vec<&str> = sense.glosses.iter().map(|g| g.as_str()).collect();
        lines.push(Line::from(format!(" {number}. {}", glosses.join(", "))));
        if let Some(note) = sense.note.as_ref() {
            lines.push(Line::from(format!("    ({})", note.as_str())).dim());
        }
    }
    lines
}
