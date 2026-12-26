//! PROTOTYPE. All tickets of the snapshot, open and closed, and their links.
use std::collections::{BTreeMap, BTreeSet};

pub const REPOS: [(&str, &str); 4] = [
    ("vennabers", include_str!("../data/vennabers.json")),
    ("mltpy", include_str!("../data/mltpy.json")),
    ("GraphNAMLSS", include_str!("../data/GraphNAMLSS.json")),
    ("gh-spinne", include_str!("../data/gh-spinne.json")),
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum State { Ready, Progress, Blocked, Container, Closed, Dropped }
impl State {
    pub fn mark(self) -> char { match self { State::Ready => '●', State::Progress => '◐', State::Blocked => '○', State::Container => '▣', State::Closed => '✓', State::Dropped => '✗' } }
    pub fn word(self) -> &'static str { match self { State::Ready => "Ready", State::Progress => "In progress", State::Blocked => "Blocked", State::Container => "Container", State::Closed => "Closed", State::Dropped => "Closed, not planned" } }
    pub fn open(self) -> bool { self < State::Closed }
}

pub struct Ticket { pub title: String, pub body: String, pub labels: Vec<String>, pub milestone: Option<String>, pub assignees: Vec<String>, pub parent: Option<u32>, pub subs: (u64, u64), pub state: State }

pub struct Model {
    pub tickets: BTreeMap<u32, Ticket>,
    /// (blocker, freed), closed tickets included
    pub all: Vec<(u32, u32)>,
    /// `all` without links that follow from others
    pub needed: Vec<(u32, u32)>,
    /// Text links that GitHub does not already know as something else, in both directions
    pub text: BTreeSet<(u32, u32)>,
}

impl Model {
    pub fn load(repo: usize) -> Model {
        let v: serde_json::Value = serde_json::from_str(REPOS[repo].1).unwrap();
        let num = |v: &serde_json::Value| v.as_u64().unwrap() as u32;
        let strs = |v: &serde_json::Value| v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect::<Vec<_>>();
        let raw = v.as_array().unwrap();
        let exists: BTreeSet<u32> = raw.iter().map(|t| num(&t["number"])).collect();
        let open: BTreeSet<u32> = raw.iter().filter(|t| t["state"] == "OPEN").map(|t| num(&t["number"])).collect();
        let all: Vec<(u32, u32)> = raw.iter().flat_map(|t| t["blockedBy"].as_array().unwrap().iter().map(|b| (num(b), num(&t["number"]))).collect::<Vec<_>>()).filter(|e| exists.contains(&e.0)).collect();
        let tickets: BTreeMap<u32, Ticket> = raw.iter().map(|t| {
            let n = num(&t["number"]);
            let assignees = strs(&t["assignees"]);
            let subs = (t["subs"]["completed"].as_u64().unwrap(), t["subs"]["total"].as_u64().unwrap());
            let state = if !open.contains(&n) { if t["reason"] == "NOT_PLANNED" { State::Dropped } else { State::Closed } }
                else if subs.1 > 0 { State::Container } else if !assignees.is_empty() { State::Progress }
                else if all.iter().any(|e| e.1 == n && open.contains(&e.0)) { State::Blocked } else { State::Ready };
            (n, Ticket { title: t["title"].as_str().unwrap().into(), body: t["body"].as_str().unwrap().into(), labels: strs(&t["labels"]), milestone: t["milestone"].as_str().map(Into::into), assignees, parent: t["parent"].as_u64().map(|p| p as u32).filter(|p| exists.contains(p)), subs, state })
        }).collect();
        let mut text = BTreeSet::new();
        for t in raw { let n = num(&t["number"]); for m in t["textRefs"].as_array().unwrap().iter().map(num) {
            let known = m == n || !exists.contains(&m) || tickets[&n].parent == Some(m) || tickets[&m].parent == Some(n) || all.contains(&(m, n)) || all.contains(&(n, m));
            if !known { text.insert((n, m)); text.insert((m, n)); }
        } }
        // A link between open tickets only follows from other open tickets, otherwise a closed one would hide a real blocker.
        let reach = |from: u32, only_open: bool| { let (mut seen, mut stack) = (BTreeSet::new(), vec![from]);
            while let Some(n) = stack.pop() { for e in all.iter().filter(|e| e.0 == n && (!only_open || open.contains(&e.1))) { if seen.insert(e.1) { stack.push(e.1); } } } seen };
        let needed = all.iter().filter(|(a, b)| { let o = open.contains(a) && open.contains(b); !all.iter().any(|e| e.0 == *a && e.1 != *b && (!o || open.contains(&e.1)) && reach(e.1, o).contains(b)) }).copied().collect();
        Model { tickets, all, needed, text }
    }
    pub fn subs(&self, n: u32) -> Vec<u32> { self.tickets.iter().filter(|(_, t)| t.parent == Some(n)).map(|(n, _)| *n).collect() }
    pub fn texts(&self, n: u32) -> Vec<u32> { self.text.iter().filter(|e| e.0 == n).map(|e| e.1).collect() }
    pub fn count(&self, s: State) -> usize { self.tickets.values().filter(|t| t.state == s).count() }
    /// Tickets worth looking at, with the reason.
    pub fn examples(&self) -> Vec<(&'static str, u32)> {
        let deg = |n: u32| self.needed.iter().filter(|e| e.0 == n || e.1 == n).count();
        let is = |n: u32, s: State| self.tickets[&n].state == s;
        let most = |f: &dyn Fn(u32) -> usize| self.tickets.keys().rev().max_by_key(|n| f(**n)).copied().filter(|n| f(*n) > 0);
        let mut v = vec![
            ("a blocked ticket with many links", most(&|n| if is(n, State::Blocked) { deg(n) } else { 0 })),
            ("a Ready ticket that frees something", most(&|n| if is(n, State::Ready) { deg(n) } else { 0 })),
            ("the open Container with most sub-tickets", most(&|n| if is(n, State::Container) { self.subs(n).len() } else { 0 })),
            ("most sub-tickets", most(&|n| self.subs(n).len())),
            ("most blockers", most(&|n| self.all.iter().filter(|e| e.1 == n).count())),
            ("most Text links", most(&|n| self.texts(n).len())),
            ("an open ticket without dependencies", most(&|n| if is(n, State::Ready) && deg(n) == 0 { 1 + self.texts(n).len() } else { 0 })),
        ];
        let mut seen = BTreeSet::new();
        v.retain(|e| e.1.is_some_and(|n| seen.insert(n)));
        v.into_iter().map(|(s, n)| (s, n.unwrap())).collect()
    }
}
