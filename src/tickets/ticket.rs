//! What GitHub said about a ticket, and nothing that was worked out from it.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub number: u64,
    pub id: String,
    pub title: String,
    pub url: String,
    /// The ticket's own text, as it was written.
    pub text: String,
    pub standing: Standing,
    /// GitHub's time in its own form, which sorts correctly as text.
    pub updated_at: String,
    pub milestone: Option<String>,
    pub assignees: Vec<String>,
    pub labels: Vec<String>,
    pub container: Option<Link>,
    pub sub_tickets: SubTickets,
    /// How many open blockers GitHub counts, also those missing from `blocked_by`.
    pub open_blockers: usize,
    pub blocked_by: Vec<Link>,
    pub blocking: Vec<Link>,
}

/// GitHub's summary of the sub-tickets, also those elsewhere or unreadable.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubTickets {
    pub total: usize,
    pub closed: usize,
    /// The ids in the order they have on GitHub.
    pub order: Vec<String>,
}

/// The other end of a link, with what the link itself carries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub name: Name,
    pub title: String,
    pub url: String,
    pub standing: Standing,
}

/// Whether GitHub has a ticket open or closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Standing {
    Open,
    Closed(Reason),
}

impl Standing {
    pub fn is_open(self) -> bool {
        self == Standing::Open
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Reason {
    Completed,
    NotPlanned,
    Duplicate,
}

/// How a ticket is called: `#12` here, `owner/repo#12` elsewhere.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Name {
    /// The other repository, or nothing for this one.
    pub elsewhere: Option<String>,
    pub number: u64,
}

impl Name {
    pub fn here(number: u64) -> Self {
        Name {
            elsewhere: None,
            number,
        }
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.elsewhere {
            Some(repo) => write!(f, "{repo}#{}", self.number),
            None => write!(f, "#{}", self.number),
        }
    }
}
