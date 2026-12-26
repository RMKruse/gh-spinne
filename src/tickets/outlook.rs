//! What follows from the links once some tickets are pretended closed: states, cycles, steps and
//! what each ticket frees.

use super::State;
use super::graph;
use super::links::{Links, Place};
use super::ticket::{Standing, Ticket};
use std::cell::OnceCell;
use std::cmp::Reverse;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Outlook {
    pub states: Vec<State>,
    /// The open tickets in front of a ticket: its blockers and its sub-tickets.
    waits: Vec<Vec<Place>>,
    leads_to: Vec<Vec<Place>>,
    /// Whether a blocker in front of a ticket is open, known or not. Its sub-tickets do not block.
    pub has_open_blocker: Vec<bool>,
    /// Whether something unreadable, unloaded or elsewhere stands in front of a ticket as well.
    waits_unseen: Vec<bool>,
    open_subs: Vec<usize>,
    pub cycles: Vec<Vec<Place>>,
    in_cycle: Vec<bool>,
    /// In a cycle or behind one, so that it never counts.
    behind_cycle: Vec<bool>,
    step: Vec<usize>,
    pub frees: Vec<Count>,
    needed: Vec<OnceCell<Vec<Place>>>,
}

/// How many tickets one frees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub at_once: usize,
    pub later: usize,
}

impl Count {
    pub fn total(self) -> usize {
        self.at_once + self.later
    }
}

impl Outlook {
    pub fn new(tickets: &[Ticket], links: &Links, pretended: &BTreeSet<Place>) -> Self {
        let count = tickets.len();
        let is_open = |at: Place| tickets[at].standing.is_open() && !pretended.contains(&at);
        let mut outlook = Outlook {
            waits: vec![vec![]; count],
            leads_to: vec![vec![]; count],
            has_open_blocker: vec![false; count],
            waits_unseen: vec![false; count],
            open_subs: vec![0; count],
            in_cycle: vec![false; count],
            behind_cycle: vec![false; count],
            step: vec![0; count],
            needed: vec![OnceCell::new(); count],
            ..Outlook::default()
        };
        for at in 0..count {
            let state = outlook.look_at(at, tickets, links, &is_open);
            outlook.states.push(state);
        }
        outlook.cycles = graph::rings(count, |at| outlook.waits[at].clone());
        for &at in outlook.cycles.iter().flatten() {
            outlook.in_cycle[at] = true;
        }
        outlook.find_behind_cycles();
        outlook.count_steps();
        let mut seen = vec![usize::MAX; count];
        outlook.frees = (0..count)
            .map(|at| {
                let mut frees = Count::default();
                outlook.walk_freed(at, links, &mut seen, |_, at_once| {
                    if at_once {
                        frees.at_once += 1;
                    } else {
                        frees.later += 1;
                    }
                });
                frees
            })
            .collect();
        outlook
    }

    fn look_at(
        &mut self,
        at: Place,
        tickets: &[Ticket],
        links: &Links,
        is_open: &impl Fn(Place) -> bool,
    ) -> State {
        let ticket = &tickets[at];
        if let Standing::Closed(reason) = ticket.standing {
            return State::Closed(reason);
        }
        if !is_open(at) {
            return State::PretendedClosed;
        }
        let open_subs = links.subs[at].iter().filter(|&&sub| is_open(sub));
        self.open_subs[at] = open_subs.count() + links.unseen_open_subs[at];
        let unseen_blocker = links.unreadable_blockers[at] > 0
            || links.far_blockers[at].iter().any(|b| b.standing.is_open());
        self.has_open_blocker[at] =
            unseen_blocker || links.blockers[at].iter().any(|&b| is_open(b));
        self.waits_unseen[at] = unseen_blocker || links.unseen_open_subs[at] > 0;
        self.waits[at] = links
            .waits(at)
            .into_iter()
            .filter(|&w| is_open(w))
            .collect();
        for &front in &self.waits[at] {
            self.leads_to[front].push(at);
        }
        if self.open_subs[at] > 0 {
            State::Container
        } else if !ticket.assignees.is_empty() {
            State::InProgress
        } else if self.has_open_blocker[at] {
            State::Blocked
        } else {
            State::Ready
        }
    }

    fn find_behind_cycles(&mut self) {
        let mut next: Vec<Place> = self.cycles.iter().flatten().copied().collect();
        while let Some(at) = next.pop() {
            if !std::mem::replace(&mut self.behind_cycle[at], true) {
                next.extend(&self.leads_to[at]);
            }
        }
    }

    /// The longest chain in front of each ticket. Tickets in a cycle or behind one have none.
    fn count_steps(&mut self) {
        let mut missing: Vec<usize> = self.waits.iter().map(Vec::len).collect();
        let mut next: Vec<Place> = (0..missing.len()).filter(|&at| missing[at] == 0).collect();
        while let Some(at) = next.pop() {
            self.step[at] = self.step[at].max(usize::from(self.waits_unseen[at]));
            for &behind in &self.leads_to[at] {
                self.step[behind] = self.step[behind].max(self.step[at] + 1);
                missing[behind] -= 1;
                if missing[behind] == 0 {
                    next.push(behind);
                }
            }
        }
    }

    /// Calls `found` with every ticket that closing `from` frees, and whether at once.
    /// `seen` remembers for whom a ticket was last passed, so that it can be used again.
    fn walk_freed(
        &self,
        from: Place,
        links: &Links,
        seen: &mut [usize],
        mut found: impl FnMut(Place, bool),
    ) {
        if !self.is_open(from) {
            return;
        }
        seen[from] = from;
        let mut next = vec![from];
        while let Some(at) = next.pop() {
            for &behind in &self.leads_to[at] {
                if self.behind_cycle[behind] || seen[behind] == from {
                    continue;
                }
                seen[behind] = from;
                next.push(behind);
                if self.has_no_other_sub(behind, from, links) {
                    let at_once = self.waits[behind] == [from] && !self.waits_unseen[behind];
                    found(behind, at_once);
                }
            }
        }
    }

    /// What closing a ticket frees at once, and later by step.
    pub fn freed_by(&self, from: Place, links: &Links) -> (Vec<Place>, Vec<Place>) {
        let (mut at_once, mut later) = (vec![], vec![]);
        let mut seen = vec![usize::MAX; self.states.len()];
        self.walk_freed(from, links, &mut seen, |at, is_at_once| {
            if is_at_once {
                at_once.push(at);
            } else {
                later.push(at);
            }
        });
        at_once.sort_by_key(|&at| self.rank(at, links));
        later.sort_by_key(|&at| (self.step[at], self.rank(at, links)));
        (at_once, later)
    }

    /// Whether closing one ticket frees another that waits for it directly.
    pub fn is_freed_by(&self, from: Place, waiting: Place, links: &Links) -> bool {
        self.leads_to[from].contains(&waiting)
            && !self.behind_cycle[waiting]
            && self.has_no_other_sub(waiting, from, links)
    }

    /// Whether a ticket has no open sub-ticket besides this one.
    fn has_no_other_sub(&self, at: Place, besides: Place, links: &Links) -> bool {
        self.open_subs[at] == usize::from(links.container[besides] == Some(at))
    }

    /// The order of tickets: the one that frees the most first, then as on GitHub, then the
    /// lowest number. A place in the list stands for the number, because the list is sorted.
    pub fn rank(&self, at: Place, links: &Links) -> impl Ord + use<> {
        let container = links.container[at].filter(|&container| self.is_open(container));
        (
            Reverse(self.frees[at].total()),
            container.unwrap_or(usize::MAX),
            container.map_or(0, |_| links.position[at]),
            at,
        )
    }

    pub fn is_open(&self, at: Place) -> bool {
        !matches!(self.states[at], State::Closed(_) | State::PretendedClosed)
    }

    /// The blockers of a ticket without those that follow from others.
    pub fn needed_blockers(&self, at: Place, links: &Links) -> &[Place] {
        self.needed[at].get_or_init(|| self.find_needed(at, links))
    }

    fn find_needed(&self, at: Place, links: &Links) -> Vec<Place> {
        let blockers = &links.blockers[at];
        if blockers.is_empty() {
            return vec![];
        }
        // One of several sub-tickets does not free its Container, so no way through it counts.
        let frees_it =
            |front: &Place, count: usize| links.container[*front] != Some(at) || count == 1;
        // Between open tickets only a way through open tickets counts, because a closed one
        // would hide a real blocker.
        let through_open = if self.is_open(at) {
            let open_subs = self.open_subs[at];
            let fronts = self.waits[at].iter().copied();
            ancestors(
                fronts.filter(|front| frees_it(front, open_subs)).collect(),
                |other| self.waits[other].clone(),
                |other| self.in_cycle[other],
            )
        } else {
            BTreeSet::new()
        };
        let subs = links.subs[at].len();
        let through_any = ancestors(
            links
                .waits(at)
                .into_iter()
                .filter(|front| frees_it(front, subs))
                .collect(),
            |other| links.waits(other),
            |other| links.in_ring[other],
        );
        blockers
            .iter()
            .copied()
            .filter(|&blocker| {
                if self.is_open(at) && self.is_open(blocker) {
                    !through_open.contains(&blocker)
                } else {
                    !through_any.contains(&blocker)
                }
            })
            .collect()
    }
}

/// Everything in front of the first tickets in `next`, reached without passing through a ring. Inside a
/// ring every link would follow from the others, and all of them would vanish.
fn ancestors(
    mut next: Vec<Place>,
    waits: impl Fn(Place) -> Vec<Place>,
    in_ring: impl Fn(Place) -> bool,
) -> BTreeSet<Place> {
    let mut found = BTreeSet::new();
    let mut passed = BTreeSet::new();
    while let Some(at) = next.pop() {
        if in_ring(at) || !passed.insert(at) {
            continue;
        }
        for front in waits(at) {
            found.insert(front);
            next.push(front);
        }
    }
    found
}
