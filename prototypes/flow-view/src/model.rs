//! PROTOTYPE. Tickets from the snapshot and everything the views derive from them.
use std::collections::{BTreeMap, BTreeSet};

pub const REPOS: [(&str, &str); 4] = [
    ("vennabers", include_str!("../data/vennabers.json")),
    ("mltpy", include_str!("../data/mltpy.json")),
    ("GraphNAMLSS", include_str!("../data/GraphNAMLSS.json")),
    ("gh-spinne", include_str!("../data/gh-spinne.json")),
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum State { Ready, Progress, Blocked, Container }
impl State {
    pub fn mark(self) -> char { match self { State::Ready => '●', State::Progress => '◐', State::Blocked => '○', State::Container => '▣' } }
    pub fn word(self) -> &'static str { match self { State::Ready => "Ready", State::Progress => "In progress", State::Blocked => "Blocked", State::Container => "Container" } }
}

pub struct Ticket {
    pub title: String, pub body: String, pub labels: Vec<String>, pub milestone: Option<String>,
    pub assignees: Vec<String>, pub parent: Option<u32>, pub subs: (u64, u64),
    /// Text links that GitHub does not already know as parent, sub-ticket or dependency.
    pub text: BTreeSet<u32>, pub state: State,
}

pub type Links = Vec<(u32, u32)>;
pub struct Model {
    pub tickets: BTreeMap<u32, Ticket>,
    /// (blocker, freed)
    pub all: Links,
    /// `all` without links that follow from others
    pub needed: Links,
    /// steps until a ticket can start
    pub level: BTreeMap<u32, usize>,
    /// longest way still to go after a ticket
    pub far: BTreeMap<u32, usize>,
}

fn reach(links: &Links, from: u32) -> BTreeSet<u32> {
    let (mut seen, mut stack) = (BTreeSet::new(), vec![from]);
    while let Some(n) = stack.pop() { for e in links.iter().filter(|e| e.0 == n) { if seen.insert(e.1) { stack.push(e.1); } } }
    seen
}

impl Model {
    /// `done`: tickets the user pretends to have closed.
    pub fn load(repo: usize, done: &BTreeSet<u32>) -> Model {
        let v: serde_json::Value = serde_json::from_str(REPOS[repo].1).unwrap();
        let num = |v: &serde_json::Value| v.as_u64().unwrap() as u32;
        let strs = |v: &serde_json::Value| v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect::<Vec<_>>();
        let raw: Vec<_> = v.as_array().unwrap().iter().filter(|t| !done.contains(&num(&t["number"]))).collect();
        let open: BTreeSet<u32> = raw.iter().map(|t| num(&t["number"])).collect();
        let mut all: Links = vec![];
        for t in &raw { for b in t["blockedBy"].as_array().unwrap() { let b = num(&b["number"]); if open.contains(&b) { all.push((b, num(&t["number"]))); } } }
        let parent: BTreeMap<u32, u32> = raw.iter().filter(|t| t["parent"].is_object() && t["parent"]["state"] == "OPEN").map(|t| (num(&t["number"]), num(&t["parent"]["number"]))).collect();
        let tickets: BTreeMap<u32, Ticket> = raw.iter().map(|t| {
            let n = num(&t["number"]);
            let assignees = strs(&t["assignees"]);
            let subs = (t["subs"]["completed"].as_u64().unwrap(), t["subs"]["total"].as_u64().unwrap());
            let state = if subs.1 > 0 { State::Container } else if !assignees.is_empty() { State::Progress } else if all.iter().any(|e| e.1 == n) { State::Blocked } else { State::Ready };
            let known = |m: u32| m == n || !open.contains(&m) || parent.get(&n) == Some(&m) || parent.get(&m) == Some(&n) || all.contains(&(m, n)) || all.contains(&(n, m));
            (n, Ticket { title: t["title"].as_str().unwrap().into(), body: t["body"].as_str().unwrap().into(), labels: strs(&t["labels"]),
                milestone: t["milestone"].as_str().map(Into::into), assignees, parent: parent.get(&n).copied(), subs,
                text: t["textRefs"].as_array().unwrap().iter().map(num).filter(|m| !known(*m)).collect(), state })
        }).collect();
        let needed = all.iter().filter(|(a, b)| !all.iter().any(|e| e.0 == *a && e.1 != *b && reach(&all, e.1).contains(b))).copied().collect();
        // no cycles in the test data, so repeating until nothing changes ends
        let longest = |up: bool| { let mut m: BTreeMap<u32, usize> = open.iter().map(|n| (*n, 0)).collect();
            loop { let mut same = true; for (a, b) in &all { let (x, y) = if up { (a, b) } else { (b, a) }; if m[y] < m[x] + 1 { let v = m[x] + 1; m.insert(*y, v); same = false; } } if same { return m; } } };
        Model { level: longest(true), far: longest(false), tickets, all, needed }
    }
    pub fn blockers(&self, n: u32) -> Vec<u32> { self.all.iter().filter(|e| e.1 == n).map(|e| e.0).collect() }
    pub fn freed(&self, n: u32) -> Vec<u32> { self.all.iter().filter(|e| e.0 == n).map(|e| e.1).collect() }
    /// Tickets for which `n` is the only open blocker.
    pub fn at_once(&self, n: u32) -> Vec<u32> { self.freed(n).into_iter().filter(|m| self.blockers(*m).len() == 1).collect() }
    pub fn downstream(&self, n: u32) -> BTreeSet<u32> { reach(&self.all, n) }
    pub fn linked(&self, n: u32) -> bool { self.all.iter().any(|e| e.0 == n || e.1 == n) }
    pub fn count(&self, s: State) -> usize { self.tickets.values().filter(|t| t.state == s).count() }
    /// Placeholder order of Ready tickets: state, then how much a ticket frees in total. Ticket #5 decides the real one.
    pub fn rank(&self, n: u32) -> (usize, State, std::cmp::Reverse<usize>, u32) { (self.level[&n], self.tickets[&n].state, std::cmp::Reverse(self.downstream(n).len()), n) }
    /// Keeps chains together: goes on with what the last ticket just freed.
    pub fn chain_order(&self, nodes: &BTreeSet<u32>) -> Vec<u32> {
        let mut open: BTreeMap<u32, usize> = nodes.iter().map(|n| (*n, self.blockers(*n).len())).collect();
        let mut stack: Vec<u32> = nodes.iter().filter(|n| open[n] == 0).copied().collect();
        stack.sort_by_key(|n| self.far[n]);
        let mut out = vec![];
        while let Some(n) = stack.pop() {
            out.push(n);
            let mut next: Vec<u32> = self.freed(n).into_iter().filter(|m| { let c = open.get_mut(m).unwrap(); *c -= 1; *c == 0 }).collect();
            next.sort_by_key(|n| self.far[n]);
            stack.extend(next);
        }
        out
    }
}
