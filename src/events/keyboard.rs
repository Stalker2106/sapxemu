use std::{io::Error, time::Duration};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};

/// What the user asked the emulator to do.
pub enum Action {
    Quit,
    ToggleClock,
    Step,
    StepBack,
    Faster,
    Slower,
    Reset,
    /// Show sidebar tab `n` (0 = RAM, 1 = microcode).
    Tab(usize),
    NextTab,
    Redraw,
}

/// Wait up to `timeout` for a key press and map it to an action.
pub fn handle_keyboard(timeout: Duration) -> Result<Option<Action>, Error> {
    if !event::poll(timeout)? {
        return Ok(None);
    }
    let action = match event::read()? {
        Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
            KeyCode::Esc | KeyCode::Char('q') => Some(Action::Quit),
            KeyCode::Char(' ') => Some(Action::ToggleClock),
            KeyCode::Right | KeyCode::Char('s') | KeyCode::Enter => Some(Action::Step),
            KeyCode::Left => Some(Action::StepBack),
            KeyCode::Up | KeyCode::Char('+') => Some(Action::Faster),
            KeyCode::Down | KeyCode::Char('-') => Some(Action::Slower),
            KeyCode::Char('r') => Some(Action::Reset),
            KeyCode::F(1) => Some(Action::Tab(0)),
            KeyCode::F(2) => Some(Action::Tab(1)),
            KeyCode::Tab => Some(Action::NextTab),
            _ => None,
        },
        Event::Resize(..) => Some(Action::Redraw),
        _ => None,
    };
    Ok(action)
}
