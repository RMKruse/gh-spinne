//! The tickets around one ticket, for the Web.

use super::links::Place;
use super::ticket::{Link, Name, Standing};
use super::{State, Tickets};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Neighbours {
    pub container: Option<Neighbour>,
    pub blockers: Side,
    /// Open blockers that GitHub counts but does not list.
    pub unreadable_blockers: usize,
    pub freed: Side,
    pub sub_tickets: Vec<Neighbour>,
    /// Sub-tickets that GitHub counts, but that are no known tickets.
    pub unseen_sub_tickets: usize,
    /// In both directions.
    pub text_links: Vec<Neighbour>,
}

/// One end of the dependencies of a ticket.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Side {
    pub shown: Vec<Neighbour>,
    /// How many links follow from others and are left out.
    pub implied: usize,
    /// How many of those shown the ticket really frees. Tickets elsewhere, in a cycle or with
    /// other open sub-tickets only wait for it.
    pub freed: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Neighbour {
    pub name: Name,
    pub title: String,
    pub url: String,
    pub state: State,
    /// How many tickets lie beyond it in the same direction.
    pub beyond: usize,
}

impl Tickets {
    /// What stands around a known ticket.
    pub fn neighbours(&self, number: u64) -> Option<Neighbours> {
        let at = self.place(number)?;
        let links = &self.links;
        let needed = self.needed_blockers(at).to_vec();
        let freed = self.needed_freed(at);
        let is_freed = |&&freed: &&Place| self.outlook.is_freed_by(at, freed, links);
        let really_freed = freed.iter().filter(is_freed).count();
        let sub_tickets = links.subs[at].iter();
        let mut sub_tickets: Vec<Neighbour> = sub_tickets
            .map(|&sub| {
                self.near(
                    sub,
                    self.all[sub].sub_tickets.total.max(links.subs[sub].len()),
                )
            })
            .collect();
        sub_tickets.sort_by_key(|sub| sub.state.is_closed());
        let mut texts = [&links.text_links[at][..], &links.text_linked_by[at]].concat();
        texts.sort_unstable();
        texts.dedup();
        let blockers = needed.iter().map(|&blocker| {
            let seen = self.needed_blockers(blocker).len() + links.far_blockers[blocker].len();
            self.near(blocker, seen + links.unreadable_blockers[blocker])
        });
        let blockers = blockers.chain(links.far_blockers[at].iter().map(far));
        let freed_ones = freed.iter().map(|&freed| {
            let beyond = self.needed_freed(freed).len() + links.far_freed[freed].len();
            self.near(freed, beyond)
        });
        let freed_ones = freed_ones.chain(links.far_freed[at].iter().map(far));
        Some(Neighbours {
            container: self.container(number),
            blockers: Side {
                shown: sorted(blockers),
                implied: links.blockers[at].len() - needed.len(),
                freed: 0,
            },
            unreadable_blockers: links.unreadable_blockers[at],
            freed: Side {
                shown: sorted(freed_ones),
                implied: links.freed[at].len() - freed.len(),
                freed: really_freed,
            },
            unseen_sub_tickets: self.all[at]
                .sub_tickets
                .total
                .saturating_sub(sub_tickets.len()),
            sub_tickets,
            text_links: sorted(texts.iter().map(|&other| self.near(other, 0))),
        })
    }

    /// The Container of a known ticket. If it has no entry of its own, its state comes from the
    /// link.
    pub fn container(&self, number: u64) -> Option<Neighbour> {
        let at = self.place(number)?;
        if let Some(container) = self.links.container[at] {
            let beyond = usize::from(self.all[container].container.is_some());
            return Some(self.near(container, beyond));
        }
        let mut container = far(self.all[at].container.as_ref()?);
        if container.state == State::Unknown && self.outlook.is_open(at) {
            // This ticket is an open sub-ticket of it.
            container.state = State::Container;
        }
        Some(container)
    }

    fn needed_blockers(&self, at: Place) -> &[Place] {
        self.outlook.needed_blockers(at, &self.links)
    }

    fn needed_freed(&self, at: Place) -> Vec<Place> {
        let freed = self.links.freed[at].iter().copied();
        freed
            .filter(|&freed| self.needed_blockers(freed).contains(&at))
            .collect()
    }

    fn near(&self, at: Place, beyond: usize) -> Neighbour {
        let ticket = &self.all[at];
        Neighbour {
            name: Name::here(ticket.number),
            title: ticket.title.clone(),
            url: ticket.url.clone(),
            state: self.outlook.states[at],
            beyond,
        }
    }
}

/// A ticket without an entry of its own. All that is known about it came with the link.
fn far(link: &Link) -> Neighbour {
    Neighbour {
        name: link.name.clone(),
        title: link.title.clone(),
        url: link.url.clone(),
        state: match link.standing {
            Standing::Open => State::Unknown,
            Standing::Closed(reason) => State::Closed(reason),
        },
        beyond: 0,
    }
}

/// What can start first, closed tickets last.
fn sorted(neighbours: impl Iterator<Item = Neighbour>) -> Vec<Neighbour> {
    let mut sorted: Vec<Neighbour> = neighbours.collect();
    sorted.sort_by_cached_key(|neighbour| {
        let turn = match neighbour.state {
            State::Ready => 0,
            State::InProgress => 1,
            State::Blocked => 2,
            State::Container => 3,
            State::Unknown => 4,
            State::Closed(_) | State::PretendedClosed => 5,
        };
        (turn, neighbour.name.clone())
    });
    sorted
}
