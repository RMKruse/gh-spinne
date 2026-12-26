//! The left side of the Flow: what can start now.

use super::hint::Hint;
use super::limit::Limit;
use super::links::Place;
use super::outlook::Count;
use super::ticket::Name;
use super::{State, Tickets};
use std::cmp::Reverse;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartList {
    pub groups: Vec<Group>,
    /// How many rows there are without a limit.
    pub of: usize,
    /// The Blocked tickets within the limit.
    pub blocked: usize,
    /// The cycles with at least one ticket within the limit.
    pub cycles: Vec<Hint>,
    /// How many tickets outside the limit became Ready through a pretence.
    pub new_outside: usize,
}

impl StartList {
    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.groups.iter().flat_map(|group| &group.rows)
    }

    pub fn shown(&self) -> usize {
        self.groups.iter().map(|group| group.rows.len()).sum()
    }
}

/// The rows of one Container, or of all tickets without an open one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub container: Option<Heading>,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    pub name: Name,
    pub title: String,
    pub hints: Vec<Hint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub number: u64,
    pub state: State,
    pub frees: Count,
    /// Whether it became Ready through a pretence.
    pub is_new: bool,
    pub text_link: Option<TextLink>,
    /// Whether it has a hint that is shown with the general mark.
    pub has_hint: bool,
}

/// The Text link that a row names, and how many others there are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextLink {
    pub number: u64,
    /// Whether the text names it as a blocker although GitHub does not know it.
    pub names_blocker: bool,
    pub others: usize,
}

impl Tickets {
    /// Every ticket that is Ready or In progress and within the limit.
    pub fn start_list(&self, limit: &Limit) -> StartList {
        let mut list = StartList::default();
        let mut groups: BTreeMap<Option<Name>, Vec<Place>> = BTreeMap::new();
        for (at, ticket) in self.all.iter().enumerate() {
            let is_within = limit.lets_through(ticket);
            match self.outlook.states[at] {
                State::Ready | State::InProgress => {
                    list.of += 1;
                    if is_within {
                        groups.entry(self.open_container(at)).or_default().push(at);
                    } else if self.is_new(at) {
                        list.new_outside += 1;
                    }
                }
                State::Blocked if is_within => list.blocked += 1,
                _ => {}
            }
        }
        let mut sorted: Vec<_> = groups.into_iter().collect();
        for (_, rows) in &mut sorted {
            rows.sort_by_cached_key(|&at| {
                (
                    self.outlook.states[at] != State::Ready,
                    self.outlook.rank(at, &self.links),
                )
            });
        }
        // The first row is the best one of its group.
        sorted.sort_by_key(|(container, rows)| {
            let best = rows[0];
            (
                self.outlook.states[best] != State::Ready,
                Reverse(self.outlook.frees[best].total()),
                container.is_none(),
                container
                    .as_ref()
                    .map(|name| (name.number, name.elsewhere.clone())),
            )
        });
        list.groups = sorted
            .into_iter()
            .map(|(container, rows)| Group {
                container: container.map(|name| self.heading(name, rows[0])),
                rows: rows.into_iter().map(|at| self.row(at)).collect(),
            })
            .collect();
        list.cycles = self
            .outlook
            .cycles
            .iter()
            .filter(|cycle| cycle.iter().any(|&at| limit.lets_through(&self.all[at])))
            .map(|cycle| self.name_cycle(cycle))
            .collect();
        list
    }

    fn open_container(&self, at: Place) -> Option<Name> {
        let is_open = match self.links.container[at] {
            Some(container) => self.outlook.is_open(container),
            None => self.all[at].container.as_ref()?.standing.is_open(),
        };
        let link = self.all[at].container.as_ref()?;
        is_open.then(|| link.name.clone())
    }

    fn heading(&self, name: Name, sub_ticket: Place) -> Heading {
        let (title, hints) = match self.links.container[sub_ticket] {
            Some(at) => (self.all[at].title.clone(), self.hints_at(at)),
            None => {
                let link = self.all[sub_ticket].container.as_ref();
                (
                    link.map(|link| link.title.clone()).unwrap_or_default(),
                    vec![],
                )
            }
        };
        Heading { name, title, hints }
    }

    fn row(&self, at: Place) -> Row {
        Row {
            number: self.all[at].number,
            state: self.outlook.states[at],
            frees: self.outlook.frees[at],
            is_new: self.is_new(at),
            text_link: self.text_link(at),
            has_hint: self.hints_at(at).iter().any(Hint::has_mark),
        }
    }

    fn is_new(&self, at: Place) -> bool {
        self.outlook.states[at] == State::Ready && !self.really_ready[at]
    }

    fn text_link(&self, at: Place) -> Option<TextLink> {
        let open = |&&other: &&Place| self.outlook.is_open(other);
        let all = self.links.text_links[at].iter().filter(open);
        let named = self.named_blockers(at).next();
        let first = named.or_else(|| all.clone().next().copied())?;
        Some(TextLink {
            number: self.all[first].number,
            names_blocker: named.is_some(),
            others: all.count() - 1,
        })
    }
}
