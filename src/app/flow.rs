//! The Flow: left what can start now, right what the chosen ticket frees.

use super::look::{self, CHOSEN, Ink, Look};
use super::scroll::Scroll;
use super::{Key, detail};
use crate::tickets::{ClosedTickets, Frees, Limit, Row, StartList, State, Tickets};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use std::ops::Range;

/// From this many columns on, the two sides stand beside each other.
const WIDE: u16 = 100;

/// The two counts at the end of a row.
const COUNTS: &str = " frees later";

#[derive(Default)]
pub struct Flow {
    limit: Limit,
    list: StartList,
    lines: Vec<Entry>,
    /// The ticket on the left that everything on the right is about.
    chosen: Option<u64>,
    /// Until then, the selection stays on the first row, whatever arrives.
    was_moved: bool,
    /// What the chosen ticket frees, and which of these is chosen while the right side is.
    frees: Frees,
    on_right: Option<u64>,
    left: Scroll,
    right: Scroll,
    /// The columns and rows of the right side, when it was last drawn.
    page: (usize, usize),
}

/// A line of the left list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Heading(usize),
    /// A row, by its group and its place in it.
    Row(usize, usize),
    Blank,
    Blocked,
    Cycle(usize),
}

/// A line of the right side.
enum Piece {
    Line(Line<'static>),
    /// A freed ticket, and whether it names what else it waits for.
    Freed(u64, bool),
}

pub enum Reply {
    Open(u64),
    Say(String),
}

impl Flow {
    /// The tickets, a pretence or the limit have changed.
    pub fn update(&mut self, tickets: &Tickets) {
        let before: Vec<u64> = self.list.rows().map(|row| row.number).collect();
        self.list = tickets.start_list(&self.limit);
        self.arrange();
        let is_there = |number: &u64| self.list.rows().any(|row| row.number == *number);
        let first = self.list.rows().next().map(|row| row.number);
        let chosen = match self.chosen {
            Some(chosen) if self.was_moved => {
                let at = before
                    .iter()
                    .position(|&number| number == chosen)
                    .unwrap_or(0);
                let (above, below) = before.split_at(at.min(before.len()));
                // The ticket itself, the first one it freed, the next row, the one before.
                std::iter::once(&chosen)
                    .chain(&self.frees.at_once)
                    .chain(below)
                    .chain(above.iter().rev())
                    .copied()
                    .find(is_there)
                    .or(first)
            }
            _ => first,
        };
        self.choose(chosen, tickets);
    }

    /// Chooses a ticket on the left, and keeps the right side if it is still about the same one.
    fn choose(&mut self, number: Option<u64>, tickets: &Tickets) {
        let is_same = self.chosen == number;
        let before = std::mem::take(&mut self.frees);
        self.chosen = number;
        self.frees = number
            .map(|number| tickets.frees(number))
            .unwrap_or_default();
        if !is_same {
            self.on_right = None;
            self.right = Scroll::default();
        }
        if let Some(freed) = self.on_right
            && !self.freed().any(|number| number == freed)
        {
            let at = before
                .at_once
                .iter()
                .chain(&before.later)
                .position(|&n| n == freed);
            let count = self.frees.at_once.len() + self.frees.later.len();
            let next = at.unwrap_or(0).min(count.saturating_sub(1));
            let next = self.freed().nth(next);
            self.on_right = next;
        }
    }

    fn freed(&self) -> impl Iterator<Item = u64> {
        self.frees.at_once.iter().chain(&self.frees.later).copied()
    }

    fn arrange(&mut self) {
        self.lines.clear();
        for (at, group) in self.list.groups.iter().enumerate() {
            self.lines.push(Entry::Heading(at));
            self.lines
                .extend((0..group.rows.len()).map(|row| Entry::Row(at, row)));
        }
        let is_empty = self.lines.is_empty();
        // Without a row, the text in place of the list already names the Blocked tickets.
        if !is_empty && self.list.blocked > 0 {
            self.lines.extend([Entry::Blank, Entry::Blocked]);
        }
        if !self.list.cycles.is_empty() {
            if is_empty || self.list.blocked == 0 {
                self.lines.push(Entry::Blank);
            }
            self.lines
                .extend((0..self.list.cycles.len()).map(Entry::Cycle));
        }
    }

    pub fn limit(&self) -> &Limit {
        &self.limit
    }

    pub fn set_limit(&mut self, limit: Limit, tickets: &Tickets) {
        self.limit = limit;
        self.update(tickets);
    }

    /// The ticket that `Enter` and `o` are about.
    pub fn chosen(&self) -> Option<u64> {
        self.on_right.or(self.chosen)
    }

    pub fn has_rows(&self) -> bool {
        self.chosen.is_some()
    }

    pub fn key(&mut self, key: Key, tickets: &mut Tickets) -> Option<Reply> {
        if key == Key::Char('u') {
            let undone = tickets.undo()?;
            self.was_moved = true;
            self.update(tickets);
            if self.list.rows().any(|row| row.number == undone) {
                self.choose(Some(undone), tickets);
            }
            return None;
        }
        let chosen = self.chosen()?;
        if key != Key::Esc && key != Key::Backspace {
            self.was_moved = true;
        }
        match key {
            Key::Enter => return Some(Reply::Open(chosen)),
            Key::Char(' ') if self.on_right.is_some() => {
                let waits = detail::names(&tickets.waits_for(chosen), None);
                let waits = if waits.is_empty() {
                    "its sub-tickets".into()
                } else {
                    waits
                };
                return Some(Reply::Say(format!("#{chosen} still waits for {waits}")));
            }
            Key::Char(' ') => {
                tickets.pretend(chosen);
                self.update(tickets);
            }
            Key::Right if self.on_right.is_none() => {
                let first = self.freed().next();
                self.on_right = first;
            }
            Key::Left => self.on_right = None,
            Key::Up => self.step(tickets, |at, _| at.saturating_sub(1)),
            Key::Down => self.step(tickets, |at, last| (at + 1).min(last)),
            Key::First => self.step(tickets, |_, _| 0),
            Key::Last => self.step(tickets, |_, last| last),
            Key::PageUp => self.turn_page(tickets, false),
            Key::PageDown => self.turn_page(tickets, true),
            _ => {}
        }
        None
    }

    /// Moves within the side you are on.
    fn step(&mut self, tickets: &Tickets, to: impl Fn(usize, usize) -> usize) {
        let numbers: Vec<u64> = match self.on_right {
            Some(_) => self.freed().collect(),
            None => self.list.rows().map(|row| row.number).collect(),
        };
        let at = numbers
            .iter()
            .position(|&number| Some(number) == self.chosen());
        let next = numbers[to(at.unwrap_or(0), numbers.len() - 1)];
        if self.on_right.is_some() {
            self.on_right = Some(next);
        } else {
            self.choose(Some(next), tickets);
        }
    }

    fn turn_page(&mut self, tickets: &Tickets, down: bool) {
        let (columns, rows) = self.page;
        let step = rows.saturating_sub(2).max(1);
        self.right.top = if down {
            self.right.top + step
        } else {
            self.right.top.saturating_sub(step)
        };
        if self.on_right.is_none() {
            return;
        }
        // The choice comes along. Where nothing can be chosen, it goes back to the left.
        let pieces = self.pieces(tickets, Look::new(false), columns);
        let seen = self.right.show_any(pieces.len(), rows);
        let freed: Vec<u64> = pieces
            .iter()
            .enumerate()
            .filter(|(at, _)| seen.contains(at))
            .filter_map(|(_, piece)| match piece {
                Piece::Freed(number, _) => Some(*number),
                Piece::Line(_) => None,
            })
            .collect();
        if !freed.contains(&self.on_right.unwrap_or_default()) {
            self.on_right = if down { freed.first() } else { freed.last() }.copied();
        }
    }

    // ---------- drawing ----------

    pub fn draw(
        &mut self,
        area: Rect,
        buffer: &mut Buffer,
        tickets: &Tickets,
        look: Look,
        repo: &str,
    ) {
        let (left, right) = if area.width >= WIDE {
            let left = area.width * 11 / 20;
            for y in area.top()..area.bottom() {
                buffer.set_string(area.x + left, y, "│", look.ink(Ink::Quiet));
            }
            let right = area.x + left + 2;
            (
                Rect::new(area.x, area.y, left - 1, area.height),
                Rect::new(right, area.y, area.right() - right, area.height),
            )
        } else {
            let head = if self.limit.is_none() { 1 } else { 2 };
            let needed = u16::try_from(self.lines.len())
                .unwrap_or(u16::MAX)
                .saturating_add(head);
            let needed = if self.has_rows() { needed } else { area.height };
            let top = needed.min(area.height / 2);
            let line = "─".repeat(area.width.into());
            buffer.set_string(area.x, area.y + top, line, look.ink(Ink::Quiet));
            let below = area.y + top + 1;
            (
                Rect::new(area.x, area.y, area.width, top),
                Rect::new(area.x, below, area.width, area.bottom() - below),
            )
        };
        self.draw_left(left, buffer, tickets, look, repo);
        self.draw_right(right, buffer, tickets, look);
    }

    fn draw_left(
        &mut self,
        mut area: Rect,
        buffer: &mut Buffer,
        tickets: &Tickets,
        look: Look,
        repo: &str,
    ) {
        let columns = usize::from(area.width);
        if !self.limit.is_none() {
            let text = look::shorten(&self.limit_text(), columns);
            buffer.set_string(area.x, area.y, text, look.bold(Ink::Hint));
            area = below(area, 1);
        }
        if !self.has_rows() {
            let text = look::wrap(&self.empty_text(tickets, repo), columns);
            for (at, line) in (0..area.height).zip(&text) {
                buffer.set_string(area.x, area.y + at, line, look.ink(Ink::Plain));
            }
            area = below(
                area,
                u16::try_from(text.len())
                    .unwrap_or(u16::MAX)
                    .min(area.height),
            );
        } else {
            let counts = Span::styled(COUNTS, look.ink(Ink::Quiet));
            let name = Span::styled("What can start now", look.bold(Ink::Plain));
            let head = look::row(vec![], name, vec![counts], columns);
            buffer.set_line(area.x, area.y, &head, area.width);
            area = below(area, 1);
        }
        let is_chosen = |entry: &Entry| match *entry {
            Entry::Row(group, row) => Some(self.list.groups[group].rows[row].number) == self.chosen,
            _ => false,
        };
        let rows = usize::from(area.height);
        let chosen = self.lines.iter().position(is_chosen);
        let wanted = chosen.map_or(0..0, |at| self.wanted(at, rows));
        let seen = self.left.show(self.lines.len(), rows, wanted);
        for (y, at) in (area.y..).zip(seen.clone()) {
            let line = self.draw_entry(self.lines[at], tickets, look, columns);
            buffer.set_line(area.x, y, &line, area.width);
            if chosen == Some(at) && self.on_right.is_none() {
                buffer.set_style(Rect::new(area.x, y, area.width, 1), CHOSEN);
            }
        }
        if seen.end < self.lines.len() && seen.len() < rows {
            let hidden = &self.lines[seen.end..];
            let count = |wanted: fn(&&Entry) -> bool| hidden.iter().filter(wanted).count();
            let rows_below = count(|entry| matches!(entry, Entry::Row(..)));
            let others = count(|entry| !matches!(entry, Entry::Blank));
            let more = if rows_below > 0 { rows_below } else { others };
            let text = format!("  {}", look::more(more));
            buffer.set_string(area.x, area.bottom() - 1, text, look.ink(Ink::Quiet));
        }
    }

    /// The lines that should be in sight with a row: the heading above the first one, and the
    /// end of the list below the last one.
    fn wanted(&self, at: usize, rows: usize) -> Range<usize> {
        let is_first = matches!(self.lines[at], Entry::Row(_, 0));
        let is_last = !self.lines[at + 1..]
            .iter()
            .any(|entry| matches!(entry, Entry::Row(..)));
        let end = if is_last {
            self.lines.len().min(at + rows)
        } else {
            at + 1
        };
        // The row itself comes first, the end of the list last.
        let start = if is_first { at - 1 } else { at };
        start..end.min(start + rows.max(2) - 1).max(at + 1)
    }

    fn draw_entry(
        &self,
        entry: Entry,
        tickets: &Tickets,
        look: Look,
        columns: usize,
    ) -> Line<'static> {
        match entry {
            Entry::Blank => Line::default(),
            Entry::Blocked => {
                let blocked = self.list.blocked;
                let are = if blocked == 1 { "is" } else { "are" };
                let mark = look::mark(State::Blocked);
                Line::from(format!("{mark} {blocked} more {are} Blocked"))
            }
            Entry::Cycle(at) => {
                let line = look.hint(&self.list.cycles[at]);
                Line::styled(look::shorten(&line.to_string(), columns), line.style)
            }
            Entry::Heading(at) => self.draw_heading(at, look, columns),
            Entry::Row(group, row) => {
                self.draw_row(&self.list.groups[group].rows[row], tickets, look, columns)
            }
        }
    }

    fn draw_heading(&self, at: usize, look: Look, columns: usize) -> Line<'static> {
        let style = look.bold(Ink::Belongs);
        let Some(heading) = &self.list.groups[at].container else {
            return Line::styled("No Container", style);
        };
        let hints: Vec<String> = heading.hints.iter().map(|hint| hint.to_string()).collect();
        let mut right = vec![];
        if heading.hints.iter().any(|hint| hint.has_mark()) {
            let hints = format!("{} {}", look::HINT, hints.join(" · "));
            right.push(Span::styled(
                look::shorten(&hints, columns / 2),
                look.ink(Ink::Hint),
            ));
        }
        let name = Span::styled(
            format!("{} {} ", look::mark(State::Container), heading.name),
            style,
        );
        look::row(
            vec![name],
            Span::styled(heading.title.as_str(), style),
            right,
            columns,
        )
    }

    fn draw_row(&self, row: &Row, tickets: &Tickets, look: Look, columns: usize) -> Line<'static> {
        let is_chosen = Some(row.number) == self.chosen && self.on_right.is_some();
        let arrow = if is_chosen { look::ARROW } else { " " };
        let left = vec![
            Span::raw(format!("{arrow} ")),
            look.mark(row.state),
            Span::raw(format!(" #{} ", row.number)),
        ];
        let mut right = vec![];
        if row.is_new {
            right.push(Span::styled(
                format!(" {}", look::NEW),
                look.bold(Ink::Freed),
            ));
        }
        if row.has_hint {
            right.push(Span::styled(
                format!(" {}", look::HINT),
                look.bold(Ink::Hint),
            ));
        }
        if let Some(text_link) = &row.text_link {
            right.extend([Span::raw(" "), look.text_link(text_link)]);
        }
        let count = |count: usize| match count {
            0 => format!("{:>6}", "·"),
            count => format!("{count:>6}"),
        };
        let counts = count(row.frees.at_once) + &count(row.frees.later);
        right.push(Span::styled(counts, look.ink(Ink::Freed)));
        let title = tickets
            .ticket(row.number)
            .map_or("", |ticket| ticket.title.as_str());
        look::row(left, Span::raw(title), right, columns)
    }

    fn limit_text(&self) -> String {
        let (shown, of) = (self.list.shown(), self.list.of);
        let mut text = format!("Only: {} · {shown} of {of}", self.limit_values());
        if self.list.new_outside > 0 {
            text += &format!(" · {} new outside", self.list.new_outside);
        }
        text
    }

    fn limit_values(&self) -> String {
        let values: Vec<&str> = self.limit.values().map(String::as_str).collect();
        values.join(" + ")
    }

    /// What stands in place of the list if nothing can start.
    fn empty_text(&self, tickets: &Tickets, repo: &str) -> String {
        let blocked = self.list.blocked;
        if !self.limit.is_none() {
            return format!(
                "Nothing to start with {}. {blocked} blocked.",
                self.limit_values()
            );
        }
        let closed = tickets.closed_count();
        if closed < tickets.all().len() {
            return match (tickets.pretended().is_empty(), blocked) {
                (false, _) => "Nothing left to start. u undoes the last pretence.".into(),
                (true, 0) => "Nothing to start. / finds every ticket.".into(),
                (true, _) => format!("Nothing to start. {blocked} blocked, / finds them."),
            };
        }
        match (tickets.closed(), closed) {
            (ClosedTickets::StillLoading, _) => {
                "No open tickets. Closed tickets still loading.".into()
            }
            (_, 0) => format!("{repo} has no tickets yet. r looks again."),
            _ => format!("No open tickets. {closed} closed, / finds them."),
        }
    }

    fn draw_right(&mut self, area: Rect, buffer: &mut Buffer, tickets: &Tickets, look: Look) {
        let (columns, rows) = (usize::from(area.width), usize::from(area.height));
        let pieces = self.pieces(tickets, look, columns);
        let is_chosen = |piece: &Piece| match piece {
            Piece::Freed(number, _) => Some(*number) == self.on_right,
            Piece::Line(_) => false,
        };
        let chosen = pieces.iter().position(is_chosen);
        let seen = match chosen {
            Some(at) => self.right.show(pieces.len(), rows, at..at + 1),
            None => self.right.show_any(pieces.len(), rows),
        };
        self.page = (columns, rows);
        for (y, at) in (area.y..).zip(seen.clone()) {
            let line = match &pieces[at] {
                Piece::Line(line) => line.clone(),
                Piece::Freed(number, names_others) => {
                    self.draw_freed(*number, *names_others, tickets, look, columns)
                }
            };
            buffer.set_line(area.x, y, &line, area.width);
            if chosen == Some(at) {
                buffer.set_style(Rect::new(area.x, y, area.width, 1), CHOSEN);
            }
        }
        if seen.end < pieces.len() && seen.len() < rows {
            let hidden = pieces[seen.end..].iter();
            let freed = hidden
                .filter(|piece| matches!(piece, Piece::Freed(..)))
                .count();
            let more = match freed {
                0 => format!("  {} more text", look::MORE),
                freed => format!("  {}", look::more(freed)),
            };
            buffer.set_string(area.x, area.bottom() - 1, more, look.ink(Ink::Quiet));
        }
    }

    /// Everything on the right side, from the title to the ticket's own text.
    fn pieces(&self, tickets: &Tickets, look: Look, columns: usize) -> Vec<Piece> {
        let Some((number, ticket)) = self.chosen.and_then(|n| Some((n, tickets.ticket(n)?))) else {
            return vec![];
        };
        let name = crate::tickets::Name::here(number);
        let state = tickets.state(number);
        let mut lines = detail::title(look, state, &name, &ticket.title, columns);
        lines.extend(detail::facts(tickets, number, columns));
        lines.extend(detail::hints(tickets, look, number, columns));
        lines.push(Line::default());
        let (at_once, later) = (self.frees.at_once.len(), self.frees.later.len());
        let head = match (at_once, later) {
            (0, 0) => "Frees nothing".into(),
            (at_once, 0) => format!("Frees {at_once} at once"),
            (0, later) => format!("Frees nothing at once, {later} later"),
            (at_once, later) => format!("Frees {at_once} at once, {later} later"),
        };
        lines.push(Line::styled(head, look.bold(Ink::Freed)));
        let mut pieces: Vec<Piece> = lines.into_iter().map(Piece::Line).collect();
        pieces.extend(
            self.frees
                .at_once
                .iter()
                .map(|&freed| Piece::Freed(freed, false)),
        );
        if later > 0 {
            if at_once > 0 {
                pieces.push(Piece::Line(Line::default()));
            }
            let head = Line::styled(format!("After that {later}"), look.bold(Ink::Freed));
            pieces.push(Piece::Line(head));
            pieces.extend(
                self.frees
                    .later
                    .iter()
                    .map(|&freed| Piece::Freed(freed, true)),
            );
        }
        let text = detail::text(tickets, number, columns);
        if !text.is_empty() {
            pieces.push(Piece::Line(Line::default()));
            pieces.extend(text.into_iter().map(Piece::Line));
        }
        pieces
    }

    fn draw_freed(
        &self,
        number: u64,
        names_others: bool,
        tickets: &Tickets,
        look: Look,
        columns: usize,
    ) -> Line<'static> {
        let left = vec![
            Span::raw("  "),
            look.mark(tickets.state(number)),
            Span::raw(format!(" #{number} ")),
        ];
        let mut right = vec![];
        let others = detail::names(&tickets.waits_for(number), self.chosen);
        if names_others && !others.is_empty() {
            let others = look::shorten(&format!(" after {others}"), columns * 2 / 5);
            right.push(Span::styled(others, look.ink(Ink::Blocker)));
        }
        let title = tickets
            .ticket(number)
            .map_or("", |ticket| ticket.title.as_str());
        look::row(left, Span::raw(title), right, columns)
    }
}

/// The area without its first rows.
fn below(area: Rect, rows: u16) -> Rect {
    Rect::new(area.x, area.y + rows, area.width, area.height - rows)
}
