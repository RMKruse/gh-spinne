//! The list of milestones and labels that the Flow can be limited to.

use super::look::{self, CHOSEN, Ink, Look};
use super::typing::Typing;
use super::{Key, Sheet};
use crate::tickets::{Limit, LimitValue, Tickets, ValueKind};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::text::Span;

const EVERYTHING: &str = "Show everything";

pub struct LimitList {
    typing: Typing,
    /// Those that match what is typed. Nothing stands for the entry that removes the limit.
    values: Vec<Option<LimitValue>>,
}

pub enum Reply {
    Close,
    Limit(Limit),
}

impl LimitList {
    pub fn new(tickets: &Tickets, limit: &Limit) -> Self {
        let mut list = LimitList {
            typing: Typing::default(),
            values: vec![],
        };
        list.find(tickets, limit);
        list
    }

    fn find(&mut self, tickets: &Tickets, limit: &Limit) {
        let typed = self.typing.text.to_lowercase();
        let matches = |name: &str| {
            let name = name.to_lowercase();
            typed.split_whitespace().all(|word| name.contains(word))
        };
        let values = tickets.limit_values(limit).into_iter().map(Some);
        self.values = std::iter::once(None)
            .chain(values)
            .filter(|value| matches(value.as_ref().map_or(EVERYTHING, |value| &value.name)))
            .collect();
    }

    /// The tickets or the limit have changed. The selection stays on its value.
    pub fn update(&mut self, tickets: &Tickets, limit: &Limit) {
        let key = |value: &Option<LimitValue>| {
            value
                .as_ref()
                .map(|value| (value.kind == ValueKind::Label, value.name.clone()))
        };
        let chosen = self.values.get(self.typing.at).map(key);
        self.find(tickets, limit);
        let same = self
            .values
            .iter()
            .position(|value| Some(key(value)) == chosen);
        self.typing.stay(same, self.values.len());
    }

    pub fn key(&mut self, key: Key, tickets: &Tickets, limit: &Limit) -> Option<Reply> {
        match key {
            Key::Esc => return Some(Reply::Close),
            Key::Enter => {
                let mut limit = limit.clone();
                match self.values.get(self.typing.at)? {
                    None => limit = Limit::default(),
                    Some(value) => limit.switch(value.kind, &value.name),
                }
                return Some(Reply::Limit(limit));
            }
            _ if self.typing.key(key, self.values.len()) => self.find(tickets, limit),
            _ => {}
        }
        None
    }

    pub fn draw(&mut self, window: Rect, buffer: &mut Buffer, look: Look) -> Position {
        let area =
            Sheet::new(window).draw(buffer, look, "Limit the Flow to labels and a milestone");
        let cursor = super::draw_input(area, buffer, look, "Only: ", &self.typing.text);
        let columns = usize::from(area.width);
        let head = if self.values.is_empty() {
            "nothing found"
        } else {
            ""
        };
        let right = vec![Span::styled("rows", look.ink(Ink::Quiet))];
        let head = look::row(
            vec![],
            Span::styled(head, look.ink(Ink::Hint)),
            right,
            columns,
        );
        buffer.set_line(area.x, area.y + 1, &head, area.width);

        let rows = usize::from(area.height - 2);
        let seen = self.typing.show(self.values.len(), rows);
        for (y, at) in (area.y + 2..).zip(seen.clone()) {
            let line = match &self.values[at] {
                None => look::row(vec![], Span::raw(EVERYTHING), vec![], columns),
                Some(value) => {
                    let chosen = if value.is_chosen { "[x] " } else { "[ ] " };
                    let kind = match value.kind {
                        ValueKind::Milestone => "milestone",
                        ValueKind::Label => "label",
                    };
                    let right = vec![
                        Span::styled(format!("{kind:<9}"), look.ink(Ink::Quiet)),
                        Span::raw(format!("{:>6}", value.rows)),
                    ];
                    let name = Span::raw(value.name.as_str());
                    look::row(vec![Span::raw(chosen)], name, right, columns)
                }
            };
            buffer.set_line(area.x, y, &line, area.width);
            if at == self.typing.at {
                buffer.set_style(Rect::new(area.x, y, area.width, 1), CHOSEN);
            }
        }
        super::draw_more(area, buffer, look, self.values.len() - seen.end);
        cursor
    }
}
