//! All keys of a view, and the order of the tickets.

use super::look::{self, Ink, Look};
use super::scroll::Scroll;
use super::{Key, Sheet};
use crate::tickets::{Reason, State};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

pub struct Help {
    is_flow: bool,
    scroll: Scroll,
}

const FLOW: [(&str, &str); 15] = [
    ("↑ ↓  k j", "Choose a ticket"),
    ("→ ←  l h", "To what it frees, and back"),
    ("g G  Home End", "First, last ticket of this side"),
    ("Enter", "Open the chosen ticket in the Web"),
    (
        "Space",
        "Pretend the chosen ticket is closed, in the display only",
    ),
    ("u", "Undo the last pretence"),
    ("L", "Limit the list to labels and a milestone"),
    ("PgUp PgDn", "Scroll the right side, also Ctrl+U and Ctrl+D"),
    ("/", "Find any ticket and open it in the Web"),
    ("o", "Open the chosen ticket in the browser"),
    ("r", "Refresh"),
    ("?", "Open and close this help"),
    ("Esc", "Close this help, a search or a list"),
    ("q", "Quit"),
    ("Ctrl+C", "Quit, even while typing"),
];

const WEB: [(&str, &str); 12] = [
    ("← ↓ ↑ →  h j k l", "Choose a neighbour"),
    ("g G  Home End", "First, last ticket of this side"),
    ("Enter", "Make the chosen ticket the centre"),
    (
        "Backspace",
        "Previous centre, from the first one to the Flow",
    ),
    ("Esc", "Straight to the Flow"),
    ("PgUp PgDn", "Scroll the text below, also Ctrl+U and Ctrl+D"),
    ("/", "Find any ticket and make it the centre"),
    ("o", "Open the chosen ticket in the browser"),
    ("r", "Refresh"),
    ("?", "Open and close this help"),
    ("q", "Quit"),
    ("Ctrl+C", "Quit, even while typing"),
];

const ORDER: &str = "The ticket that frees the most in total comes first. A tie goes by the order \
of the sub-tickets on GitHub, then by the lowest number. Tickets In progress stand after the \
Ready ones of the same Container.";

/// What the marks of a view mean.
fn marks(is_flow: bool) -> String {
    let states = [
        (State::Ready, "Ready"),
        (State::InProgress, "In progress"),
        (State::Blocked, "Blocked"),
        (State::Container, "Container"),
    ];
    let closed = [
        (State::Closed(Reason::Completed), "closed"),
        (State::Closed(Reason::NotPlanned), "closed as not planned"),
        (State::PretendedClosed, "pretended closed"),
    ];
    let only_web = if is_flow { &[][..] } else { &closed };
    let mut all: Vec<String> = (states.iter().chain(only_web))
        .map(|&(state, name)| format!("{} {name}", look::mark(state)))
        .collect();
    let others = if is_flow {
        [
            format!("{} hint", look::HINT),
            format!("{}#12 the text links to #12", look::TEXT_LINK),
            format!(
                "{}#12 the text names #12 as a blocker, GitHub does not",
                look::NAMES_BLOCKER
            ),
            format!("{} became Ready through a pretence", look::NEW),
        ]
        .to_vec()
    } else {
        [
            format!("{} you came from here", look::CAME_FROM),
            format!("3 {} so many tickets lie beyond", look::BEYOND),
        ]
        .to_vec()
    };
    all.extend(others);
    all.join("  ")
}

impl Help {
    pub fn new(is_flow: bool) -> Self {
        Help {
            is_flow,
            scroll: Scroll::default(),
        }
    }

    /// Whether the help is over.
    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Esc | Key::Char('?') => return true,
            Key::Up => self.scroll.top = self.scroll.top.saturating_sub(1),
            Key::Down => self.scroll.top += 1,
            Key::PageUp => self.scroll.top = self.scroll.top.saturating_sub(10),
            Key::PageDown => self.scroll.top += 10,
            Key::First => self.scroll.top = 0,
            Key::Last => self.scroll.top = usize::MAX / 2,
            _ => {}
        }
        false
    }

    pub fn draw(&mut self, window: Rect, buffer: &mut Buffer, look: Look) {
        let title = if self.is_flow {
            "Keys of the Flow"
        } else {
            "Keys of the Web"
        };
        let area = Sheet::new(window).draw(buffer, look, title);
        let columns = usize::from(area.width);
        let keys: &[(&str, &str)] = if self.is_flow { &FLOW } else { &WEB };
        let mut lines = vec![];
        for (key, what) in keys {
            let padding = " ".repeat(18 - look::width(key));
            let mut first = true;
            for text in look::wrap(what, columns.saturating_sub(18)) {
                let left = if first {
                    format!("{key}{padding}")
                } else {
                    " ".repeat(18)
                };
                lines.push(Line::from(vec![
                    Span::styled(left, look.bold(Ink::Plain)),
                    Span::raw(text),
                ]));
                first = false;
            }
        }
        let marks = marks(self.is_flow);
        for (head, text) in [("Order of the tickets", ORDER), ("Marks", &marks)] {
            lines.push(Line::default());
            lines.push(Line::styled(head, look.bold(Ink::Plain)));
            lines.extend(look::wrap(text, columns).into_iter().map(Line::from));
        }
        let rows = usize::from(area.height);
        let seen = self.scroll.show_any(lines.len(), rows);
        for (y, at) in (area.y..).zip(seen.clone()) {
            buffer.set_line(area.x, y, &lines[at], area.width);
        }
        super::draw_more(area, buffer, look, lines.len() - seen.end);
    }
}
