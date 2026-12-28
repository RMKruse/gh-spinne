//! PROTOTYPE. Where the dots go: the method of docs/research/graph-layout.md on branch research/graph-layout.
//! Only + - * / and sqrt, whole-number randomness and a fixed order, so the picture is the same on every platform.
use std::collections::{BTreeMap, BTreeSet};
pub type P = (f64, f64);
pub type Cell = (i32, i32);

fn mix(z: u64) -> u64 {
    let mut z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
fn h2(a: u64, b: u64) -> u64 { mix(mix(a) ^ b) }
fn unit(h: u64) -> f64 { (h >> 11) as f64 / (1u64 << 53) as f64 }
fn powi(b: f64, n: usize) -> f64 { let mut r = 1.0; for _ in 0..n { r *= b } r }
fn root(ratio: f64, n: usize) -> f64 { let (mut lo, mut hi) = (0.0, 1.0); for _ in 0..80 { let m = (lo + hi) / 2.0; if powi(m, n) < ratio { lo = m } else { hi = m } } (lo + hi) / 2.0 }

/// Something that gets a place: a ticket, or a Container with its sub-tickets.
#[derive(Clone)]
pub struct Node { pub key: u32, pub size: Cell, /// where the lines end, inside `size`
    pub anchor: Cell, pub loose: bool }
#[derive(Clone, Default)]
pub struct Graph { pub nodes: Vec<Node>, pub edges: Vec<(usize, usize)> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Turn { Older, Hub, Skew, HubAxis }
#[derive(Clone, Copy)]
pub struct How { /// links are `√links ÷ hub` long at a hub, 0 means all equally long
    pub hub: f64, pub turn: Turn, /// small groups in rows, oldest first, instead of packed around the largest
    pub rows: bool, pub loose_rows: bool }

impl Graph {
    pub fn adj(&self) -> Vec<Vec<usize>> { let mut a = vec![vec![]; self.nodes.len()]; for &(i, j) in &self.edges { a[i].push(j); a[j].push(i) } for v in &mut a { v.sort() } a }
    /// Groups by size, then by oldest ticket; loose ones apart.
    pub fn groups(&self) -> (Vec<Vec<usize>>, Vec<usize>) {
        let adj = self.adj(); let mut seen = vec![false; adj.len()]; let (mut gs, mut loose) = (vec![], vec![]);
        for s in 0..adj.len() {
            if seen[s] { continue }
            seen[s] = true; let mut c = vec![s]; let mut q = 0;
            while q < c.len() { for &v in &adj[c[q]] { if !seen[v] { seen[v] = true; c.push(v) } } q += 1 }
            c.sort(); if self.nodes[s].loose { loose.push(s) } else { gs.push(c) }
        }
        gs.sort_by(|a, b| b.len().cmp(&a.len()).then(a[0].cmp(&b[0])));
        (gs, loose)
    }
    fn sub(&self, ids: &[usize]) -> Graph {
        let ix: BTreeMap<usize, usize> = ids.iter().enumerate().map(|(k, &i)| (i, k)).collect();
        Graph { nodes: ids.iter().map(|&i| self.nodes[i].clone()).collect(), edges: self.edges.iter().filter_map(|e| Some((*ix.get(&e.0)?, *ix.get(&e.1)?))).collect() }
    }
    fn key(&self, i: usize) -> u64 { self.nodes[i].key as u64 }
}

fn ways(a: &[Vec<(usize, f64)>], s: usize) -> Vec<f64> {
    #[derive(PartialEq)] struct K(f64, usize);
    impl Eq for K {}
    impl Ord for K { fn cmp(&self, o: &K) -> std::cmp::Ordering { o.0.total_cmp(&self.0).then(o.1.cmp(&self.1)) } }
    impl PartialOrd for K { fn partial_cmp(&self, o: &K) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
    let mut d = vec![f64::INFINITY; a.len()]; d[s] = 0.0; let mut h = std::collections::BinaryHeap::from([K(0.0, s)]);
    while let Some(K(x, u)) = h.pop() { if x > d[u] { continue } for &(v, l) in &a[u] { if x + l < d[v] { d[v] = x + l; h.push(K(x + l, v)) } } }
    d
}
fn step(p: &mut [P], &(i, j, d): &(usize, usize, f64), eta: f64) {
    let (mut dx, dy) = (p[i].0 - p[j].0, p[i].1 - p[j].1); let mut m = (dx * dx + dy * dy).sqrt();
    if m < 1e-9 { dx = 1e-9; m = 1e-9 }
    let r = (m - d) / 2.0 / m; let mu = (eta / (d * d)).min(1.0);
    p[i] = (p[i].0 - mu * r * dx, p[i].1 - mu * r * dy); p[j] = (p[j].0 + mu * r * dx, p[j].1 + mu * r * dy);
}
/// One group by stress. `from`: earlier places, None for a new ticket.
fn group(g: &Graph, how: How, from: Option<Vec<Option<P>>>) -> Vec<P> {
    let n = g.nodes.len(); let adj = g.adj();
    if n == 1 { return vec![(0.0, 0.0)] }
    // big nodes keep others at a distance: 9 columns count as one link
    let r: Vec<f64> = g.nodes.iter().map(|x| if x.size == (1, 1) { 0.0 } else { (x.size.0 as f64).max(2.0 * x.size.1 as f64) / 18.0 }).collect();
    let a: Vec<Vec<(usize, f64)>> = (0..n).map(|i| adj[i].iter().map(|&j| { let d = adj[i].len().max(adj[j].len()) as f64; (j, r[i] + r[j] + if how.hub > 0.0 { (d.sqrt() / how.hub).max(1.0) } else { 1.0 }) }).collect()).collect();
    let far: Vec<Vec<f64>> = (0..n).map(|i| ways(&a, i)).collect();
    let mut t: Vec<(usize, usize, f64)> = (0..n).flat_map(|i| { let far = &far; (i + 1..n).map(move |j| (i, j, far[i][j])) }).collect();
    t.sort_by_cached_key(|t| h2(g.key(t.0), g.key(t.1)));
    if let Some(mut p) = from {
        for _ in 0..n { let mut again = false; for i in 0..n { if p[i].is_none() {
            let k: Vec<P> = a[i].iter().filter_map(|&(j, _)| p[j]).collect(); if k.is_empty() { again = true; continue }
            let m = k.len() as f64; let (x, y) = k.iter().fold((0.0, 0.0), |s, q| (s.0 + q.0 / m, s.1 + q.1 / m));
            p[i] = Some((x + unit(h2(g.key(i), 1)) - 0.5, y + unit(h2(g.key(i), 2)) - 0.5));
        } } if !again { break } }
        let mut p: Vec<P> = p.into_iter().map(|q| q.unwrap_or((0.0, 0.0))).collect();
        let mut eta = 0.5; for _ in 0..8 { for x in &t { step(&mut p, x, eta) } eta *= 0.8 }
        return p;
    }
    // classical scaling by power iteration
    let mut b: Vec<Vec<f64>> = far.iter().map(|r| r.iter().map(|d| d * d).collect()).collect();
    let row: Vec<f64> = b.iter().map(|r| r.iter().sum::<f64>() / n as f64).collect(); let all = row.iter().sum::<f64>() / n as f64;
    for i in 0..n { for k in 0..n { b[i][k] = -0.5 * (b[i][k] - row[i] - row[k] + all) } }
    let mut p = vec![(0.0, 0.0); n]; let mut first: Vec<f64> = vec![];
    for ax in 0..2 {
        let mut v: Vec<f64> = (0..n).map(|i| unit(h2(g.key(i), 3 + ax)) - 0.5).collect(); let mut ev = 0.0;
        for _ in 0..200 {
            if ax == 1 { let s: f64 = v.iter().zip(&first).map(|(x, y)| x * y).sum(); for i in 0..n { v[i] -= s * first[i] } }
            let w: Vec<f64> = b.iter().map(|r| r.iter().zip(&v).map(|(x, y)| x * y).sum()).collect();
            ev = w.iter().map(|x| x * x).sum::<f64>().sqrt(); if ev < 1e-12 { break }
            v = w.iter().map(|x| x / ev).collect();
        }
        for i in 0..n { let x = v[i] * ev.sqrt() + 0.1 * (unit(h2(g.key(i), 1 + ax)) - 0.5); if ax == 0 { p[i].0 = x } else { p[i].1 = x } }
        first = v;
    }
    let short = t.iter().map(|t| t.2).fold(f64::INFINITY, f64::min);
    let mut eta = 1.0f64; let r = root((0.1 * short * short).min(0.5), 29);
    for _ in 0..30 { for x in &t { step(&mut p, x, eta) } eta *= r }
    turn(g, &adj, &mut p, how.turn); p
}
/// Widest direction level (or the axis between the two largest hubs), then a rule against mirror images.
fn turn(g: &Graph, adj: &[Vec<usize>], p: &mut [P], rule: Turn) {
    let n = p.len() as f64; let c = p.iter().fold((0.0, 0.0), |s, q| (s.0 + q.0 / n, s.1 + q.1 / n));
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for q in p.iter_mut() { *q = (q.0 - c.0, q.1 - c.1); xx += q.0 * q.0; xy += q.0 * q.1; yy += q.1 * q.1 }
    let mut hubs: Vec<usize> = (0..p.len()).collect(); hubs.sort_by_key(|&i| (std::cmp::Reverse(adj[i].len()), g.key(i)));
    let d = (xx - yy) / 2.0; let r = (d * d + xy * xy).sqrt();
    let (mut ux, mut uy) = if d >= 0.0 { (d + r, xy) } else { (xy, r - d) };
    if rule == Turn::HubAxis { let (a, b) = (p[hubs[0]], p[hubs[1]]); (ux, uy) = (b.0 - a.0, b.1 - a.1) }
    let m = (ux * ux + uy * uy).sqrt(); if m < 1e-12 { return } ux /= m; uy /= m;
    for q in p.iter_mut() { *q = (q.0 * ux + q.1 * uy, q.1 * ux - q.0 * uy) }
    let mean = (0..p.len()).map(|i| g.key(i)).sum::<u64>() as f64 / n;
    let older = |f: &dyn Fn(&P) -> f64, p: &[P]| -> f64 { p.iter().enumerate().map(|(i, q)| (g.key(i) as f64 - mean) * f(q)).sum() };
    let (sx, sy) = match rule {
        Turn::Older => (older(&|q| q.0, p), older(&|q| q.1, p)),
        Turn::Hub => (-p[hubs[0]].0, -p[hubs[0]].1),
        Turn::Skew => (p.iter().map(|q| q.0 * q.0 * q.0).sum(), p.iter().map(|q| q.1 * q.1 * q.1).sum()),
        Turn::HubAxis => (1.0, older(&|q| q.1, p)),
    };
    for q in p.iter_mut() { if sx < 0.0 { q.0 = -q.0 } if sy < 0.0 { q.1 = -q.1 } }
}

// ---------- groups to cells ----------
#[derive(Clone, Default)]
pub struct Picture { pub w: i32, pub h: i32, pub scale: f64, /// top left cell of every node
    pub cell: BTreeMap<u32, Cell>, pub pos: BTreeMap<u32, P>, /// first row of the loose tickets
    pub loose_from: i32, /// small groups stand in rows
    pub rows: bool }

pub fn line(a: Cell, b: Cell) -> Vec<Cell> {
    let n = (a.0 - b.0).abs().max((a.1 - b.1).abs()); if n == 0 { return vec![a] }
    (0..=n).map(|k| ((2 * (a.0 * (n - k) + b.0 * k) + n).div_euclid(2 * n), (2 * (a.1 * (n - k) + b.1 * k) + n).div_euclid(2 * n))).collect()
}
fn rect(c: Cell, s: Cell, m: Cell) -> impl Iterator<Item = Cell> { (c.1 - m.1..c.1 + s.1 + m.1).flat_map(move |y| (c.0 - m.0..c.0 + s.0 + m.0).map(move |x| (x, y))) }
/// Every node gets cells of its own: big ones and hubs first, the others go to the nearest free place.
fn snap(g: &Graph, p: &[P], s: f64) -> Vec<Cell> {
    let a = g.adj(); let mut o: Vec<usize> = (0..p.len()).collect();
    o.sort_by_key(|&i| { let z = g.nodes[i].size; (std::cmp::Reverse(z.0 * z.1), std::cmp::Reverse(a[i].len()), g.nodes[i].key) });
    let mut used = BTreeSet::new(); let mut out = vec![(0, 0); p.len()];
    for i in o {
        let n = &g.nodes[i]; let (x, y) = (p[i].0 * s - (n.size.0 - 1) as f64 / 2.0, p[i].1 * s / 2.0 - (n.size.1 - 1) as f64 / 2.0);
        let c = ((x + 0.5).floor() as i32, (y + 0.5).floor() as i32); let m = if n.size == (1, 1) { (0, 0) } else if n.size.1 > 1 { (2, 1) } else { (1, 0) };
        let mut best: Option<(f64, Cell)> = None; let mut r = 0i32;
        loop {
            for dy in -r..=r { for dx in -2 * r..=2 * r {
                if dy.abs() != r && dx.abs() < 2 * r - 1 { continue }
                let k = (c.0 + dx, c.1 + dy); let (ex, ey) = (k.0 as f64 - x, 2.0 * (k.1 as f64 - y)); let d = ex * ex + ey * ey;
                if best.is_none_or(|b| d < b.0) && rect(k, n.size, m).all(|k| !used.contains(&k)) { best = Some((d, k)) }
            } }
            if let Some(b) = best && b.0.sqrt() <= 2.0 * r as f64 { break } r += 1;
        }
        let k = best.unwrap().1; used.extend(rect(k, n.size, (0, 0))); out[i] = k;
    }
    out
}
struct Shape { keys: Vec<u32>, cells: Vec<Cell>, ink: BTreeSet<Cell>, lo: Cell, hi: Cell, tickets: usize }
fn shape(g: &Graph, p: &[P], s: f64) -> Shape {
    let cells = snap(g, p, s); let mut ink: BTreeSet<Cell> = cells.iter().zip(&g.nodes).flat_map(|(c, n)| rect(*c, n.size, (0, 0))).collect();
    let end = |i: usize| (cells[i].0 + g.nodes[i].anchor.0, cells[i].1 + g.nodes[i].anchor.1);
    for &(i, j) in &g.edges { ink.extend(line(end(i), end(j))) }
    let f = |c: fn(&Cell) -> i32| (ink.iter().map(c).min().unwrap(), ink.iter().map(c).max().unwrap()); let ((x0, x1), (y0, y1)) = (f(|k| k.0), f(|k| k.1));
    Shape { keys: g.nodes.iter().map(|n| n.key).collect(), cells, ink, lo: (x0, y0), hi: (x1, y1), tickets: g.nodes.len() }
}
/// Places every group on its own, then packs them at the largest scale that fits.
pub fn compose(g: &Graph, w: i32, h: i32, how: How, prev: Option<&Picture>) -> Option<Picture> {
    let (gs, loose) = g.groups(); let subs: Vec<Graph> = gs.iter().map(|c| g.sub(c)).collect();
    let mut places: Vec<Vec<P>> = vec![]; let mut pos = BTreeMap::new();
    for s in &subs {
        let from: Option<Vec<Option<P>>> = prev.map(|q| s.nodes.iter().map(|n| q.pos.get(&n.key).copied()).collect()).filter(|f: &Vec<Option<P>>| f.iter().any(|x| x.is_some()));
        let p = group(s, how, from); for (n, q) in s.nodes.iter().zip(&p) { pos.insert(n.key, *q); } places.push(p);
    }
    let per = (w / 2).max(1); let rows = if !how.loose_rows || loose.is_empty() { (!loose.is_empty()) as i32 } else { (loose.len() as i32 + per - 1) / per + 1 };
    let hh = h - rows;
    // rows cost height: in a low window they would squeeze the largest group into a lump
    for how in [How { rows: how.rows && h >= TALL, ..how }, How { rows: false, ..how }] {
    let mut s = prev.map_or(16.0, |p| (p.scale * 1.1).min(16.0));
    while s > 0.2 && hh > 0 {
        let shapes: Vec<Shape> = subs.iter().zip(&places).map(|(g, p)| shape(g, p, s)).collect();
        if let Some(cell) = pack(&shapes, w, hh, how, prev) {
            let mut pic = Picture { w, h, scale: s, cell, pos, loose_from: h - rows, rows: how.rows };
            for (k, &i) in loose.iter().enumerate() { let k = k as i32; if how.loose_rows { pic.cell.insert(g.nodes[i].key, (2 * (k % per), h - rows + 1 + k / per)); } }
            return Some(pic);
        }
        s *= 0.95;
    }
    }
    None
}
const SMALL: usize = 9;
/// Rows of the picture from which on small groups stand in rows. A guess between the 17 and 25 that were tried.
const TALL: i32 = 20;
fn pack(shapes: &[Shape], w: i32, h: i32, how: How, prev: Option<&Picture>) -> Option<BTreeMap<u32, Cell>> {
    let mut cell = BTreeMap::new(); let mut h = h; let mut big: Vec<&Shape> = shapes.iter().collect();
    if how.rows && shapes.len() > 1 {
        // small groups stand in rows below, oldest first
        let mut small: Vec<&Shape> = shapes[1..].iter().filter(|s| s.tickets <= SMALL).collect(); small.sort_by_key(|s| s.keys[0]);
        big = shapes.iter().enumerate().filter(|(i, s)| *i == 0 || s.tickets > SMALL).map(|x| x.1).collect();
        let mut lines: Vec<(i32, i32, Vec<&Shape>)> = vec![];
        for s in small { let (sw, sh) = (s.hi.0 - s.lo.0 + 1, s.hi.1 - s.lo.1 + 1); if sw > w { return None }
            match lines.last_mut() { Some(l) if l.0 + 3 + sw <= w => { l.0 += 3 + sw; l.1 = l.1.max(sh); l.2.push(s) } _ => lines.push((sw, sh, vec![s])) } }
        for l in lines.iter().rev() { h -= l.1; let mut x = 0; for s in &l.2 { for (k, c) in s.keys.iter().zip(&s.cells) { cell.insert(*k, (c.0 - s.lo.0 + x, c.1 - s.lo.1 + h)); } x += s.hi.0 - s.lo.0 + 4; } h -= 1; }
        if h < 1 { return None }
    }
    let mut used = vec![false; (w * h) as usize];
    for s in big {
        if s.hi.0 - s.lo.0 >= w || s.hi.1 - s.lo.1 >= h { return None }
        let old: Vec<Cell> = prev.map(|q| s.keys.iter().zip(&s.cells).filter_map(|(k, c)| q.cell.get(k).map(|o| (o.0 - c.0, o.1 - c.1))).collect()).unwrap_or_default();
        let want = if old.is_empty() { ((w - 1 - s.lo.0 - s.hi.0) / 2, (h - 1 - s.lo.1 - s.hi.1) / 2) } else { let mut a: Vec<i32> = old.iter().map(|o| o.0).collect(); let mut b: Vec<i32> = old.iter().map(|o| o.1).collect(); a.sort(); b.sort(); (a[a.len() / 2], b[b.len() / 2]) };
        let mut offs: Vec<(i32, Cell)> = vec![];
        for oy in -s.lo.1..h - s.hi.1 { for ox in -s.lo.0..w - s.hi.0 { let (dx, dy) = (ox - want.0, 2 * (oy - want.1)); offs.push((dx * dx + if old.is_empty() { 5 } else { 1 } * dy * dy, (ox, oy))) } }
        offs.sort();
        let (_, o) = offs.into_iter().find(|(_, o)| s.ink.iter().all(|k| !used[((k.1 + o.1) * w + k.0 + o.0) as usize]))?;
        for k in &s.ink { for (x, y) in rect((k.0 + o.0, k.1 + o.1), (1, 1), (2, 1)) { if x >= 0 && x < w && y >= 0 && y < h { used[(y * w + x) as usize] = true } } }
        for (k, c) in s.keys.iter().zip(&s.cells) { cell.insert(*k, (c.0 + o.0, c.1 + o.1)); }
    }
    Some(cell)
}
/// Share of the dots that lie more than two cells away from where they were, in percent.
pub fn moved(a: &Picture, b: &Picture) -> f64 {
    let d: Vec<bool> = a.cell.iter().filter_map(|(k, c)| b.cell.get(k).map(|e| (c.0 - e.0).abs().max((c.1 - e.1).abs()) > 2)).collect();
    100.0 * d.iter().filter(|x| **x).count() as f64 / d.len().max(1) as f64
}

/// The same picture `z` times as large. Dots keep their size, so the room between them grows.
pub fn magnify(g: &Graph, base: &Picture, z: f64) -> BTreeMap<u32, Cell> {
    if z == 1.0 { return base.cell.clone() }
    let round = |x: f64| (x + 0.5).floor() as i32;
    let (gs, loose) = g.groups(); let mut out = BTreeMap::new();
    for ids in &gs {
        let s = g.sub(ids); let p: Vec<P> = s.nodes.iter().map(|n| base.pos[&n.key]).collect(); let n = p.len() as f64;
        // where the middle of the group lies in the whole picture
        let o = s.nodes.iter().zip(&p).fold((0.0, 0.0), |o, (x, p)| { let c = base.cell[&x.key]; (o.0 + (c.0 as f64 + (x.size.0 - 1) as f64 / 2.0 - p.0 * base.scale) / n, o.1 + (c.1 as f64 + (x.size.1 - 1) as f64 / 2.0 - p.1 * base.scale / 2.0) / n) });
        for (x, c) in s.nodes.iter().zip(snap(&s, &p, base.scale * z)) { out.insert(x.key, (c.0 + round(o.0 * z), c.1 + round(o.1 * z))); }
    }
    for i in loose { let k = g.nodes[i].key; let c = base.cell[&k]; out.insert(k, (round(c.0 as f64 * z), round(c.1 as f64 * z))); }
    out
}
