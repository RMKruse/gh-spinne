//! Our own layouts: `flow` (layered, on petgraph) and `web` (fixed side per kind of link).
use common::*;
use petgraph::{Direction, algo::{toposort, tred}, graph::DiGraph, visit::{EdgeRef, IntoEdgeReferences}};
use ratatui::{Terminal, backend::TestBackend, layout::Rect, style::{Color, Style}};
use std::collections::{BTreeMap, BTreeSet};

fn main() { if has("web") { web() } else { flow() } }

fn reduce(links: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut g = DiGraph::<u32, ()>::new();
    let ix: BTreeMap<u32, _> = links.iter().flat_map(|e| [e.0, e.1]).collect::<BTreeSet<_>>().into_iter().map(|n| (n, g.add_node(n))).collect();
    for (a, b) in links { g.add_edge(ix[a], ix[b], ()); }
    let topo = toposort(&g, None).expect("a cycle needs its own handling");
    let (adj, _) = tred::dag_to_toposorted_adjacency_list::<_, petgraph::graph::NodeIndex>(&g, &topo);
    let (red, _) = tred::dag_transitive_reduction_closure(&adj);
    (&red).edge_references().map(|e| (g[topo[e.source().index()]], g[topo[e.target().index()]])).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Slot { Ticket(u32), Pass(u32, usize) } // Pass: the line of one blocker crossing a level

fn flow() {
    let d = load();
    let links = if has("all") { d.flow.clone() } else { reduce(&d.flow) };
    let bw = arg("box", 24);
    let t0 = std::time::Instant::now();
    let mut g = DiGraph::<u32, ()>::new();
    let ix: BTreeMap<u32, _> = links.iter().flat_map(|e| [e.0, e.1]).collect::<BTreeSet<_>>().into_iter().map(|n| (n, g.add_node(n))).collect();
    for (a, b) in &links { g.add_edge(ix[a], ix[b], ()); }
    // 1. level = longest way from a ready ticket
    let mut level: BTreeMap<u32, usize> = BTreeMap::new();
    for n in toposort(&g, None).unwrap() {
        let l = g.edges_directed(n, Direction::Incoming).map(|e| level[&g[e.source()]] + 1).max().unwrap_or(0);
        level.insert(g[n], l);
    }
    let depth = level.values().max().unwrap() + 1;
    // 2. slots per level; one passing line per blocker, however many targets it has
    let mut cols: Vec<Vec<Slot>> = vec![vec![]; depth];
    for (n, l) in &level { cols[*l].push(Slot::Ticket(*n)); }
    let far: BTreeMap<u32, usize> = level.keys().map(|n| (*n, links.iter().filter(|e| e.0 == *n).map(|e| level[&e.1]).max().unwrap_or(0))).collect();
    for (n, f) in &far { for l in level[n] + 1..*f { cols[l].push(Slot::Pass(*n, l)); } }
    // arcs between neighbouring levels
    let at = |n: u32, l: usize| if level[&n] == l { Slot::Ticket(n) } else { Slot::Pass(n, l) };
    let mut arcs: Vec<Vec<(Slot, Slot, u32)>> = vec![vec![]; depth];
    for l in 0..depth - 1 { for (n, f) in &far { if level[n] <= l && *f > l {
        if *f > l + 1 { arcs[l].push((at(*n, l), Slot::Pass(*n, l + 1), *n)); }
        for e in links.iter().filter(|e| e.0 == *n && level[&e.1] == l + 1) { arcs[l].push((at(*n, l), Slot::Ticket(e.1), *n)); }
    } } }
    // 3. order: barycentre sweeps, keep the best
    let pos = |c: &Vec<Slot>| c.iter().enumerate().map(|(i, s)| (*s, i as f64)).collect::<BTreeMap<_, _>>();
    let crossings = |cols: &Vec<Vec<Slot>>| (0..depth - 1).map(|l| {
        let (p, q) = (pos(&cols[l]), pos(&cols[l + 1])); let a = &arcs[l]; let mut c = 0;
        for i in 0..a.len() { for j in 0..i { if (p[&a[i].0] - p[&a[j].0]) * (q[&a[i].1] - q[&a[j].1]) < 0.0 { c += 1; } } } c }).sum::<usize>();
    let mut best = cols.clone();
    for sweep in 0..24 {
        let down = sweep % 2 == 0;
        let ls: Vec<usize> = if down { (1..depth).collect() } else { (0..depth - 1).rev().collect() };
        for l in ls {
            let o = pos(&cols[if down { l - 1 } else { l + 1 }]); let own = pos(&cols[l]);
            let key = |s: &Slot| { let v: Vec<f64> = if down { arcs[l - 1].iter().filter(|a| a.1 == *s).map(|a| o[&a.0]).collect() } else { arcs[l].iter().filter(|a| a.0 == *s).map(|a| o[&a.1]).collect() };
                if v.is_empty() { own[s] } else { v.iter().sum::<f64>() / v.len() as f64 } };
            let mut c = cols[l].clone(); c.sort_by(|a, b| key(a).total_cmp(&key(b))); cols[l] = c;
        }
        if crossings(&cols) < crossings(&best) { best = cols.clone(); }
    }
    let cols = best;
    // 4. rows: pull towards the neighbours, keep order and distance
    let mut y: BTreeMap<Slot, f64> = cols.iter().flat_map(|c| c.iter().enumerate().map(|(i, s)| (*s, i as f64 * 2.0))).collect();
    for round in 0..30 { for k in 0..depth { let l = if round % 2 == 0 { k } else { depth - 1 - k };
        let want: Vec<f64> = cols[l].iter().map(|s| {
            let mut v: Vec<f64> = vec![]; if l > 0 { v.extend(arcs[l - 1].iter().filter(|a| a.1 == *s).map(|a| y[&a.0])); } v.extend(arcs[l].iter().filter(|a| a.0 == *s).map(|a| y[&a.1]));
            if v.is_empty() { y[s] } else { v.iter().sum::<f64>() / v.len() as f64 } }).collect();
        let gap = |a: &Slot, b: &Slot| if matches!((a, b), (Slot::Ticket(_), Slot::Ticket(_))) { 2.0 } else { 1.0 };
        let (mut lo, mut hi) = (want.clone(), want.clone());
        for i in 1..lo.len() { lo[i] = lo[i].max(lo[i - 1] + gap(&cols[l][i - 1], &cols[l][i])); }
        for i in (1..hi.len()).rev() { hi[i - 1] = hi[i - 1].min(hi[i] - gap(&cols[l][i - 1], &cols[l][i])); }
        for (i, s) in cols[l].iter().enumerate() { y.insert(*s, (lo[i] + hi[i]) / 2.0); }
    } }
    let mut yi: BTreeMap<Slot, i32> = BTreeMap::new();
    for c in &cols { let mut last = i32::MIN / 2; for s in c { let v = (y[s].round() as i32).max(last + 1); yi.insert(*s, v); last = v; } }
    let top = *yi.values().min().unwrap(); for v in yi.values_mut() { *v -= top; }
    // 5. one vertical track per blocker and gap
    let (mut boxes, mut lines, mut dumped) = (vec![], vec![], vec![]);
    let sel = arg("sel", 0) as u32;
    let mut x = 0i32;
    let mut xs = vec![0; depth];
    let mut tracks: Vec<Vec<u32>> = vec![];
    for l in 0..depth {
        xs[l] = x;
        let mut srcs: Vec<(f64, u32)> = arcs[l].iter().map(|a| a.2).collect::<BTreeSet<_>>().into_iter()
            .filter(|n| arcs[l].iter().any(|a| a.2 == *n && yi[&a.0] != yi[&a.1]))
            .map(|n| (arcs[l].iter().filter(|a| a.2 == n).map(|a| (yi[&a.0] - yi[&a.1]) as f64).sum(), n)).collect();
        srcs.sort_by(|a, b| a.0.total_cmp(&b.0));
        x += bw as i32 + 3 + srcs.len() as i32;
        tracks.push(srcs.into_iter().map(|s| s.1).collect());
    }
    for l in 0..depth { for a in &arcs[l] {
        let (y0, y1) = (yi[&a.0], yi[&a.1]);
        let tx = xs[l] + bw as i32 + 1 + tracks[l].iter().position(|n| *n == a.2).unwrap_or(0) as i32;
        let last = matches!(a.1, Slot::Ticket(_));
        let x1 = if last { xs[l + 1] - 1 } else { xs[l + 1] + bw as i32 };
        let near = match a.1 { Slot::Ticket(t) => t == sel || a.2 == sel, _ => a.2 == sel };
        lines.push(PLine { points: vec![(xs[l] + bw as i32, y0), (tx, y0), (tx, y1), (x1, y1)], dashed: false, arrow: last, on_top: near,
            style: if near { hot() } else { Style::new().fg(Color::DarkGray) } });
    } }
    for (n, l) in &level { let (bx, by) = (xs[*l], yi[&Slot::Ticket(*n)]); dumped.push((*n, bx, by, bw as i32, 1));
        boxes.push(PBox { rect: Rect::new(bx as u16, by as u16, bw as u16, 1), text: vec![label(&d.tickets[n], bw)], style: if *n == sel { hot() } else { Style::new() }, border: false }); }
    let (w, h) = (xs[depth - 1] + bw as i32, yi.values().max().unwrap() + 1);
    println!("layout {:?}: {w} columns x {h} rows, {} links, {} level crossings", t0.elapsed(), links.len(), crossings(&cols));
    let mut t = Terminal::new(TestBackend::new(w as u16, h as u16)).unwrap();
    t.draw(|f| paint(f.buffer_mut(), &boxes, &lines)).unwrap();
    let s = to_text(t.backend().buffer()); print!("{s}");
    dump(if has("all") { "own-all" } else { "own" }, &s, &dumped);
}

/// Blockers left, freed tickets right, container above, text links below, sub-tickets below as a list.
fn web() {
    let d = load();
    let c = arg("c", 199) as u32;
    let (w, h) = (arg("w", 110) as i32, arg("h", 30) as i32);
    let mid = 30.min(w / 3 - 6);
    let sidew = (w - mid - 16) / 2;
    let (cx, cy) = (sidew + 8, h / 2);
    let name = |n: u32, w: i32| label(&d.tickets[&n], w as usize);
    let (mut boxes, mut lines) = (vec![], vec![]);
    let mut put = |n: u32, x: i32, y: i32, bw: i32, st: Style| boxes.push(PBox { rect: Rect::new(x as u16, y as u16, bw as u16, 1), text: vec![name(n, bw)], style: st, border: false });
    let rows = |v: &Vec<u32>, room: usize| -> (Vec<(u32, i32)>, usize) {
        let k = v.len().min(room); let step = if k as i32 * 2 < h - 6 { 2 } else { 1 };
        (v.iter().take(k).enumerate().map(|(i, n)| (*n, cy + (i as i32 - (k as i32 - 1) / 2) * step)).collect(), v.len() - k) };
    let blockers: Vec<u32> = d.deps.iter().filter(|e| e.1 == c).map(|e| e.0).collect();
    let frees: Vec<u32> = d.deps.iter().filter(|e| e.0 == c).map(|e| e.1).collect();
    let parents: Vec<u32> = d.subs.iter().filter(|e| e.1 == c).map(|e| e.0).collect();
    let subs: Vec<u32> = d.subs.iter().filter(|e| e.0 == c).map(|e| e.1).collect();
    let texts: Vec<u32> = d.text.iter().filter(|e| e.0 == c || e.1 == c).map(|e| if e.0 == c { e.1 } else { e.0 }).collect();
    let dim = |n: u32| if d.tickets[&n].state == "closed" { Style::new().fg(Color::DarkGray) } else { Style::new() };
    let room = (h - 6) as usize;
    let (l, lm) = rows(&blockers, room); let (r, rm) = rows(&frees, room);
    for (n, y) in &l { put(*n, 0, *y, sidew, dim(*n)); lines.push(PLine { points: vec![(sidew, *y), (cx - 4, *y), (cx - 4, cy), (cx - 2, cy)], dashed: false, style: dim(*n), arrow: true, on_top: false }); }
    for (n, y) in &r { put(*n, cx + mid + 8, *y, sidew, dim(*n)); lines.push(PLine { points: vec![(cx + mid + 1, cy), (cx + mid + 3, cy), (cx + mid + 3, *y), (cx + mid + 6, *y)], dashed: false, style: dim(*n), arrow: true, on_top: false }); }
    for (i, n) in parents.iter().enumerate() { put(*n, cx, i as i32, mid, dim(*n)); lines.push(PLine { points: vec![(cx + 2, i as i32 + 1), (cx + 2, cy - 2)], dashed: false, style: dim(*n), arrow: false, on_top: false }); }
    let below: Vec<(u32, bool)> = subs.iter().map(|n| (*n, false)).chain(texts.iter().map(|n| (*n, true))).collect();
    let free = (h - cy - 4).max(0) as usize; let bm = below.len().saturating_sub(free);
    for (i, (n, t)) in below.iter().take(free).enumerate() { let y = cy + 3 + i as i32; put(*n, cx + 5, y, mid + 4, dim(*n)); lines.push(PLine { points: vec![(cx + 2, cy + 2), (cx + 2, y), (cx + 3, y)], dashed: *t, style: dim(*n), arrow: false, on_top: false }); }
    boxes.push(PBox { rect: Rect::new(cx as u16 - 1, cy as u16 - 1, mid as u16 + 2, 3), text: vec![label(&d.tickets[&c], mid as usize)], style: hot(), border: true });
    let mut t = Terminal::new(TestBackend::new(w as u16, h as u16)).unwrap();
    t.draw(|f| paint(f.buffer_mut(), &boxes, &lines)).unwrap();
    print!("{}", to_text(t.backend().buffer()));
    println!("#{c}: blockers {}, frees {}, containers {}, sub-tickets {}, text links {}; not shown: {}", blockers.len(), frees.len(), parents.len(), subs.len(), texts.len(), lm + rm + bm);
}
