//! Labels, a milestone or both that a ticket itself must have to be listed in the Flow.

use super::ticket::Ticket;
use super::{State, Tickets};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Limit {
    pub labels: BTreeSet<String>,
    pub milestone: Option<String>,
}

impl Limit {
    pub fn is_none(&self) -> bool {
        self.labels.is_empty() && self.milestone.is_none()
    }

    pub fn lets_through(&self, ticket: &Ticket) -> bool {
        let milestone = self.milestone.as_ref();
        milestone.is_none_or(|milestone| ticket.milestone.as_ref() == Some(milestone))
            && self
                .labels
                .iter()
                .all(|label| ticket.labels.contains(label))
    }

    /// Switches a value on or off. A second milestone replaces the first.
    pub fn switch(&mut self, kind: ValueKind, name: &str) {
        match kind {
            ValueKind::Milestone if self.milestone.as_deref() == Some(name) => {
                self.milestone = None;
            }
            ValueKind::Milestone => self.milestone = Some(name.into()),
            ValueKind::Label => {
                if !self.labels.remove(name) {
                    self.labels.insert(name.into());
                }
            }
        }
    }

    /// The chosen values, the milestone last.
    pub fn values(&self) -> impl Iterator<Item = &String> {
        self.labels.iter().chain(&self.milestone)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
    Milestone,
    Label,
}

/// Something the Flow can be limited to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitValue {
    pub kind: ValueKind,
    pub name: String,
    /// How many rows it would leave within the current limit.
    pub rows: usize,
    pub is_chosen: bool,
}

impl Tickets {
    /// Every milestone and label of the open tickets, milestones first.
    pub fn limit_values(&self, limit: &Limit) -> Vec<LimitValue> {
        let open = || self.all.iter().filter(|ticket| ticket.standing.is_open());
        let mut milestones: BTreeSet<&String> =
            open().filter_map(|t| t.milestone.as_ref()).collect();
        milestones.extend(&limit.milestone);
        let mut labels: BTreeSet<&String> = open().flat_map(|ticket| &ticket.labels).collect();
        labels.extend(&limit.labels);
        let rows: Vec<&Ticket> = (0..self.all.len())
            .filter(|&at| matches!(self.outlook.states[at], State::Ready | State::InProgress))
            .map(|at| &self.all[at])
            .collect();
        let value = |kind: ValueKind, name: &String, is_chosen: bool| {
            let mut within = limit.clone();
            if !is_chosen {
                within.switch(kind, name);
            }
            LimitValue {
                kind,
                name: name.clone(),
                rows: rows
                    .iter()
                    .filter(|&&ticket| within.lets_through(ticket))
                    .count(),
                is_chosen,
            }
        };
        let milestones = milestones.into_iter().map(|name| {
            value(
                ValueKind::Milestone,
                name,
                limit.milestone.as_ref() == Some(name),
            )
        });
        let labels = labels
            .into_iter()
            .map(|name| value(ValueKind::Label, name, limit.labels.contains(name)));
        milestones.chain(labels).collect()
    }
}
