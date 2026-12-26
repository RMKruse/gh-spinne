//! Works out everything that follows from the tickets, without a network, a terminal or a clock.

mod graph;
mod hint;
mod limit;
mod links;
mod neighbours;
mod outlook;
mod start_list;
mod text;
mod ticket;

#[cfg(test)]
mod alone;
#[cfg(test)]
pub mod made_up;
#[cfg(test)]
mod tests;

pub use hint::Hint;
pub use limit::{Limit, LimitValue, ValueKind};
use links::{Links, Place, place};
pub use neighbours::{Neighbour, Neighbours};
use outlook::Outlook;
use serde::{Deserialize, Serialize};
pub use start_list::{Row, StartList, TextLink};
use std::collections::{BTreeMap, BTreeSet};
pub use ticket::{Link, Name, Reason, Standing, SubTickets, Ticket};

/// All known tickets of one repository, and which of them are pretended closed.
pub struct Tickets {
    /// The names this repository goes by, because an old one still leads to it.
    repos: Vec<String>,
    /// Sorted by number.
    all: Vec<Ticket>,
    closed: ClosedTickets,
    /// In the order they were pretended.
    pretended: Vec<u64>,
    links: Links,
    outlook: Outlook,
    /// Which tickets are Ready without any pretence.
    really_ready: Vec<bool>,
}

/// Which of the closed tickets are known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClosedTickets {
    StillLoading,
    All,
    /// Only the most recently changed ones, because there are too many.
    OlderLeftOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Ready,
    InProgress,
    Blocked,
    Container,
    Closed(Reason),
    PretendedClosed,
    /// Open, but in another repository or not loaded, so that no more is known.
    Unknown,
}

impl State {
    /// Whether the ticket counts as closed in the display.
    pub fn is_closed(self) -> bool {
        matches!(self, State::Closed(_) | State::PretendedClosed)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub ready: usize,
    pub in_progress: usize,
    pub blocked: usize,
}

/// What closing a ticket frees, each list in the order of the Flow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frees {
    pub at_once: Vec<u64>,
    pub later: Vec<u64>,
}

/// The open blockers of a ticket.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Waits {
    pub on: Vec<Name>,
    pub unreadable: usize,
}

impl Tickets {
    pub fn new(repo: &str) -> Self {
        Tickets {
            repos: vec![repo.into()],
            all: vec![],
            closed: ClosedTickets::StillLoading,
            pretended: vec![],
            links: Links::default(),
            outlook: Outlook::default(),
            really_ready: vec![],
        }
    }

    // ---------- taking in ----------

    /// The tickets of an earlier start.
    pub fn take_saved(&mut self, all: Vec<Ticket>, closed: ClosedTickets) {
        self.closed = closed;
        self.put_together(all.into_iter().map(|t| (t.number, t)).collect());
    }

    /// The repository has another name as well, because it was renamed.
    pub fn also_called(&mut self, repo: &str) {
        if !self
            .repos
            .iter()
            .any(|known| known.eq_ignore_ascii_case(repo))
        {
            self.repos.push(repo.into());
        }
    }

    /// All open tickets, at the very first start.
    pub fn take_open(&mut self, open: Vec<Ticket>) {
        self.take_refresh(open, vec![]);
    }

    /// All open tickets again, and the closed ones that changed. A ticket that was open and is in
    /// neither is gone.
    pub fn take_refresh(&mut self, open: Vec<Ticket>, changed: Vec<Ticket>) {
        let mut all = self.take_apart();
        all.retain(|_, ticket| !ticket.standing.is_open());
        for ticket in open.into_iter().chain(changed) {
            keep_newer(&mut all, ticket);
        }
        self.put_together(all);
    }

    /// All closed tickets, or the most recently changed ones if older ones were left out. `seen`
    /// is the time up to which they are complete: a closed ticket that is missing although it did
    /// not change since then is gone.
    pub fn take_all_closed(&mut self, closed: Vec<Ticket>, older_left_out: bool, seen: &str) {
        let oldest = if older_left_out {
            closed.iter().map(|ticket| ticket.updated_at.as_str()).min()
        } else {
            None
        };
        let covers = |at: &str| at <= seen && oldest.is_none_or(|oldest| at >= oldest);
        let loaded: BTreeSet<u64> = closed.iter().map(|ticket| ticket.number).collect();
        let mut all = self.take_apart();
        all.retain(|number, ticket| {
            ticket.standing.is_open() || loaded.contains(number) || !covers(&ticket.updated_at)
        });
        for ticket in closed {
            keep_newer(&mut all, ticket);
        }
        self.closed = if older_left_out {
            ClosedTickets::OlderLeftOut
        } else {
            ClosedTickets::All
        };
        self.put_together(all);
    }

    /// A single ticket that was fetched on its own.
    pub fn take_one(&mut self, ticket: Ticket) {
        let mut all = self.take_apart();
        keep_newer(&mut all, ticket);
        self.put_together(all);
    }

    fn take_apart(&mut self) -> BTreeMap<u64, Ticket> {
        std::mem::take(&mut self.all)
            .into_iter()
            .map(|ticket| (ticket.number, ticket))
            .collect()
    }

    fn put_together(&mut self, all: BTreeMap<u64, Ticket>) {
        self.all = all.into_values().collect();
        self.links = Links::new(&self.all, &self.repos);
        // If a ticket has really been closed meanwhile, its pretence ends quietly.
        let all = &self.all;
        self.pretended
            .retain(|&number| place(all, number).is_some_and(|at| all[at].standing.is_open()));
        let really = Outlook::new(&self.all, &self.links, &BTreeSet::new());
        self.really_ready = really.states.iter().map(|&s| s == State::Ready).collect();
        self.outlook = really;
        if !self.pretended.is_empty() {
            self.look_ahead();
        }
    }

    fn look_ahead(&mut self) {
        let pretended = self
            .pretended
            .iter()
            .filter_map(|&number| self.place(number))
            .collect();
        self.outlook = Outlook::new(&self.all, &self.links, &pretended);
    }

    // ---------- pretending ----------

    /// Treats an open ticket as closed from now on, in the display only.
    pub fn pretend(&mut self, number: u64) {
        if self
            .place(number)
            .is_some_and(|at| self.outlook.is_open(at))
        {
            self.pretended.push(number);
            self.look_ahead();
        }
    }

    /// Takes back the last pretence and names its ticket.
    pub fn undo(&mut self) -> Option<u64> {
        let number = self.pretended.pop()?;
        self.look_ahead();
        Some(number)
    }

    pub fn pretended(&self) -> &[u64] {
        &self.pretended
    }

    // ---------- answers ----------

    pub fn all(&self) -> &[Ticket] {
        &self.all
    }

    pub fn closed(&self) -> ClosedTickets {
        self.closed
    }

    pub fn ticket(&self, number: u64) -> Option<&Ticket> {
        self.place(number).map(|at| &self.all[at])
    }

    /// The state of a known ticket.
    pub fn state(&self, number: u64) -> State {
        let at = self.place(number).expect("a known ticket");
        self.outlook.states[at]
    }

    /// The numbers for the header. They always count the whole repository.
    pub fn counts(&self) -> Counts {
        let count = |state| self.outlook.states.iter().filter(|&&s| s == state).count();
        Counts {
            ready: count(State::Ready),
            in_progress: count(State::InProgress),
            blocked: count(State::Blocked),
        }
    }

    /// How many of the loaded tickets are closed. A pretended one is not.
    pub fn closed_count(&self) -> usize {
        let is_closed = |ticket: &&Ticket| !ticket.standing.is_open();
        self.all.iter().filter(is_closed).count()
    }

    pub fn frees(&self, number: u64) -> Frees {
        let Some(at) = self.place(number) else {
            return Frees::default();
        };
        let (at_once, later) = self.outlook.freed_by(at, &self.links);
        Frees {
            at_once: self.numbers(&at_once),
            later: self.numbers(&later),
        }
    }

    /// The open blockers of a ticket, without those that follow from others.
    pub fn waits_for(&self, number: u64) -> Waits {
        let Some(at) = self.place(number).filter(|&at| self.outlook.is_open(at)) else {
            return Waits::default();
        };
        let needed = self.outlook.needed_blockers(at, &self.links);
        let here = needed
            .iter()
            .filter(|&&blocker| self.outlook.is_open(blocker));
        let mut on: Vec<Name> = here.map(|&b| Name::here(self.all[b].number)).collect();
        let far = &self.links.far_blockers[at];
        on.extend(
            far.iter()
                .filter(|link| link.standing.is_open())
                .map(|link| link.name.clone()),
        );
        Waits {
            on,
            unreadable: self.links.unreadable_blockers[at],
        }
    }

    /// The tickets that contain every typed word in their number or title: the exact number
    /// first, then open tickets, then closed ones.
    pub fn search(&self, typed: &str) -> Vec<u64> {
        let words: Vec<String> = typed
            .split_whitespace()
            .map(|word| word.trim_start_matches('#').to_lowercase())
            .filter(|word| !word.is_empty())
            .collect();
        let mut found: Vec<&Ticket> = self
            .all
            .iter()
            .filter(|ticket| {
                let (number, title) = (ticket.number.to_string(), ticket.title.to_lowercase());
                let occurs = |word: &String| number.contains(word) || title.contains(word);
                words.iter().all(occurs)
            })
            .collect();
        found.sort_by_key(|ticket| {
            let is_exact = words.contains(&ticket.number.to_string());
            (!is_exact, !ticket.standing.is_open(), ticket.number)
        });
        found.iter().map(|ticket| ticket.number).collect()
    }

    // ---------- helpers ----------

    fn place(&self, number: u64) -> Option<Place> {
        place(&self.all, number)
    }

    fn numbers(&self, places: &[Place]) -> Vec<u64> {
        places.iter().map(|&at| self.all[at].number).collect()
    }
}

/// If a ticket arrives twice, the newer one counts.
fn keep_newer(all: &mut BTreeMap<u64, Ticket>, ticket: Ticket) {
    match all.get(&ticket.number) {
        Some(known) if known.updated_at > ticket.updated_at => {}
        _ => {
            all.insert(ticket.number, ticket);
        }
    }
}
