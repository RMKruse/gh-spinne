//! The Web: one ticket in the centre, and a fixed side for each kind of link.

use super::look::{self, CHOSEN, Ink, Look};
use super::scroll::Scroll;
use super::{Key, detail};
use crate::tickets::{ClosedTickets, Name, Neighbour, Neighbours, State, Tickets};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use std::ops::Range;

pub struct Web {
    centre: Centre,
    around: Neighbours,
    /// Whether the centre is closed, for real or pretended.
    is_over: bool,
    /// The centres before this one, the first one first.
    trail: Vec<u64>,
    side: Side,
    /// The place on that side, and who stands there.
    at: usize,
    who: Option<Name>,
    /// One for each side.
    scrolls: [Scroll; 6],
    detail: Scroll,
    /// The rows of the detail area, when it was last drawn.
    page: usize,
    /// How many columns of tickets each side has, when it was last drawn.
    columns: [usize; 6],
}

/// The ticket in the middle.
struct Centre {
    number: u64,
    /// What the link carried, until the ticket itself is there.
    link: Option<Neighbour>,
    has_failed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Centre,
    Container,
    Blockers,
    Freed,
    SubTickets,
    TextLinks,
}

pub enum Reply {
    Say(String),
    /// Get this ticket, because it is not loaded.
    Fetch(u64),
    ToFlow,
}

impl Web {
    pub fn new(number: u64, tickets: &Tickets) -> Self {
        let mut web = Web {
            centre: Centre {
                number,
                link: None,
                has_failed: false,
            },
            around: Neighbours::default(),
            is_over: false,
            trail: vec![],
            side: Side::Centre,
            at: 0,
            who: None,
            scrolls: [Scroll::default(); 6],
            detail: Scroll::default(),
            page: 1,
            columns: [1; 6],
        };
        web.settle(number, None, tickets);
        web
    }

    /// Moves the centre and remembers the one before.
    pub fn go_to(&mut self, number: u64, tickets: &Tickets) {
        if number != self.centre.number {
            self.trail.push(self.centre.number);
        }
        self.settle(number, None, tickets);
    }

    fn settle(&mut self, number: u64, link: Option<Neighbour>, tickets: &Tickets) {
        self.centre = Centre {
            number,
            link,
            has_failed: false,
        };
        self.look_around(tickets);
        self.scrolls = [Scroll::default(); 6];
        self.choose(Side::Centre, 0);
    }

    fn look_around(&mut self, tickets: &Tickets) {
        let number = self.centre.number;
        self.around = tickets.neighbours(number).unwrap_or_default();
        self.is_over = tickets.ticket(number).is_some() && tickets.state(number).is_closed();
    }

    /// The tickets have changed. Says so if the centre is gone, and fails if no earlier centre is
    /// left either.
    pub fn update(&mut self, tickets: &Tickets) -> Result<Option<String>, String> {
        let number = self.centre.number;
        if tickets.ticket(number).is_some() {
            self.centre.link = None;
            self.look_around(tickets);
            self.find_again();
            return Ok(None);
        }
        if self.centre.link.is_some() {
            return Ok(None);
        }
        let gone = format!("#{number} no longer exists here");
        if self.step_back(tickets) {
            Ok(Some(gone))
        } else {
            Err(gone)
        }
    }

    /// Goes to the nearest centre before this one that still exists, if there is one.
    fn step_back(&mut self, tickets: &Tickets) -> bool {
        while let Some(before) = self.trail.pop() {
            if tickets.ticket(before).is_some() {
                self.settle(before, None, tickets);
                return true;
            }
        }
        false
    }

    /// The selection stays on its ticket. If that is gone, it moves to the next one on that side,
    /// otherwise to the centre.
    fn find_again(&mut self) {
        let side = self.on(self.side);
        let same = side
            .iter()
            .position(|neighbour| Some(&neighbour.name) == self.who.as_ref());
        match (same, side.len()) {
            (Some(at), _) => self.at = at,
            (None, 0) => self.choose(Side::Centre, 0),
            (None, count) => self.choose(self.side, self.at.min(count - 1)),
        }
    }

    /// The single ticket that was asked for could not be loaded.
    pub fn fail(&mut self, number: u64) {
        if self.centre.number == number && self.centre.link.is_some() {
            self.centre.has_failed = true;
        }
    }

    fn on(&self, side: Side) -> &[Neighbour] {
        match side {
            Side::Centre => &[],
            Side::Container => self.around.container.as_slice(),
            Side::Blockers => &self.around.blockers.shown,
            Side::Freed => &self.around.freed.shown,
            Side::SubTickets => &self.around.sub_tickets,
            Side::TextLinks => &self.around.text_links,
        }
    }

    fn choose(&mut self, side: Side, at: usize) {
        let who = self
            .on(side)
            .get(at)
            .map(|neighbour| neighbour.name.clone());
        (self.side, self.at, self.who) = (side, at, who);
        self.detail = Scroll::default();
    }

    /// Goes to the first ticket of a side, if it has any.
    fn enter(&mut self, side: Side) -> bool {
        let has_any = !self.on(side).is_empty();
        if has_any {
            self.choose(side, 0);
        }
        has_any
    }

    fn neighbour(&self) -> Option<&Neighbour> {
        self.on(self.side).get(self.at)
    }

    /// The ticket that `o` opens, with its address.
    pub fn chosen(&self, tickets: &Tickets) -> Option<(Name, String)> {
        let link = self.neighbour().or(self.centre.link.as_ref());
        if let Some(link) = link {
            return Some((link.name.clone(), link.url.clone()));
        }
        let ticket = tickets.ticket(self.centre.number)?;
        Some((Name::here(ticket.number), ticket.url.clone()))
    }

    pub fn key(&mut self, key: Key, tickets: &Tickets) -> Option<Reply> {
        match key {
            Key::Esc => return Some(Reply::ToFlow),
            Key::Backspace => {
                let left = self.centre.number;
                if !self.step_back(tickets) {
                    return Some(Reply::ToFlow);
                }
                self.point_at(left);
            }
            Key::Enter => return self.move_centre(tickets),
            Key::Char(' ') => return Some(Reply::Say("Space works in the Flow".into())),
            Key::Char(letter @ ('u' | 'L')) => {
                return Some(Reply::Say(format!("{letter} works in the Flow")));
            }
            Key::PageUp => self.detail.top = self.detail.top.saturating_sub(self.step()),
            Key::PageDown => self.detail.top += self.step(),
            Key::First if self.side != Side::Centre => self.choose(self.side, 0),
            Key::Last if self.side != Side::Centre => {
                self.choose(self.side, self.on(self.side).len() - 1);
            }
            Key::Up | Key::Down | Key::Left | Key::Right => self.arrow(key),
            _ => {}
        }
        None
    }

    /// A page of the detail area, with one line that stays in sight.
    fn step(&self) -> usize {
        self.page.saturating_sub(2).max(1)
    }

    /// Chooses the neighbour with this number, wherever it stands.
    fn point_at(&mut self, number: u64) {
        let name = Name::here(number);
        let sides = [
            Side::Blockers,
            Side::Freed,
            Side::Container,
            Side::SubTickets,
            Side::TextLinks,
        ];
        for side in sides {
            if let Some(at) = self.on(side).iter().position(|other| other.name == name) {
                return self.choose(side, at);
            }
        }
    }

    fn move_centre(&mut self, tickets: &Tickets) -> Option<Reply> {
        let Some(neighbour) = self.neighbour().cloned() else {
            // A ticket that could not be loaded gets another try.
            let is_missing = std::mem::take(&mut self.centre.has_failed);
            return is_missing.then_some(Reply::Fetch(self.centre.number));
        };
        if neighbour.name.elsewhere.is_some() {
            return Some(Reply::Say(format!(
                "{} is in another repository, o opens it in the browser",
                neighbour.name
            )));
        }
        let number = neighbour.name.number;
        self.go_to(number, tickets);
        if tickets.ticket(number).is_some() {
            return None;
        }
        self.centre.link = Some(neighbour);
        Some(Reply::Fetch(number))
    }

    fn arrow(&mut self, key: Key) {
        let last = self.on(self.side).len().saturating_sub(1);
        match (self.side, key) {
            (Side::Centre, Key::Left) => _ = self.enter(Side::Blockers),
            (Side::Centre, Key::Right) => _ = self.enter(Side::Freed),
            (Side::Centre, Key::Up) => _ = self.enter(Side::Container),
            (Side::Centre, _) => _ = self.enter(Side::SubTickets) || self.enter(Side::TextLinks),
            (Side::Container, Key::Down) => self.choose(Side::Centre, 0),
            (Side::Container, _) => {}
            (Side::Blockers, Key::Right) | (Side::Freed, Key::Left) => {
                self.choose(Side::Centre, 0);
            }
            (Side::Blockers | Side::Freed, Key::Up) => {
                self.choose(self.side, self.at.saturating_sub(1));
            }
            (Side::Blockers | Side::Freed, Key::Down) => {
                self.choose(self.side, (self.at + 1).min(last));
            }
            (Side::Blockers | Side::Freed, _) => {}
            (Side::SubTickets | Side::TextLinks, _) => self.arrow_in_panel(key, last),
        }
    }

    /// In the panels, tickets stand in columns, row by row.
    fn arrow_in_panel(&mut self, key: Key, last: usize) {
        let columns = self.columns[self.side as usize];
        let (row, column) = (self.at / columns, self.at % columns);
        match key {
            Key::Up if row == 0 => self.choose(Side::Centre, 0),
            Key::Up => self.choose(self.side, self.at - columns),
            Key::Down if row < last / columns => {
                self.choose(self.side, (self.at + columns).min(last));
            }
            Key::Left if column > 0 => self.choose(self.side, self.at - 1),
            Key::Right if column + 1 < columns && self.at < last => {
                self.choose(self.side, self.at + 1);
            }
            Key::Right if self.side == Side::SubTickets => self.cross(row, Side::TextLinks),
            Key::Left if self.side == Side::TextLinks => self.cross(row, Side::SubTickets),
            _ => {}
        }
    }

    /// Crosses to the other panel, to the ticket at the same height that is next to the edge.
    fn cross(&mut self, row: usize, to: Side) {
        let Some(last) = self.on(to).len().checked_sub(1) else {
            return;
        };
        let columns = self.columns[to as usize];
        let height = row.saturating_sub(self.scrolls[self.side as usize].top);
        let row = (self.scrolls[to as usize].top + height).min(last / columns);
        let column = if to == Side::SubTickets {
            columns - 1
        } else {
            0
        };
        self.choose(to, (row * columns + column).min(last));
    }

    // ---------- drawing ----------

    pub fn draw(&mut self, area: Rect, buffer: &mut Buffer, tickets: &Tickets, look: Look) {
        let detail = (area.height.saturating_sub(12) / 3).clamp(2, 10);
        let picture = Rect::new(area.x, area.y, area.width, area.height - detail - 1);
        self.draw_picture(picture, buffer, tickets, look);
        let line = "─".repeat(area.width.into());
        buffer.set_string(area.x, picture.bottom(), line, look.ink(Ink::Quiet));
        if tickets.closed() == ClosedTickets::StillLoading {
            let text = " closed tickets still loading ";
            let x = area.right() - look::width(text) as u16 - 2;
            buffer.set_string(x, picture.bottom(), text, look.ink(Ink::Quiet));
        }
        let detail = Rect::new(area.x, picture.bottom() + 1, area.width, detail);
        self.draw_detail(detail, buffer, tickets, look);
    }

    fn draw_picture(&mut self, area: Rect, buffer: &mut Buffer, tickets: &Tickets, look: Look) {
        let frame = Frame::new(area);
        self.draw_centre(&frame, buffer, tickets, look);
        self.draw_container(&frame, buffer, look);
        let has_subs = !self.around.sub_tickets.is_empty() || self.around.unseen_sub_tickets > 0;
        let has_texts = !self.around.text_links.is_empty();
        let below = if has_subs || has_texts {
            frame.panels
        } else {
            area.bottom()
        };
        self.draw_side(Side::Blockers, &frame, below, buffer, look);
        self.draw_side(Side::Freed, &frame, below, buffer, look);
        let panel = |x: u16, right: u16| {
            Rect::new(x, frame.panels, right - x, area.bottom() - frame.panels)
        };
        let middle = area.x + area.width / 2;
        let (subs, texts) = if has_subs && has_texts {
            (panel(area.x, middle - 1), panel(middle + 1, area.right()))
        } else {
            (panel(area.x, area.right()), panel(area.x, area.right()))
        };
        if has_subs {
            self.draw_panel(Side::SubTickets, subs, &frame, buffer, look);
        }
        if has_texts {
            self.draw_panel(Side::TextLinks, texts, &frame, buffer, look);
        }
    }

    fn draw_centre(&self, frame: &Frame, buffer: &mut Buffer, tickets: &Tickets, look: Look) {
        let area = frame.centre;
        let number = self.centre.number;
        let ticket = tickets.ticket(number);
        let (state, title, words) = match (&self.centre.link, ticket) {
            (None, Some(ticket)) => {
                let state = tickets.state(number);
                (state, ticket.title.as_str(), detail::in_words(state))
            }
            (link, _) => {
                let words = if self.centre.has_failed {
                    "not loaded"
                } else {
                    "loading"
                };
                let title = link.as_ref().map_or("", |link| link.title.as_str());
                (
                    link.as_ref().map_or(State::Unknown, |link| link.state),
                    title,
                    words,
                )
            }
        };
        let words = words.split(" as ").next().unwrap_or(words);
        let style = look.ink(Ink::Plain);
        let inner = usize::from(area.width) - 2;
        let edge = |left: &str, right: &str| format!("{left}{}{right}", "━".repeat(inner));
        buffer.set_string(area.x, area.y, edge("┏", "┓"), style);
        buffer.set_string(area.x, area.bottom() - 1, edge("┗", "┛"), style);
        let texts = look::wrap(title, inner - 2);
        for y in area.y + 1..area.bottom() - 1 {
            buffer.set_string(area.x, y, "┃", style);
            buffer.set_string(area.right() - 1, y, "┃", style);
            let row = usize::from(y - area.y - 1);
            let width = area.width - 4;
            if row == 0 {
                let name = Span::styled(format!(" #{number}  "), look.bold(Ink::Plain));
                let line = Line::from(vec![look.mark(state), name, Span::raw(words)]);
                buffer.set_line(area.x + 2, y, &line, width);
                if self.side == Side::Centre {
                    buffer.set_style(Rect::new(area.x + 1, y, area.width - 2, 1), CHOSEN);
                }
            } else if let Some(text) = texts.get(row - 1) {
                let is_last = y == area.bottom() - 2;
                let text = if is_last && texts.len() > row {
                    look::shorten(&texts[row - 1..].join(" "), width.into())
                } else {
                    text.clone()
                };
                buffer.set_string(area.x + 2, y, text, look.title(state));
            }
        }
    }

    fn draw_container(&self, frame: &Frame, buffer: &mut Buffer, look: Look) {
        let Some(container) = &self.around.container else {
            return;
        };
        let area = frame.area;
        let x = frame.centre.x;
        let columns = usize::from(area.right() - x);
        let line = self.entry(container, look, columns, Side::Container);
        buffer.set_line(x, area.y, &line, area.right() - x);
        if self.side == Side::Container {
            let width = look::width(line.to_string().trim_end()) as u16;
            let width = width.min(area.right() - x);
            buffer.set_style(Rect::new(x, area.y, width, 1), CHOSEN);
        }
        for y in area.y + 1..frame.centre.y {
            buffer.set_string(x + 2, y, "│", look.ink(Ink::Belongs));
        }
    }

    /// The blockers on the left or the freed tickets on the right, each with a line to the box.
    fn draw_side(
        &mut self,
        side: Side,
        frame: &Frame,
        below: u16,
        buffer: &mut Buffer,
        look: Look,
    ) {
        let is_left = side == Side::Blockers;
        let ink = if is_left { Ink::Blocker } else { Ink::Freed };
        let area = if is_left { frame.left } else { frame.right };
        let heading = self.heading(side);
        if heading.is_empty() {
            return;
        }
        let columns = usize::from(area.width);
        let middle = frame.centre.y + frame.centre.height / 2;
        let rows = below - (area.y + 1);
        let count = self.on(side).len();
        let shown = u16::try_from(count).unwrap_or(u16::MAX).min(rows);
        // Around the middle of the box, as far as there is room.
        let start = middle
            .saturating_sub(shown / 2)
            .max(area.y + 1)
            .min(below - shown.max(1));
        let text = fit_parts(&heading, columns).unwrap_or_default();
        buffer.set_string(area.x, start - 1, text, look.bold(ink));
        let wanted = self.wanted(side);
        let seen = self.scrolls[side as usize].show(count, shown.into(), wanted);
        let last = start + seen.len() as u16;
        for (y, at) in (start..).zip(seen.clone()) {
            let neighbour = &self.on(side)[at];
            // On the left a blank stays free before the line begins.
            let line = self.entry(neighbour, look, columns - usize::from(is_left), side);
            buffer.set_line(area.x, y, &line, area.width);
            if (self.side, self.at) == (side, at) {
                buffer.set_style(Rect::new(area.x, y, area.width, 1), CHOSEN);
            }
            if is_left {
                // The line starts where the text ends.
                let used = look::width(line.to_string().trim_end()) as u16;
                if (self.side, self.at) != (side, at) {
                    let length = usize::from(area.width - used.min(area.width));
                    let line = format!("{:─>1$}", "", length.saturating_sub(1));
                    buffer.set_string(area.x + used + 1, y, line, look.ink(ink));
                }
            }
        }
        if seen.end < count && y_is_free(last, start, shown) {
            let more = look::more(count - seen.end);
            buffer.set_string(area.x, last, more, look.ink(Ink::Quiet));
        }
        if !seen.is_empty() {
            frame.join(is_left, start..last, middle, buffer, look.ink(ink));
        }
    }

    /// One neighbour: what lies beyond it, its mark, number and title, and whether you came from
    /// there. Only the title gets shorter.
    fn entry(
        &self,
        neighbour: &Neighbour,
        look: Look,
        columns: usize,
        side: Side,
    ) -> Line<'static> {
        let beyond = Span::styled(
            match (neighbour.beyond, side) {
                (0, _) => String::new(),
                (beyond, Side::Blockers) => format!("{beyond} {} ", look::BEYOND),
                (beyond, _) => format!(" {} {beyond}", look::BEYOND),
            },
            look.ink(Ink::Quiet),
        );
        let is_first = side == Side::Blockers;
        // On the left, all marks stand below each other.
        let widest = self
            .on(side)
            .iter()
            .map(|other| other.beyond)
            .max()
            .unwrap_or(0);
        let indent = match (is_first, widest) {
            (true, 1..) => widest.to_string().len() + 3 - beyond.width(),
            _ => 0,
        };
        let mut left = vec![Span::raw(" ".repeat(indent))];
        let mut right = vec![];
        if is_first {
            left.push(beyond);
        } else if neighbour.beyond > 0 {
            right.push(beyond);
        }
        if self
            .trail
            .last()
            .is_some_and(|&before| neighbour.name == Name::here(before))
        {
            right.insert(0, Span::raw(format!(" {}", look::CAME_FROM)));
        }
        let mut name = neighbour.name.to_string();
        // A long name of another repository loses its start, never its number.
        let used: usize = left.iter().chain(&right).map(Span::width).sum();
        let room = columns.saturating_sub(used + 4);
        if neighbour.name.elsewhere.is_some() {
            name = look::shorten_start(&name, room);
        }
        left.push(look.mark(neighbour.state));
        left.push(Span::styled(
            format!(" {name} "),
            look.title(neighbour.state),
        ));
        let title = Span::styled(neighbour.title.as_str(), look.title(neighbour.state));
        if right.is_empty() {
            return look::row(left, title, right, columns);
        }
        // Marks stand right behind the title and not at the far edge.
        let used: usize = left.iter().chain(&right).map(Span::width).sum();
        let title = look::shorten(&title.content, columns.saturating_sub(used));
        left.push(Span::styled(title, look.title(neighbour.state)));
        left.extend(right);
        Line::from(left)
    }

    fn wanted(&self, side: Side) -> Range<usize> {
        if self.side == side {
            self.at..self.at + 1
        } else {
            0..0
        }
    }

    /// What a side is called, the most important part first. Later parts may be left out.
    fn heading(&self, side: Side) -> Vec<String> {
        let shown = self.on(side);
        let closed = shown.iter().filter(|other| other.state.is_closed()).count();
        let open = shown.len() - closed;
        let (unreadable, implied) = match side {
            Side::Blockers => (
                self.around.unreadable_blockers,
                self.around.blockers.implied,
            ),
            _ => (0, self.around.freed.implied),
        };
        let mut parts = vec![];
        let mut add = |count: usize, words: &str| {
            if count > 0 {
                parts.push(format!("{count} {words}"));
            }
        };
        match side {
            Side::Blockers | Side::Freed if shown.is_empty() && unreadable == 0 => {}
            // The centre is closed, so nothing waits any more.
            Side::Blockers | Side::Freed if self.is_over || open + unreadable == 0 => {
                let before = if side == Side::Freed {
                    "Freed"
                } else {
                    "Waited for"
                };
                add(unreadable, "you cannot see");
                add(if open > 0 { closed } else { 0 }, "closed");
                add(implied, "implied");
                parts.insert(0, format!("{before} {}", shown.len()));
            }
            Side::Blockers => {
                add(unreadable, "you cannot see");
                add(closed, "closed");
                add(implied, "implied");
                if open > 0 {
                    parts.insert(0, format!("Waits for {open}"));
                } else {
                    parts[0].insert_str(0, "Waits for ");
                }
            }
            Side::Freed => {
                let freed = self.around.freed.freed;
                let waits = if open - freed == 1 {
                    "only waits"
                } else {
                    "only wait"
                };
                add(open - freed, waits);
                add(closed, "closed");
                add(implied, "implied");
                let freed = if freed == 0 {
                    "nothing".into()
                } else {
                    freed.to_string()
                };
                parts.insert(0, format!("Frees {freed}"));
            }
            Side::SubTickets => {
                let unseen = self.around.unseen_sub_tickets;
                add(closed, "closed");
                add(unseen, "not shown");
                parts.insert(0, format!("Contains {}", shown.len() + unseen));
            }
            Side::TextLinks => {
                add(closed, "closed");
                parts.insert(0, format!("Text links {}", shown.len()));
            }
            Side::Centre | Side::Container => {}
        }
        parts
    }

    /// The sub-tickets or the Text links below the box, in as many columns as fit.
    fn draw_panel(
        &mut self,
        side: Side,
        area: Rect,
        frame: &Frame,
        buffer: &mut Buffer,
        look: Look,
    ) {
        let is_text = side == Side::TextLinks;
        let (ink, across, down) = if is_text {
            (Ink::Quiet, "┄", "┊")
        } else {
            (Ink::Belongs, "─", "│")
        };
        let join = if is_text {
            frame.centre.right() - 3
        } else {
            frame.centre.x + 2
        };
        for y in frame.centre.bottom()..area.y {
            buffer.set_string(join, y, down, look.ink(ink));
        }
        let line = across.repeat(area.width.into());
        buffer.set_string(area.x, area.y, line, look.ink(ink));
        buffer.set_string(join, area.y, "┴", look.ink(ink));
        // Left of the joint if there is room, otherwise right of it.
        let parts = self.heading(side);
        let before = usize::from(join.saturating_sub(area.x + 3));
        let after = usize::from(area.right() - join).saturating_sub(4);
        let room = before.max(after);
        let text = fit_parts(&parts, room).unwrap_or_default();
        let x = if look::width(&text) <= before {
            area.x + 1
        } else {
            join + 2
        };
        let style = if is_text {
            look.bold(Ink::Plain)
        } else {
            look.bold(ink)
        };
        buffer.set_string(x, area.y, format!(" {text} "), style);

        let width = usize::from(area.width);
        let columns = ((width + 2) / 30).max(1);
        self.columns[side as usize] = columns;
        let column = (width + 2) / columns;
        let count = self.on(side).len();
        let rows = usize::from(area.height - 1);
        let wanted = if self.side == side {
            self.at / columns..self.at / columns + 1
        } else {
            0..0
        };
        let seen = self.scrolls[side as usize].show(count.div_ceil(columns), rows, wanted);
        for (y, row) in (area.y + 1..).zip(seen.clone()) {
            for at in row * columns..((row + 1) * columns).min(count) {
                let x = area.x + (at % columns * column) as u16;
                let line = self.entry(&self.on(side)[at], look, column - 2, side);
                buffer.set_line(x, y, &line, column as u16 - 2);
                if (self.side, self.at) == (side, at) {
                    buffer.set_style(Rect::new(x, y, column as u16 - 2, 1), CHOSEN);
                }
            }
        }
        let hidden = count.saturating_sub(seen.end * columns);
        if hidden > 0 && seen.len() < rows {
            let more = look::more(hidden);
            buffer.set_string(area.x, area.bottom() - 1, more, look.ink(Ink::Quiet));
        }
    }

    fn draw_detail(&mut self, area: Rect, buffer: &mut Buffer, tickets: &Tickets, look: Look) {
        let columns = usize::from(area.width);
        let far = self.neighbour().or(self.centre.link.as_ref());
        let far =
            far.filter(|n| n.name.elsewhere.is_some() || tickets.ticket(n.name.number).is_none());
        let mut lines = vec![];
        if let Some(far) = far {
            lines.extend(detail::title(
                look, far.state, &far.name, &far.title, columns,
            ));
            lines.extend(detail::far_facts(far, columns));
        } else {
            let number = self
                .neighbour()
                .map_or(self.centre.number, |other| other.name.number);
            if let Some(ticket) = tickets.ticket(number) {
                let state = tickets.state(number);
                let name = Name::here(number);
                lines.extend(detail::title(look, state, &name, &ticket.title, columns));
                lines.extend(detail::facts(tickets, number, columns));
                lines.extend(detail::hints(tickets, look, number, columns));
                lines.extend(detail::links(tickets, look, number, columns));
                lines.extend(detail::text(tickets, number, columns));
            }
        }
        let rows = usize::from(area.height);
        self.page = rows;
        // Two lines are too few to give one away for "more".
        self.detail.top = self.detail.top.min(lines.len().saturating_sub(rows));
        for (y, line) in (area.y..area.bottom()).zip(&lines[self.detail.top..]) {
            buffer.set_line(area.x, y, line, area.width);
        }
    }
}

/// Where everything stands. It depends on the window alone, so the box never moves.
struct Frame {
    area: Rect,
    centre: Rect,
    /// The texts on both sides, from the row of the first heading on.
    left: Rect,
    right: Rect,
    /// The first row of the panels.
    panels: u16,
    /// Blanks between the lines and the box, if there is room for them.
    gap: u16,
}

impl Frame {
    fn new(area: Rect) -> Self {
        // In a low window the box touches what stands above and below it.
        let is_low = area.height < 14;
        let width = (area.width * 3 / 10).clamp(22, 40);
        let above = if is_low {
            1
        } else {
            2 + (area.height - 11) / 4
        };
        let centre = Rect::new(area.x + (area.width - width) / 2, area.y + above, width, 6);
        let gap = u16::from(area.width >= 80);
        let panels = centre.bottom() + u16::from(!is_low);
        let height = panels - area.y - 1;
        // Beside the box stand an arrow of two signs and the line that joins all entries.
        let left = centre.x - area.x - gap - 4;
        let right = centre.right() + gap * 2 + 3;
        Frame {
            area,
            centre,
            left: Rect::new(area.x, area.y + 1, left, height),
            right: Rect::new(right, area.y + 1, area.right() - right, height),
            panels,
            gap,
        }
    }

    /// Draws the line that joins the entries of one side, and the arrows.
    fn join(
        &self,
        is_left: bool,
        rows: Range<u16>,
        middle: u16,
        buffer: &mut Buffer,
        style: ratatui::style::Style,
    ) {
        let x = if is_left {
            self.centre.x - self.gap - 3
        } else {
            self.centre.right() + self.gap
        };
        let (top, bottom) = (rows.start.min(middle), (rows.end - 1).max(middle));
        for y in top..=bottom {
            let is_entry = rows.contains(&y);
            let is_middle = y == middle;
            let (to_left, to_right) = if is_left {
                (is_entry, is_middle)
            } else {
                (is_middle, is_entry)
            };
            let sign = match (y > top, y < bottom, to_left, to_right) {
                (true, true, true, true) => "┼",
                (true, true, true, false) => "┤",
                (true, true, false, true) => "├",
                (true, true, false, false) => "│",
                (true, false, true, true) => "┴",
                (true, false, true, false) => "╯",
                (true, false, false, _) => "╰",
                (false, true, true, true) => "┬",
                (false, true, true, false) => "╮",
                (false, true, false, _) => "╭",
                (false, false, ..) => "─",
            };
            buffer.set_string(x, y, sign, style);
            if is_left {
                if is_entry {
                    buffer.set_string(x - 1, y, "─", style);
                }
                if is_middle {
                    buffer.set_string(x + 1, y, format!("─{}", look::ARROW), style);
                }
            } else {
                if is_middle && self.gap > 0 {
                    buffer.set_string(x - 1, y, "─", style);
                }
                if is_entry {
                    let line = "─".repeat(self.gap.into());
                    buffer.set_string(x + 1, y, format!("{line}{}", look::ARROW), style);
                }
            }
        }
    }
}

/// Whether a row is left below the entries to say how many more there are.
fn y_is_free(last: u16, start: u16, shown: u16) -> bool {
    last < start + shown
}

/// As many parts as fit, the first ones first.
fn fit_parts(parts: &[String], columns: usize) -> Option<String> {
    (1..=parts.len())
        .rev()
        .map(|count| parts[..count].join(" · "))
        .find(|text| look::width(text) <= columns)
        .or_else(|| parts.first().map(|first| look::shorten(first, columns)))
}
