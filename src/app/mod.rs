//! Shows the tickets: takes a key or news from the queue, and draws the window.

mod bars;
mod detail;
mod flow;
mod help;
mod limit;
pub mod look;
mod scroll;
mod search;
#[cfg(test)]
mod tests;
mod typing;
mod web;

use crate::loading::News;
use crate::loading::github::AllClosed;
use crate::loading::saved::{Content, Times};
use crate::problem::Problem;
use crate::tickets::{Name, Tickets};
use bars::Status;
use flow::Flow;
use help::Help;
use jiff::ZonedDateTime;
use limit::LimitList;
use look::{CHOSEN, Ink, Look};
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Block, BorderType, Clear, Widget};
use search::Search;
use web::Web;

/// The smallest window in which both views work.
const SMALLEST: (u16, u16) = (60, 16);

pub struct App {
    repo: String,
    tickets: Tickets,
    look: Look,
    flow: Flow,
    /// Open while the Web is shown instead of the Flow.
    web: Option<Web>,
    over: Option<Over>,
    status: Status,
    /// How many open tickets are there, until all of them are.
    first_load: Option<(usize, usize)>,
    /// Stands in the bottom line until the next key.
    message: Option<String>,
    size: (u16, u16),
}

/// What lies over the view.
enum Over {
    Search(Search),
    Limit(LimitList),
    Help(Help),
}

/// What the app needs from the world outside.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    Refresh,
    Fetch(u64),
    Browse(Name, String),
    /// The tickets that came with these times are taken in and can be saved.
    Keep(Times),
    Quit,
    End(Problem),
}

/// A key, whatever the terminal calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Up,
    Down,
    Left,
    Right,
    First,
    Last,
    PageUp,
    PageDown,
    Enter,
    Backspace,
    Esc,
    Char(char),
}

impl Key {
    /// While typing, letters are text, and only the real arrow keys move.
    fn new(event: KeyEvent, is_typing: bool) -> Option<Key> {
        let is_control = event.modifiers.contains(KeyModifiers::CONTROL);
        Some(match event.code {
            KeyCode::Up => Key::Up,
            KeyCode::Down => Key::Down,
            KeyCode::Left => Key::Left,
            KeyCode::Right => Key::Right,
            KeyCode::Enter => Key::Enter,
            KeyCode::Backspace => Key::Backspace,
            KeyCode::Esc => Key::Esc,
            KeyCode::Char(_) if event.modifiers.contains(KeyModifiers::ALT) => return None,
            KeyCode::Char(letter) if is_typing && !is_control => Key::Char(letter),
            _ if is_typing => return None,
            KeyCode::Home => Key::First,
            KeyCode::End => Key::Last,
            KeyCode::PageUp => Key::PageUp,
            KeyCode::PageDown => Key::PageDown,
            KeyCode::Char('u') if is_control => Key::PageUp,
            KeyCode::Char('d') if is_control => Key::PageDown,
            KeyCode::Char(_) if is_control => return None,
            KeyCode::Char('h') => Key::Left,
            KeyCode::Char('j') => Key::Down,
            KeyCode::Char('k') => Key::Up,
            KeyCode::Char('l') => Key::Right,
            KeyCode::Char('g') => Key::First,
            KeyCode::Char('G') => Key::Last,
            KeyCode::Char(letter) => Key::Char(letter),
            _ => return None,
        })
    }
}

impl App {
    /// Starts with the saved tickets, if there are any.
    pub fn new(repo: &str, saved: Option<Content>, look: Look) -> Self {
        let mut app = App {
            repo: repo.into(),
            tickets: Tickets::new(repo),
            look,
            flow: Flow::default(),
            web: None,
            over: None,
            status: Status::default(),
            first_load: Some((0, 0)),
            message: None,
            size: SMALLEST,
        };
        if let Some(saved) = saved {
            app.tickets.take_saved(saved.tickets, saved.closed);
            app.status.updated = saved.times.refreshed_at;
            app.first_load = None;
            app.flow.update(&app.tickets);
        }
        app
    }

    pub fn tickets(&self) -> &Tickets {
        &self.tickets
    }

    // ---------- news ----------

    pub fn news(&mut self, news: News) -> Option<Wish> {
        match news {
            News::Progress { loaded, total } => {
                if self.first_load.is_some() {
                    self.first_load = Some((loaded, total));
                }
            }
            News::Refreshing => self.status.is_refreshing = true,
            News::Open { open, times } => {
                self.tickets.also_called(&open.repo);
                self.tickets.take_open(open.tickets);
                self.first_load = None;
                return self.taken(times);
            }
            News::Refreshed {
                open,
                changed,
                times,
            } => {
                self.tickets.also_called(&open.repo);
                self.tickets.take_refresh(open.tickets, changed);
                return self.taken(times);
            }
            News::AllClosed { closed, times } => {
                let AllClosed {
                    tickets,
                    older_left_out,
                    seen,
                } = closed;
                self.tickets.take_all_closed(tickets, older_left_out, &seen);
                self.status.closed_failed = None;
                // At the very first start they can arrive before the open ones.
                if self.first_load.is_none() {
                    self.changed();
                }
                return Some(Wish::Keep(times));
            }
            News::Failed(problem) => {
                if self.first_load.is_some() || problem.loses_repository() {
                    return Some(Wish::End(problem));
                }
                self.status.is_refreshing = false;
                self.status.failed = Some(problem.short());
            }
            News::ClosedFailed(problem) => self.status.closed_failed = Some(problem.short()),
            News::One(ticket) => {
                let number = ticket.number;
                self.tickets.take_one(*ticket);
                self.changed();
                let search = match &self.over {
                    Some(Over::Search(search)) => Some(search),
                    _ => None,
                };
                if search.is_some_and(|search| search.waits_for(number)) {
                    self.over = None;
                    self.open(number);
                }
            }
            News::NoTicket(number) => self.not_there(number, format!("#{number} is not a ticket")),
            News::OneFailed(number, problem) => {
                let why = format!("#{number} could not be loaded: {}", problem.short());
                self.not_there(number, why);
            }
            News::Browsed(result) => self.message = result.err().or(self.message.take()),
        }
        None
    }

    /// The open tickets have arrived.
    fn taken(&mut self, times: Times) -> Option<Wish> {
        self.status = Status {
            updated: times.refreshed_at,
            is_refreshing: false,
            failed: None,
            closed_failed: self.status.closed_failed.take(),
        };
        self.changed();
        Some(Wish::Keep(times))
    }

    /// The tickets have changed.
    fn changed(&mut self) {
        self.flow.update(&self.tickets);
        if let Some(web) = &mut self.web {
            match web.update(&self.tickets) {
                Ok(None) => {}
                Ok(Some(gone)) => self.message = Some(gone),
                Err(gone) => {
                    self.web = None;
                    self.message = Some(gone);
                }
            }
        }
        match &mut self.over {
            Some(Over::Search(search)) => search.update(&self.tickets),
            Some(Over::Limit(list)) => list.update(&self.tickets, self.flow.limit()),
            _ => {}
        }
    }

    /// A single ticket did not arrive.
    fn not_there(&mut self, number: u64, why: String) {
        if let Some(web) = &mut self.web {
            web.fail(number);
        }
        match &mut self.over {
            Some(Over::Search(search)) if search.waits_for(number) => search.give_up(number, why),
            _ => self.message = Some(why),
        }
    }

    // ---------- keys ----------

    pub fn key(&mut self, event: KeyEvent) -> Option<Wish> {
        if event.kind == KeyEventKind::Release {
            return None;
        }
        let is_control = event.modifiers.contains(KeyModifiers::CONTROL);
        if is_control && event.code == KeyCode::Char('c') {
            return Some(Wish::Quit);
        }
        if self.is_too_small() || self.first_load.is_some() {
            return (event.code == KeyCode::Char('q')).then_some(Wish::Quit);
        }
        let is_typing = matches!(self.over, Some(Over::Search(_) | Over::Limit(_)));
        let key = Key::new(event, is_typing)?;
        self.message = None;
        if self.over.is_some() {
            return self.key_over(key);
        }
        match key {
            Key::Char('q') => return Some(Wish::Quit),
            Key::Char('r') => return Some(Wish::Refresh),
            Key::Char('?') => self.over = Some(Over::Help(Help::new(self.web.is_none()))),
            Key::Char('/') => self.over = Some(Over::Search(Search::new(&self.tickets))),
            Key::Char('o') => return self.browse(),
            Key::Char('L') if self.web.is_none() => {
                let list = LimitList::new(&self.tickets, self.flow.limit());
                self.over = Some(Over::Limit(list));
            }
            _ => return self.key_view(key),
        }
        None
    }

    fn key_view(&mut self, key: Key) -> Option<Wish> {
        if let Some(web) = &mut self.web {
            match web.key(key, &self.tickets)? {
                web::Reply::Say(text) => self.message = Some(text),
                web::Reply::Fetch(number) => return Some(Wish::Fetch(number)),
                web::Reply::ToFlow => self.web = None,
            }
        } else {
            match self.flow.key(key, &mut self.tickets)? {
                flow::Reply::Open(number) => self.open(number),
                flow::Reply::Say(text) => self.message = Some(text),
            }
        }
        None
    }

    fn key_over(&mut self, key: Key) -> Option<Wish> {
        match self.over.as_mut()? {
            Over::Help(_) if key == Key::Char('q') => return Some(Wish::Quit),
            Over::Help(help) => {
                if help.key(key) {
                    self.over = None;
                }
            }
            Over::Search(search) => match search.key(key, &self.tickets)? {
                search::Reply::Close => self.over = None,
                search::Reply::Fetch(number) => return Some(Wish::Fetch(number)),
                search::Reply::Open(number) => {
                    self.over = None;
                    self.open(number);
                }
            },
            Over::Limit(list) => match list.key(key, &self.tickets, self.flow.limit())? {
                limit::Reply::Close => self.over = None,
                limit::Reply::Limit(limit) => {
                    self.flow.set_limit(limit, &self.tickets);
                    list.update(&self.tickets, self.flow.limit());
                }
            },
        }
        None
    }

    /// Shows a ticket in the centre of the Web.
    fn open(&mut self, number: u64) {
        match &mut self.web {
            Some(web) => web.go_to(number, &self.tickets),
            None => self.web = Some(Web::new(number, &self.tickets)),
        }
    }

    fn browse(&self) -> Option<Wish> {
        let (name, address) = match &self.web {
            Some(web) => web.chosen(&self.tickets)?,
            None => {
                let ticket = self.tickets.ticket(self.flow.chosen()?)?;
                (Name::here(ticket.number), ticket.url.clone())
            }
        };
        Some(Wish::Browse(name, address))
    }

    // ---------- drawing ----------

    fn is_too_small(&self) -> bool {
        self.size.0 < SMALLEST.0 || self.size.1 < SMALLEST.1
    }

    /// `now` carries the time zone as well.
    pub fn draw(&mut self, frame: &mut Frame, now: &ZonedDateTime) {
        let area = frame.area();
        self.size = (area.width, area.height);
        if let Some(cursor) = self.draw_into(area, frame.buffer_mut(), now) {
            frame.set_cursor_position(cursor);
        }
    }

    fn draw_into(
        &mut self,
        area: Rect,
        buffer: &mut Buffer,
        now: &ZonedDateTime,
    ) -> Option<Position> {
        let look = self.look;
        if self.is_too_small() {
            let (width, height) = SMALLEST;
            let text = format!(
                "Window too small: {} x {}, needs {width} x {height}",
                area.width, area.height
            );
            let lines = look::wrap(&text, area.width.into());
            for (y, line) in (area.y..area.bottom()).zip(lines) {
                buffer.set_string(area.x, y, line, look.ink(Ink::Plain));
            }
            return None;
        }
        let bottom = area.bottom() - 1;
        let line = self.bottom_line(area.width.into(), now);
        buffer.set_line(area.x, bottom, &line, area.width);
        if let Some((loaded, total)) = self.first_load {
            let mut text = format!("Loading tickets of {}", self.repo);
            if total > loaded {
                let (loaded, total) = (look::thousands(loaded), look::thousands(total));
                text += &format!(" · {loaded} of {total}");
            }
            let text = look::shorten(&text, area.width.into());
            buffer.set_string(area.x, area.y, text, look.ink(Ink::Plain));
            return None;
        }
        let header = self.header(area.width.into());
        buffer.set_line(area.x, area.y, &header, area.width);
        // In a low window the blank line below the header goes.
        let top = if area.height < 20 { 1 } else { 2 };
        let view = Rect::new(area.x, area.y + top, area.width, bottom - area.y - top);
        match &mut self.web {
            Some(web) => web.draw(view, buffer, &self.tickets, look),
            None => self
                .flow
                .draw(view, buffer, &self.tickets, look, &self.repo),
        }
        let over = self.over.as_mut()?;
        // Keys no longer reach what is chosen in the view.
        buffer.set_style(view, Style::new().remove_modifier(CHOSEN));
        // The bottom line stays, because a failed refresh must never disappear.
        let window = Rect::new(area.x, area.y, area.width, area.height - 1);
        match over {
            Over::Search(search) => Some(search.draw(window, buffer, &self.tickets, look)),
            Over::Limit(list) => Some(list.draw(window, buffer, look)),
            Over::Help(help) => {
                help.draw(window, buffer, look);
                None
            }
        }
    }
}

/// Something that lies over the view: a box in the middle, or the whole of a small window.
struct Sheet {
    area: Rect,
    is_whole: bool,
}

impl Sheet {
    /// `window` is everything but the bottom line.
    fn new(window: Rect) -> Self {
        let is_whole = window.width < 100 || window.height + 1 < 24;
        let area = if is_whole {
            window
        } else {
            let (width, height) = (88, window.height - 4);
            Rect::new(
                window.x + (window.width - width) / 2,
                window.y + 2,
                width,
                height,
            )
        };
        Sheet { area, is_whole }
    }

    /// Clears its place and returns the part to draw into.
    fn draw(&self, buffer: &mut Buffer, look: Look, title: &str) -> Rect {
        let area = self.area;
        Clear.render(area, buffer);
        if self.is_whole {
            buffer.set_string(area.x, area.y, title, look.bold(Ink::Plain));
            return Rect::new(area.x, area.y + 1, area.width, area.height - 1);
        }
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .title(format!(" {title} "));
        let inner = block.inner(area);
        block.render(area, buffer);
        Rect::new(inner.x + 1, inner.y, inner.width - 2, inner.height)
    }
}

/// The line that is typed into. Returns where the cursor belongs.
fn draw_input(area: Rect, buffer: &mut Buffer, look: Look, name: &str, typed: &str) -> Position {
    buffer.set_string(area.x, area.y, name, look.bold(Ink::Plain));
    let x = area.x + look::width(name) as u16;
    // The end of a long text is what is being typed.
    let room = usize::from(area.right() - x - 1);
    let mut end = look::clean(typed);
    while look::width(&end) > room {
        end.remove(0);
    }
    buffer.set_string(x, area.y, &end, look.ink(Ink::Plain));
    Position::new(x + look::width(&end) as u16, area.y)
}

/// Says in the last row how many entries are hidden below.
fn draw_more(area: Rect, buffer: &mut Buffer, look: Look, hidden: usize) {
    if hidden > 0 {
        let text = look::more(hidden);
        buffer.set_string(area.x, area.bottom() - 1, text, look.ink(Ink::Quiet));
    }
}
