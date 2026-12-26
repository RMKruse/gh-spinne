//! Made-up tickets for the checks: `open(3).blocked_by(&[1, 2])`.

use super::*;
use std::collections::BTreeMap;

/// The repository all made-up tickets live in.
pub const REPO: &str = "owner/repo";

pub struct MadeUp {
    ticket: Ticket,
    blocked_by: Vec<u64>,
    sub_of: Option<u64>,
}

pub fn open(number: u64) -> MadeUp {
    MadeUp {
        ticket: Ticket {
            number,
            id: format!("I_{number}"),
            title: format!("Ticket {number}"),
            url: format!("https://github.com/{REPO}/issues/{number}"),
            text: String::new(),
            standing: Standing::Open,
            updated_at: "2026-12-01T00:00:00Z".into(),
            milestone: None,
            assignees: vec![],
            labels: vec![],
            container: None,
            sub_tickets: SubTickets::default(),
            open_blockers: 0,
            blocked_by: vec![],
            blocking: vec![],
        },
        blocked_by: vec![],
        sub_of: None,
    }
}

pub fn closed(number: u64) -> MadeUp {
    closed_as(number, Reason::Completed)
}

pub fn closed_as(number: u64, reason: Reason) -> MadeUp {
    let mut made = open(number);
    made.ticket.standing = Standing::Closed(reason);
    made
}

pub fn elsewhere(repo: &str, number: u64, standing: Standing) -> Link {
    Link {
        name: Name {
            elsewhere: Some(repo.into()),
            number,
        },
        title: format!("Ticket {number} of {repo}"),
        url: format!("https://github.com/{repo}/issues/{number}"),
        standing,
    }
}

impl MadeUp {
    pub fn title(mut self, title: &str) -> Self {
        self.ticket.title = title.into();
        self
    }
    pub fn text(mut self, text: &str) -> Self {
        self.ticket.text = text.into();
        self
    }
    pub fn updated(mut self, at: &str) -> Self {
        self.ticket.updated_at = at.into();
        self
    }
    pub fn assigned(mut self) -> Self {
        self.ticket.assignees.push("someone".into());
        self
    }
    pub fn labels(mut self, labels: &[&str]) -> Self {
        self.ticket.labels = labels.iter().map(|label| label.to_string()).collect();
        self
    }
    pub fn milestone(mut self, milestone: &str) -> Self {
        self.ticket.milestone = Some(milestone.into());
        self
    }
    pub fn blocked_by(mut self, blockers: &[u64]) -> Self {
        self.blocked_by.extend(blockers);
        self
    }
    /// A sub-ticket of this Container. The order in the list is the order on GitHub.
    pub fn sub_of(mut self, container: u64) -> Self {
        self.sub_of = Some(container);
        self
    }
    pub fn sub_of_elsewhere(mut self, container: Link) -> Self {
        self.ticket.container = Some(container);
        self
    }
    pub fn blocked_elsewhere(mut self, blocker: Link) -> Self {
        self.ticket.open_blockers += usize::from(blocker.standing.is_open());
        self.ticket.blocked_by.push(blocker);
        self
    }
    pub fn blocks_elsewhere(mut self, freed: Link) -> Self {
        self.ticket.blocking.push(freed);
        self
    }
    /// Blockers that GitHub counts but does not list.
    pub fn unreadable_blockers(mut self, count: usize) -> Self {
        self.ticket.open_blockers += count;
        self
    }
    /// Sub-tickets that GitHub counts, but that are no tickets of this repository.
    pub fn subs_elsewhere(mut self, open: usize, closed: usize) -> Self {
        self.ticket.sub_tickets.total += open + closed;
        self.ticket.sub_tickets.closed += closed;
        self
    }
}

/// Fills in both ends of every link and GitHub's counts, as GitHub would send them.
pub fn as_sent(made: Vec<MadeUp>) -> Vec<Ticket> {
    let link = |ticket: &Ticket| Link {
        name: Name::here(ticket.number),
        title: ticket.title.clone(),
        url: ticket.url.clone(),
        standing: ticket.standing,
    };
    let links: BTreeMap<u64, Link> = made
        .iter()
        .map(|made| (made.ticket.number, link(&made.ticket)))
        .collect();
    let mut tickets: BTreeMap<u64, Ticket> = made
        .iter()
        .map(|made| (made.ticket.number, made.ticket.clone()))
        .collect();
    for made in &made {
        let number = made.ticket.number;
        for blocker in &made.blocked_by {
            let blocker_link = links[blocker].clone();
            let ticket = tickets.get_mut(&number).unwrap();
            ticket.open_blockers += usize::from(blocker_link.standing.is_open());
            ticket.blocked_by.push(blocker_link);
            let blocker = tickets.get_mut(blocker).unwrap();
            blocker.blocking.push(links[&number].clone());
        }
        if let Some(container) = made.sub_of {
            tickets.get_mut(&number).unwrap().container = Some(links[&container].clone());
            let subs = &mut tickets.get_mut(&container).unwrap().sub_tickets;
            subs.total += 1;
            subs.closed += usize::from(!made.ticket.standing.is_open());
            subs.order.push(made.ticket.id.clone());
        }
    }
    tickets.into_values().collect()
}

pub fn repository(made: Vec<MadeUp>) -> Tickets {
    let mut tickets = Tickets::new(REPO);
    let (open, closed) = as_sent(made)
        .into_iter()
        .partition(|ticket| ticket.standing.is_open());
    tickets.take_open(open);
    tickets.take_all_closed(closed, false, "");
    tickets
}
