//! PROTOTYPE. All tickets of the snapshot, open and closed, and their links.
use std::collections::{BTreeMap, BTreeSet};

pub const REPOS: [(&str, &str); 4] = [
    ("vennabers", include_str!("../data/vennabers.json")),
    ("mltpy", include_str!("../data/mltpy.json")),
    ("GraphNAMLSS", include_str!("../data/GraphNAMLSS.json")),
    ("gh-spinne", include_str!("../data/gh-spinne.json")),
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum State { Ready, Progress, Blocked, Container, Closed, Dropped, Pretended }
impl State {
    pub fn mark(self) -> char { match self { State::Ready => '●', State::Progress => '◐', State::Blocked => '○', State::Container => '▣', State::Closed => '✓', State::Dropped => '✗', State::Pretended => '◇' } }
    pub fn word(self) -> &'static str { match self { State::Ready => "Ready", State::Progress => "In progress", State::Blocked => "Blocked", State::Container => "Container", State::Closed => "Closed", State::Dropped => "Closed, not planned", State::Pretended => "Pretended closed" } }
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
        let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new(); for (a, b) in &all { next.entry(*a).or_default().push(*b); }
        let none = vec![]; let after = |n: &u32| next.get(n).unwrap_or(&none);
        let reach = |from: u32, only_open: bool| { let (mut seen, mut stack) = (BTreeSet::new(), vec![from]);
            while let Some(n) = stack.pop() { for m in after(&n) { if (!only_open || open.contains(m)) && seen.insert(*m) { stack.push(*m); } } } seen };
        let reached: BTreeMap<(u32, bool), BTreeSet<u32>> = tickets.keys().flat_map(|n| [((*n, false), reach(*n, false)), ((*n, true), reach(*n, true))]).collect();
        let needed = all.iter().filter(|(a, b)| { let o = open.contains(a) && open.contains(b); !after(a).iter().any(|m| m != b && (!o || open.contains(m)) && reached[&(*m, o)].contains(b)) }).copied().collect();
        Model { tickets, all, needed, text }
    }
    /// Treats some open tickets as closed: the two with the most links and the first Ready one.
    pub fn pretend(&mut self) {
        let links = |n: u32| self.all.iter().filter(|e| e.0 == n || e.1 == n).count();
        let mut v: Vec<u32> = self.tickets.iter().filter(|(_, t)| t.state.open() && t.state != State::Container).map(|(n, _)| *n).collect(); v.sort_by_key(|n| (std::cmp::Reverse(links(*n)), *n)); v.truncate(2);
        v.extend(self.tickets.iter().find(|(_, t)| t.state == State::Ready).map(|(n, _)| *n));
        for n in &v { self.tickets.get_mut(n).unwrap().state = State::Pretended }
        let waits: BTreeSet<u32> = self.all.iter().filter(|e| self.tickets[&e.0].state.open()).map(|e| e.1).collect();
        for (n, t) in &mut self.tickets { if t.state == State::Blocked && !waits.contains(n) { t.state = State::Ready } }
    }
    pub fn subs(&self, n: u32) -> Vec<u32> { self.tickets.iter().filter(|(_, t)| t.parent == Some(n)).map(|(n, _)| *n).collect() }
    pub fn texts(&self, n: u32) -> Vec<u32> { self.text.iter().filter(|e| e.0 == n).map(|e| e.1).collect() }
    pub fn count(&self, s: State) -> usize { self.tickets.values().filter(|t| t.state == s).count() }
}
