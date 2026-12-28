//! PROTOTYPE. Replays the real history (data/history) for issue 23: what moves at each 5-minute refresh and from day to day,
//! if the picture is made afresh, grows out of the last one, or both.
use crate::{draw, model::*, place::*};
use std::fmt::Write;
use std::collections::{BTreeMap, BTreeSet};
const HISTORY: [&str; 3] = [include_str!("../data/history/vennabers.tsv"), include_str!("../data/history/mltpy.tsv"), include_str!("../data/history/GraphNAMLSS.tsv")];
#[derive(Clone, Default)]
struct Data { tickets: BTreeSet<u32>, parent: BTreeMap<u32, u32>, blocks: BTreeSet<(u32, u32)> }
impl Data {
    fn apply(&mut self, e: &(String, i64, u32, u32)) { let (k, _, n, o) = e; match k.as_str() { "T" => { self.tickets.insert(*n); } "P+" => { self.parent.insert(*n, *o); } "P-" => { if self.parent.get(n) == Some(o) { self.parent.remove(n); } } "B+" => { self.blocks.insert((*o, *n)); } "B-" => { self.blocks.remove(&(*o, *n)); } _ => panic!() } }
    fn edges(&self) -> Keyed { let t = |a: &u32| self.tickets.contains(a); self.parent.iter().map(|(a, b)| (*a, *b)).chain(self.blocks.iter().copied()).filter(|e| t(&e.0) && t(&e.1)).map(|e| (e.0.min(e.1), e.0.max(e.1))).collect() }
    fn graph(&self, implied: &BTreeSet<(u32, u32)>) -> (Graph, Keyed) {
        let e = self.edges(); let mut deg: BTreeMap<u32, usize> = self.tickets.iter().map(|n| (*n, 0)).collect(); let mut any = BTreeSet::new();
        for x in &e { any.insert(x.0); any.insert(x.1); if !implied.contains(x) { *deg.get_mut(&x.0).unwrap() += 1; *deg.get_mut(&x.1).unwrap() += 1; } }
        let nodes: Vec<Node> = self.tickets.iter().map(|n| { let loose = !any.contains(n); let size = if loose { (1, 1) } else { draw::dot_size(0, deg[n]) }; Node { key: *n, size, anchor: (size.0 / 2, size.1 / 2), loose } }).collect();
        let ix: BTreeMap<u32, usize> = nodes.iter().enumerate().map(|(i, n)| (n.key, i)).collect();
        let edges = e.iter().map(|x| (ix[&x.0], ix[&x.1])).collect(); (Graph { nodes, edges }, e)
    }
}
fn near(g: &Graph, p: &Picture) -> f64 { let a = g.adj(); let (mut own, mut all) = (0, 0);
    for i in 0..a.len() { if a[i].is_empty() { continue } let c = p.cell[&g.nodes[i].key]; let mut o: Vec<(i32, usize)> = (0..a.len()).filter(|j| *j != i && !g.nodes[*j].loose).map(|j| { let d = p.cell[&g.nodes[j].key]; let (x, y) = (c.0 - d.0, 2 * (c.1 - d.1)); (x * x + y * y, j) }).collect(); o.sort();
        all += a[i].len(); own += o.iter().take(a[i].len()).filter(|x| a[i].contains(&x.1)).count(); } 100.0 * own as f64 / all.max(1) as f64 }
fn say(v: &[f64]) -> String { if v.is_empty() { return "-".into() } let mut s = v.to_vec(); s.sort_by(f64::total_cmp); format!("mean {:>3.0}  median {:>3.0}  worst {:>3.0}  over 25%: {}/{}", v.iter().sum::<f64>() / v.len() as f64, s[s.len() / 2], s[s.len() - 1], v.iter().filter(|x| **x > 25.0).count(), v.len()) }
pub fn run() {
    let texts: Vec<String> = std::thread::scope(|t| { let runs: Vec<_> = (0..3).map(|repo| t.spawn(move || one(repo))).collect(); runs.into_iter().map(|r| r.join().unwrap()).collect() });
    for t in texts { print!("{t}") }
}
fn one(repo: usize) -> String {
        let mut out = String::new(); let name = REPOS[repo].0; let m = Model::load(repo);
        let need: BTreeSet<(u32, u32)> = m.needed.iter().map(|e| (e.0.min(e.1), e.0.max(e.1))).collect(); let implied: BTreeSet<(u32, u32)> = m.all.iter().map(|e| (e.0.min(e.1), e.0.max(e.1))).filter(|e| !need.contains(e)).collect();
        let ev: Vec<(String, i64, u32, u32)> = HISTORY[repo].lines().map(|l| { let f: Vec<&str> = l.split('\t').collect(); (f[0].into(), f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().unwrap()) }).collect();
        // states after every 5-minute refresh that brought a change
        let mut states: Vec<(i64, Data)> = vec![]; let mut d = Data::default();
        for (i, e) in ev.iter().enumerate() { d.apply(e); if ev.get(i + 1).is_none_or(|n| n.1 / 300 != e.1 / 300) { states.push(((e.1 + 3600) / 86400, d.clone())) } }
        let _ = writeln!(out, "\n# {name}: {} refreshes with a change on {} days, {} tickets, {} linked pairs at the end", states.len(), states.iter().map(|s| s.0).collect::<BTreeSet<_>>().len(), d.tickets.len(), d.edges().len());
        for (label, rows) in [("rows", true), ("around", false)] { for (w, h) in [(120, 25)] {
            let how = How { hub: 2.5, turn: Turn::Older, rows, loose_rows: true };
            let gs: Vec<(i64, Graph, Keyed)> = states.iter().map(|(t, d)| { let (g, e) = d.graph(&implied); (*t, g, e) }).collect();
            let fresh: Vec<Option<Picture>> = gs.iter().map(|(_, g, _)| compose(g, w, h, how, None)).collect();
            // big enough to matter: from 20 tickets on
            let ok = |i: usize| gs[i].1.nodes.len() >= 20;
            let new_day = |i: usize| i == 0 || gs[i].0 != gs[i - 1].0; let last_of_day = |i: usize| i + 1 == gs.len() || gs[i + 1].0 != gs[i].0;
            let chain = |reset: bool, frozen: bool| -> Vec<Option<Picture>> { let mut v: Vec<Option<Picture>> = vec![]; for i in 0..gs.len() { let prev = if i == 0 || (reset && new_day(i)) { None } else { v[i - 1].clone() };
                v.push(match &prev { None => fresh[i].clone(), Some(p) => compose2(&gs[i].1, w, h, how, Some(p), if frozen { Some(&gs[i - 1].2) } else { None }) }) } v };
            let _ = writeln!(out, "## small groups {label}, picture {w} x {h}");
            let mv = |a: &Option<Picture>, b: &Option<Picture>| match (a, b) { (Some(a), Some(b)) => Some(moved(a, b)), _ => None };
            for (rule, v) in [("always afresh", fresh.clone()), ("always continued", chain(false, false)), ("always continued, unchanged groups frozen", chain(false, true)), ("afresh each day, continued within", chain(true, false)), ("afresh each day, continued, frozen", chain(true, true))] {
                let within: Vec<f64> = (1..gs.len()).filter(|&i| ok(i - 1) && !new_day(i)).filter_map(|i| mv(&v[i - 1], &v[i])).collect();
                let ends: Vec<usize> = (0..gs.len()).filter(|&i| last_of_day(i) && ok(i)).collect();
                let days: Vec<f64> = ends.windows(2).filter_map(|x| mv(&v[x[0]], &v[x[1]])).collect();
                let restart: Vec<f64> = ends.iter().filter_map(|&i| mv(&v[i], &fresh[i])).collect();
                let n = gs.len() - 1; let q = v[n].as_ref().map_or("does not fit".into(), |p| format!("scale {:.1}, linked nearest {:.0} %", p.scale, near(&gs[n].1, p)));
                let _ = writeln!(out, "{rule}\n    refresh within a day     {}\n    end of a day to the next {}\n    same data, afresh        {}\n    last picture: {q}; missing {}", say(&within), say(&days), say(&restart), v.iter().filter(|x| x.is_none()).count());
            }
        } }
        // how much of a refresh is new
        let new: Vec<f64> = (1..states.len()).map(|i| (states[i].1.tickets.len() - states[i - 1].1.tickets.len()) as f64).collect();
        let _ = writeln!(out, "new tickets per refresh with a change: {}", say(&new));
        let _ = writeln!(out, "changes without a new ticket: {}", new.iter().filter(|x| **x == 0.0).count());
        let same = (1..states.len()).filter(|&i| states[i].1.edges() == states[i - 1].1.edges() && states[i].1.tickets == states[i - 1].1.tickets).count(); let _ = writeln!(out, "refreshes where the pairs did not change: {same}");
        out
}
