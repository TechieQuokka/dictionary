//! Renders the TUI into an in-memory backend and checks the screen.

mod common;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use dictionary::tui::app::App;
use dictionary::tui::{event, ui};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::text::Line;

fn screen(app: &mut App) -> String {
    render(app, 80, 12)
}

fn tall_screen(app: &mut App) -> String {
    render(app, 80, 30)
}

fn render(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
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

#[test]
fn shows_lookup_direction_from_input() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    assert!(screen(&mut app).contains("Dictionary · EN→KO"));

    type_text(&mut app, "사과");
    let screen = screen(&mut app);
    println!("{screen}");
    assert!(screen.contains("Dictionary · KO→EN"));
    assert!(screen.contains("▶ 사과"));
    assert!(screen.contains("1. apple"));
}

#[test]
fn shows_english_definitions_without_korean_meanings() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    type_text(&mut app, "cluster");

    let screen = screen(&mut app);
    println!("{screen}");
    assert!(screen.contains("English definitions"));
    assert!(screen.contains("A group of items"));
}

#[test]
fn shows_base_word_below_inflection() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    type_text(&mut app, "children");

    let screen = tall_screen(&mut app);
    println!("{screen}");
    assert!(screen.contains("plural of child"));
    assert!(screen.contains("→ child"));
    assert!(screen.contains("1. 아이"));
}

#[test]
fn page_keys_scroll_the_detail_pane() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    type_text(&mut app, "lengthy");

    let top = screen(&mut app);
    println!("{top}");
    assert!(top.contains("definition 1"));
    assert!(top.contains(" ↓ "), "shows that more content follows");

    press(&mut app, KeyCode::PageDown);
    let next = screen(&mut app);
    println!("{next}");
    assert!(!next.contains("definition 1 "));
    assert!(next.contains("↑ "), "shows that content precedes");

    // Scrolling stops at the end: the last definition stays on a full page.
    for _ in 0..20 {
        press(&mut app, KeyCode::PageDown);
    }
    let end = screen(&mut app);
    println!("{end}");
    let last = format!("definition {}", common::LENGTHY_DEFINITIONS);
    assert!(end.contains(&last));
    assert!(!end.contains(" ↓ "));

    press(&mut app, KeyCode::PageUp);
    assert!(!screen(&mut app).contains(&last));
}

#[test]
fn new_input_resets_the_scroll() {
    let (_dir, dict) = common::build();
    let mut app = App::new(dict);
    type_text(&mut app, "lengthy");
    screen(&mut app);
    press(&mut app, KeyCode::PageDown);
    assert!(app.detail_scroll > 0);

    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.detail_scroll, 0);
}
