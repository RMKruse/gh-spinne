//! Remarks on tickets whose links or state contradict each other.

use super::links::Place;
use super::ticket::{Name, Reason, Standing};
use super::{State, Tickets};
use std::fmt;

/// A remark on a ticket. It never changes the ticket's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    /// This many, and all of them are closed.
    AllSubTicketsClosed(usize),
    OnlyTextNamesBlocker(u64),
    UnreadableBlockers(usize),
    WaitsFor(Vec<Name>),
    BlockerClosedAs(Name, Reason),
    Cycle(Vec<u64>),
    /// A ring of exactly a Container and one of its sub-tickets.
    CycleWithContainer {
        sub_ticket: u64,
        container: u64,
    },
}

impl Hint {
    /// Whether the row shows it with the general mark. The others have a mark of their own, or
    /// none.
    pub fn has_mark(&self) -> bool {
        !matches!(
            self,
            Hint::OnlyTextNamesBlocker(_) | Hint::BlockerClosedAs(..)
        )
    }
}

impl fmt::Display for Hint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Hint::AllSubTicketsClosed(1) => write!(f, "its only sub-ticket is closed"),
            Hint::AllSubTicketsClosed(count) => write!(f, "all {count} sub-tickets closed"),
            Hint::OnlyTextNamesBlocker(number) => {
                write!(f, "the text names #{number} as a blocker, GitHub does not")
            }
            Hint::UnreadableBlockers(1) => write!(f, "1 blocker you cannot see"),
            Hint::UnreadableBlockers(count) => write!(f, "{count} blockers you cannot see"),
            Hint::WaitsFor(names) => {
                write!(f, "waits for")?;
                names.iter().try_for_each(|name| write!(f, " {name}"))
            }
            Hint::BlockerClosedAs(name, Reason::Duplicate) => {
                write!(f, "{name} was closed as a duplicate")
            }
            Hint::BlockerClosedAs(name, _) => write!(f, "{name} was closed as not planned"),
            Hint::Cycle(numbers) => {
                write!(f, "Cycle:")?;
                numbers
                    .iter()
                    .try_for_each(|number| write!(f, " #{number}"))?;
                write!(f, " wait for each other")
            }
            Hint::CycleWithContainer {
                sub_ticket,
                container,
            } => {
                write!(
                    f,
                    "Cycle: #{sub_ticket} waits for #{container}, its own Container"
                )
            }
        }
    }
}

impl Tickets {
    /// What is contradictory about a ticket. A closed one has no hints.
    pub fn hints(&self, number: u64) -> Vec<Hint> {
        match self.place(number) {
            Some(at) if self.outlook.is_open(at) => self.hints_at(at),
            _ => vec![],
        }
    }

    pub(super) fn hints_at(&self, at: Place) -> Vec<Hint> {
        let ticket = &self.all[at];
        let state = self.outlook.states[at];
        let mut hints = vec![];
        if ticket.sub_tickets.total > 0 && state != State::Container {
            hints.push(Hint::AllSubTicketsClosed(ticket.sub_tickets.total));
        }
        hints.extend(
            self.named_blockers(at)
                .map(|blocker| Hint::OnlyTextNamesBlocker(self.all[blocker].number)),
        );
        let waits = self.waits_for(ticket.number);
        if waits.unreadable > 0 {
            hints.push(Hint::UnreadableBlockers(waits.unreadable));
        }
        let contradicts = match state {
            State::InProgress => true,
            State::Container => self.links.subs[at]
                .iter()
                .any(|&sub| self.outlook.is_open(sub) && !self.outlook.has_open_blocker[sub]),
            _ => false,
        };
        if contradicts && !waits.on.is_empty() {
            hints.push(Hint::WaitsFor(waits.on));
        }
        let here = self.links.blockers[at]
            .iter()
            .map(|&blocker| &self.all[blocker]);
        let here = here.map(|ticket| (Name::here(ticket.number), ticket.standing));
        let far = self.links.far_blockers[at].iter();
        for (name, standing) in here.chain(far.map(|link| (link.name.clone(), link.standing))) {
            if let Standing::Closed(reason) = standing
                && reason != Reason::Completed
            {
                hints.push(Hint::BlockerClosedAs(name, reason));
            }
        }
        let cycles = self.outlook.cycles.iter();
        hints.extend(
            cycles
                .filter(|cycle| cycle.contains(&at))
                .map(|cycle| self.name_cycle(cycle)),
        );
        hints
    }

    pub(super) fn name_cycle(&self, cycle: &[Place]) -> Hint {
        if let &[one, other] = cycle {
            for (sub, container) in [(one, other), (other, one)] {
                if self.links.container[sub] == Some(container) {
                    return Hint::CycleWithContainer {
                        sub_ticket: self.all[sub].number,
                        container: self.all[container].number,
                    };
                }
            }
        }
        Hint::Cycle(self.numbers(cycle))
    }

    /// The open tickets that the text names as blockers although GitHub does not know them.
    pub(super) fn named_blockers(&self, at: Place) -> impl Iterator<Item = Place> {
        let named = self.links.named_blockers[at].iter().copied();
        named.filter(|&blocker| self.outlook.is_open(blocker))
    }
}
