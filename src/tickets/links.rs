//! The links between the known tickets, as GitHub has them. Pretending changes nothing here.
//!
//! Tickets are named by their place in the sorted list, because everything is counted over
//! all of them at once.

use super::graph;
use super::text;
use super::ticket::{Link, Ticket};
use std::collections::{BTreeSet, HashMap};

/// The place of a ticket in the sorted list.
pub type Place = usize;

#[derive(Default)]
pub struct Links {
    pub blockers: Vec<Vec<Place>>,
    pub freed: Vec<Vec<Place>>,
    /// Ends of dependencies without an entry of their own: tickets of other repositories, and
    /// closed ones that are not loaded.
    pub far_blockers: Vec<Vec<Link>>,
    pub far_freed: Vec<Vec<Link>>,
    pub container: Vec<Option<Place>>,
    /// In the order they have on GitHub.
    pub subs: Vec<Vec<Place>>,
    /// Where a ticket stands among the sub-tickets of its Container.
    pub position: Vec<usize>,
    /// Open blockers that GitHub counts but does not list.
    pub unreadable_blockers: Vec<usize>,
    /// Open sub-tickets that GitHub counts, but that are no known tickets.
    pub unseen_open_subs: Vec<usize>,
    /// Text links from a ticket's own text.
    pub text_links: Vec<Vec<Place>>,
    pub text_linked_by: Vec<Vec<Place>>,
    /// Those that name a blocker.
    pub named_blockers: Vec<Vec<Place>>,
    /// Whether a ticket is in a ring, closed tickets included.
    pub in_ring: Vec<bool>,
}

pub fn place(tickets: &[Ticket], number: u64) -> Option<Place> {
    tickets
        .binary_search_by_key(&number, |ticket| ticket.number)
        .ok()
}

impl Links {
    /// `tickets` are sorted by number, `repos` are the names this repository goes by.
    pub fn new(tickets: &[Ticket], repos: &[String]) -> Self {
        let count = tickets.len();
        let mut links = Links {
            blockers: vec![vec![]; count],
            freed: vec![vec![]; count],
            far_blockers: vec![vec![]; count],
            far_freed: vec![vec![]; count],
            container: vec![None; count],
            subs: vec![vec![]; count],
            position: vec![usize::MAX; count],
            text_links: vec![vec![]; count],
            text_linked_by: vec![vec![]; count],
            named_blockers: vec![vec![]; count],
            ..Links::default()
        };
        links.add_dependencies(tickets);
        links.add_containers(tickets);
        links.unreadable_blockers = tickets
            .iter()
            .map(|ticket| {
                let listed = ticket.blocked_by.iter().filter(|b| b.standing.is_open());
                ticket.open_blockers.saturating_sub(listed.count())
            })
            .collect();
        links.unseen_open_subs = (0..count)
            .map(|at| links.count_unseen_open_subs(tickets, at))
            .collect();
        links.add_text_links(tickets, repos);
        links.in_ring = vec![false; count];
        for ring in graph::rings(count, |at| links.waits(at)) {
            for at in ring {
                links.in_ring[at] = true;
            }
        }
        links
    }

    /// Everything a ticket ever waited for: its blockers and its sub-tickets.
    pub fn waits(&self, at: Place) -> Vec<Place> {
        let mut waits = self.blockers[at].clone();
        waits.extend(&self.subs[at]);
        waits.sort_unstable();
        waits.dedup();
        waits
    }

    fn add_dependencies(&mut self, tickets: &[Ticket]) {
        let find = |link: &Link| match link.name.elsewhere {
            None => place(tickets, link.name.number),
            Some(_) => None,
        };
        let mut pairs: BTreeSet<(Place, Place)> = BTreeSet::new();
        for (at, ticket) in tickets.iter().enumerate() {
            let is_open = ticket.standing.is_open();
            for link in &ticket.blocked_by {
                match find(link) {
                    // Where only the blocker is open, its own list counts, because this one
                    // may be older.
                    Some(blocker) if !is_open && tickets[blocker].standing.is_open() => {}
                    Some(blocker) => {
                        pairs.insert((blocker, at));
                    }
                    None => self.far_blockers[at].push(link.clone()),
                }
            }
            for link in &ticket.blocking {
                match find(link) {
                    Some(freed) if tickets[freed].standing.is_open() => {}
                    Some(freed) => {
                        pairs.insert((at, freed));
                    }
                    None => self.far_freed[at].push(link.clone()),
                }
            }
        }
        for (blocker, freed) in pairs {
            self.blockers[freed].push(blocker);
            self.freed[blocker].push(freed);
        }
    }

    fn add_containers(&mut self, tickets: &[Ticket]) {
        for (at, ticket) in tickets.iter().enumerate() {
            let Some(link) = &ticket.container else {
                continue;
            };
            if link.name.elsewhere.is_some() {
                continue;
            }
            if let Some(container) = place(tickets, link.name.number) {
                self.container[at] = Some(container);
                self.subs[container].push(at);
            }
        }
        for (container, subs) in self.subs.iter_mut().enumerate() {
            let order: HashMap<&str, usize> = tickets[container]
                .sub_tickets
                .order
                .iter()
                .enumerate()
                .map(|(position, id)| (id.as_str(), position))
                .collect();
            for &sub in subs.iter() {
                if let Some(&position) = order.get(tickets[sub].id.as_str()) {
                    self.position[sub] = position;
                }
            }
            subs.sort_by_key(|&sub| (self.position[sub], sub));
        }
    }

    fn count_unseen_open_subs(&self, tickets: &[Ticket], at: Place) -> usize {
        let summary = &tickets[at].sub_tickets;
        let known = &self.subs[at];
        let known_open = known
            .iter()
            .filter(|&&sub| tickets[sub].standing.is_open())
            .count();
        let open = summary.total.saturating_sub(summary.closed);
        let unseen = summary.total.saturating_sub(known.len());
        open.saturating_sub(known_open).min(unseen)
    }

    fn add_text_links(&mut self, tickets: &[Ticket], repos: &[String]) {
        for (at, ticket) in tickets.iter().enumerate() {
            let found = text::links(&ticket.text, repos);
            let known = |numbers: &BTreeSet<u64>| -> Vec<Place> {
                numbers
                    .iter()
                    .filter_map(|&number| place(tickets, number))
                    .filter(|&other| other != at && !self.are_linked(at, other))
                    .collect()
            };
            let text_links = known(&found.all);
            let named = known(&found.blockers);
            self.text_links[at] = text_links;
            self.named_blockers[at] = named;
        }
        for at in 0..tickets.len() {
            for other in self.text_links[at].clone() {
                self.text_linked_by[other].push(at);
            }
        }
    }

    /// Whether GitHub itself links the two, in any direction.
    fn are_linked(&self, one: Place, other: Place) -> bool {
        self.container[one] == Some(other)
            || self.container[other] == Some(one)
            || self.blockers[one].contains(&other)
            || self.blockers[other].contains(&one)
    }
}
