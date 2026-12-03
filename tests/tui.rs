//! Renders the TUI into an in-memory backend and checks the screen.

mod common;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use dictionary::tui::app::App;
use dictionary::tui::{event, ui};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::text::Line;

fn screen(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, 12)).unwrap();
    terminal.draw(|frame| ui::draw(frame, app)).unwrap();
    let buffer = terminal.backend().buffer();
    let width = usize::from(buffer.area.width);
    buffer
        .content
        .chunks(width)
        .map(|row| {
            let mut line = String::new();
            let mut skip = 0;
            for cell in row {
                // A wide character (e.g. Korean) covers the next cell too.
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                line.push_str(cell.symbol());
                skip = Line::from(cell.symbol()).width().saturating_sub(1);
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn press(app: &mut App, code: KeyCode) {
    event::handle(app, Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

#[test]
fn shows_completions_and_selected_entry() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    type_text(&mut app, "app");

    let screen = screen(&mut app);
    println!("{screen}");
    assert!(screen.contains("> app"));
    assert!(screen.contains(" Words "));
    assert!(screen.contains("▶ app"));
    assert!(screen.contains("[noun]"));
    assert!(screen.contains("Ctrl+C Quit"));
}

#[test]
fn arrow_keys_change_the_detail_pane() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    type_text(&mut app, "app");
    press(&mut app, KeyCode::Down);

    let screen = screen(&mut app);
    println!("{screen}");
    assert!(screen.contains("▶ apple"));
    assert!(screen.contains("/ˈæp.əl/"));
}

#[test]
fn shows_corrections_with_labels() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    type_text(&mut app, "recieve");

    let screen = screen(&mut app);
    println!("{screen}");
    assert!(screen.contains(" Did you mean? "));
    assert!(screen.contains("receive  spell"));
}

#[test]
fn enter_accepts_and_esc_clears() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    type_text(&mut app, "recieve");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.input, "receive");

    press(&mut app, KeyCode::Esc);
    assert!(app.input.is_empty());
    assert!(screen(&mut app).contains("Type a word"));
}

#[test]
fn shows_no_results_message() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    type_text(&mut app, "xqzt");
    assert!(screen(&mut app).contains("No results for \"xqzt\""));
}

#[test]
fn ctrl_c_quits() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    event::handle(&mut app, Event::Key(ctrl_c));
    assert!(app.should_quit);
    assert!(app.input.is_empty());
}
