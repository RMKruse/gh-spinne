//! Finds any ticket by its number or by words of its title.

use super::look::{self, CHOSEN, Ink, Look};
use super::scroll::Scroll;
use super::{Key, Sheet};
use crate::tickets::{ClosedTickets, Tickets};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::text::Span;

pub struct Search {
    typed: String,
    found: Vec<Hit>,
    at: usize,
    scroll: Scroll,
    /// The number that GitHub is being asked for.
    waits_for: Option<u64>,
    /// What came of it.
    said: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Known(u64),
    /// A number that is not among the loaded tickets.
    LookUp(u64),
}

pub enum Reply {
    Close,
    Open(u64),
    Fetch(u64),
}

impl Search {
    pub fn new(tickets: &Tickets) -> Self {
        let mut search = Search {
            typed: String::new(),
            found: vec![],
            at: 0,
            scroll: Scroll::default(),
            waits_for: None,
            said: None,
        };
        search.find(tickets);
        search
    }

    fn find(&mut self, tickets: &Tickets) {
        self.found = tickets
            .search(&self.typed)
            .into_iter()
            .map(Hit::Known)
            .collect();
        let number = self.typed.trim().trim_start_matches('#').parse().ok();
        if let Some(number) = number.filter(|&number| tickets.ticket(number).is_none()) {
            // It is most likely an older closed ticket if there are some that are not loaded.
            // Otherwise it is new, or the number of a pull request.
            let at = match tickets.closed() {
                ClosedTickets::All => self.found.len(),
                _ => 0,
            };
            self.found.insert(at, Hit::LookUp(number));
        }
    }

    /// The tickets have changed. The selection stays on its ticket.
    pub fn update(&mut self, tickets: &Tickets) {
        let chosen = self.found.get(self.at).copied();
        self.find(tickets);
        let same = self.found.iter().position(|&hit| Some(hit) == chosen);
        self.at = same
            .unwrap_or(self.at)
            .min(self.found.len().saturating_sub(1));
    }

    pub fn key(&mut self, key: Key, tickets: &Tickets) -> Option<Reply> {
        match key {
            Key::Esc => return Some(Reply::Close),
            Key::Up => self.at = self.at.saturating_sub(1),
            Key::Down => self.at = (self.at + 1).min(self.found.len().saturating_sub(1)),
            Key::Enter => match *self.found.get(self.at)? {
                Hit::Known(number) => return Some(Reply::Open(number)),
                Hit::LookUp(number) => {
                    self.waits_for = Some(number);
                    self.said = Some(format!("#{number} loading"));
                    return Some(Reply::Fetch(number));
                }
            },
            Key::Backspace | Key::Char(_) => {
                match key {
                    Key::Char(letter) => self.typed.push(letter),
                    _ => _ = self.typed.pop(),
                }
                self.at = 0;
                self.scroll = Scroll::default();
                self.waits_for = None;
                self.said = None;
                self.find(tickets);
            }
            _ => {}
        }
        None
    }

    /// Whether this ticket was asked for here and may now be opened.
    pub fn waits_for(&self, number: u64) -> bool {
        self.waits_for == Some(number)
    }

    /// The number turned out to be no ticket, or could not be loaded.
    pub fn give_up(&mut self, number: u64, why: String) {
        if self.waits_for(number) {
            self.waits_for = None;
            self.said = Some(why);
        }
    }

    pub fn draw(
        &mut self,
        window: Rect,
        buffer: &mut Buffer,
        tickets: &Tickets,
        look: Look,
    ) -> Position {
        let area = Sheet::new(window).draw(buffer, look, "Find a ticket");
        let cursor = super::draw_input(area, buffer, look, "Find: ", &self.typed);
        let remark = match tickets.closed() {
            ClosedTickets::StillLoading => "closed tickets still loading",
            ClosedTickets::OlderLeftOut => "older closed tickets not searched",
            ClosedTickets::All => "",
        };
        let said = self.said.as_deref().unwrap_or_default();
        let nothing = if self.found.is_empty() {
            "nothing found"
        } else {
            ""
        };
        let remarks: Vec<&str> = [said, nothing, remark]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect();
        let columns = usize::from(area.width);
        let text = look::shorten(&remarks.join(" · "), columns);
        buffer.set_string(area.x, area.y + 1, text, look.ink(Ink::Hint));

        let rows = usize::from(area.height - 2);
        let seen = self
            .scroll
            .show(self.found.len(), rows, self.at..self.at + 1);
        for (y, at) in (area.y + 2..).zip(seen.clone()) {
            let line = match self.found[at] {
                Hit::Known(number) => {
                    let state = tickets.state(number);
                    let title = tickets
                        .ticket(number)
                        .map_or("", |ticket| ticket.title.as_str());
                    let left = vec![look.mark(state), Span::raw(format!(" #{number} "))];
                    look::row(
                        left,
                        Span::styled(title, look.title(state)),
                        vec![],
                        columns,
                    )
                }
                Hit::LookUp(number) => {
                    let text = format!("  #{number} is not loaded, Enter looks it up on GitHub");
                    look::row(vec![], Span::raw(text), vec![], columns)
                }
            };
            buffer.set_line(area.x, y, &line, area.width);
            if at == self.at {
                buffer.set_style(Rect::new(area.x, y, area.width, 1), CHOSEN);
            }
        }
        super::draw_more(area, buffer, look, self.found.len() - seen.end);
        cursor
    }
}
