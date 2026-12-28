//! PROTOTYPE, throwaway. Question: what does the Graph look like, and does it show groups and hubs with text characters?
//! Three variants on the same data, switched with Tab or 1 2 3:
//!   A Stars: every ticket is a dot, every link is a line
//!   B Islands: the tickets of a Container stand together under its name, lines only between islands
//!   C Folded: a Container and its sub-tickets are one dot with a title
//! Run: `cargo run`. Text snapshot: `cargo run -- snap 120x36 [keys]` (`<` `>` `^` `v` arrows, `=` Tab).
mod draw;
mod model;
mod place;
mod replay;
use model::*;
use place::*;
use ratatui::{Terminal, backend::TestBackend, crossterm::event::{self, Event, KeyCode, KeyEventKind}, style::{Color, Modifier}};
use std::collections::{BTreeMap, BTreeSet};

/// One switch per open question. The first value is the one it starts with.
pub const SWITCHES: [(char, &str, &[&str]); 15] = [
    ('o', "dots", &["discs", "round", "marks of version 1"]),
    ('l', "lines", &["dotted", "solid", "between open tickets", "of the chosen ticket"]),
    ('b', "strength", &["dim", "faint grey", "full"]),
    ('k', "kinds", &["alike", "by colour", "by pattern"]),
    ('i', "implied links", &["left out", "drawn"]),
    ('c', "closed", &["dim", "dim and small", "only their lines", "hidden"]),
    ('p', "pretended", &["none", "◇ alone", "◇ inside the size"]),
    ('u', "loose tickets", &["rows below", "open ones, rest counted", "only counted"]),
    ('t', "Text links", &["off", "add lines", "move the dots"]),
    ('n', "names", &["A numbers, B C titles", "numbers", "titles", "none"]),
    ('h', "links at hubs", &["long (2.5)", "longer (1.5)", "less long (4)", "equal"]),
    ('m', "turned by", &["age", "largest hub", "outliers", "two largest hubs"]),
    ('f', "small groups", &["in rows if there is height", "around the largest"]),
    ('e', "after a change", &["afresh", "from earlier positions"]),
    ('z', "window", &["whole", "120x36", "100x24", "80x24"]),
];
pub const VARIANTS: [&str; 3] = ["A Stars", "B Islands", "C Folded"];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind { Text, Sub, Dep }
#[derive(Clone, Copy)]
pub struct Link { pub a: u32, pub b: u32, pub kind: Kind, pub implied: bool }
/// What stands in one place: a ticket (A), or a Container with its sub-tickets (B, C).
pub struct Unit { pub lead: u32, pub members: Vec<u32>, pub label: String, pub size: Cell, pub cols: i32, /// columns from one dot to the next
    pub gap: i32 }

#[derive(Default)]
pub struct Scene { pub pic: Option<Picture>, pub units: Vec<Unit>, /// the dot of every ticket that has one
    pub at: BTreeMap<u32, Cell>, pub unit: BTreeMap<u32, u32>, pub links: Vec<Link>, /// links to dots in the picture, and the same if none were hidden
    pub deg: BTreeMap<u32, usize>, pub full: BTreeMap<u32, usize>, pub loose: Vec<u32>, pub groups: usize, pub note: String }

pub struct App {
    pub variant: usize, pub repo: usize, pub set: [usize; 15], pub model: Model, /// how many tickets exist, to go back in time
    pub upto: usize, pub chosen: Option<u32>, pub scene: Scene, pub made_for: Option<Cell>, pub detail: bool, pub moved: Option<f64>, pub bare: bool, pub bar: bool, pub keep: bool,
}
impl App {
    fn new() -> App { let model = Model::load(0); App { variant: 0, repo: 0, set: [0; 15], upto: model.tickets.len(), model, chosen: None, scene: Scene::default(), made_for: None, detail: true, moved: None, bare: false, bar: true, keep: false } }
    pub fn is(&self, key: char) -> usize { self.set[SWITCHES.iter().position(|s| s.0 == key).unwrap()] }
    pub fn numbers(&self) -> Vec<u32> { self.model.tickets.keys().take(self.upto).copied().collect() }
    pub fn how(&self) -> How { How { hub: [2.5, 1.5, 4.0, 0.0][self.is('h')], turn: [Turn::Older, Turn::Hub, Turn::Skew, Turn::HubAxis][self.is('m')], rows: self.is('f') == 0, loose_rows: self.is('u') == 0 } }

    /// Works out the picture for a window of this size.
    pub fn make(&mut self, w: i32, h: i32) {
        let old = std::mem::take(&mut self.scene); let m = &self.model; let there: BTreeSet<u32> = self.numbers().into_iter().collect();
        let mut s = Scene::default(); let has = |a: &u32, b: &u32| there.contains(a) && there.contains(b);
        let needed: BTreeSet<(u32, u32)> = m.needed.iter().copied().collect();
        for (n, t) in &m.tickets { if let Some(p) = t.parent && has(n, &p) { s.links.push(Link { a: p, b: *n, kind: Kind::Sub, implied: false }) } }
        for e in &m.all { if has(&e.0, &e.1) { s.links.push(Link { a: e.0, b: e.1, kind: Kind::Dep, implied: !needed.contains(e) }) } }
        if self.is('t') > 0 { for &(a, b) in &m.text { if a < b && has(&a, &b) { s.links.push(Link { a, b, kind: Kind::Text, implied: false }) } } }
        let hides = self.is('c') == 3; let pick = self.chosen; let shown = |n: &u32| !hides || m.tickets[n].state.open() || Some(*n) == pick;
        let count = |all: bool| { let pairs: BTreeSet<(u32, u32)> = s.links.iter().filter(|l| l.kind != Kind::Text && (!l.implied || self.is('i') == 1) && (all || shown(&l.a) && shown(&l.b))).map(|l| (l.a.min(l.b), l.a.max(l.b))).collect();
            let mut d: BTreeMap<u32, usize> = there.iter().map(|n| (*n, 0)).collect(); for (a, b) in &pairs { *d.get_mut(a).unwrap() += 1; *d.get_mut(b).unwrap() += 1; } d };
        let (full, deg) = (count(true), count(false)); s.full = full; s.deg = deg;
        let contains: BTreeSet<u32> = there.iter().filter_map(|n| m.tickets[n].parent.filter(|p| there.contains(p))).collect();
        for &n in &there { let u = if self.variant == 0 || contains.contains(&n) { n } else { m.tickets[&n].parent.filter(|p| there.contains(p)).unwrap_or(n) }; s.unit.insert(n, u); }
        let edges: BTreeSet<(u32, u32)> = s.links.iter().filter(|l| l.kind != Kind::Text || self.is('t') == 2).map(|l| (s.unit[&l.a], s.unit[&l.b])).filter(|e| e.0 != e.1).map(|e| (e.0.min(e.1), e.0.max(e.1))).collect();
        let linked: BTreeSet<u32> = edges.iter().flat_map(|e| [e.0, e.1]).collect();
        let mut members: BTreeMap<u32, Vec<u32>> = BTreeMap::new(); for (n, u) in &s.unit { members.entry(*u).or_default().push(*n); }
        // names give way if the picture does not fit otherwise
        let wish = self.names_wanted(); let ladder: Vec<(usize, i32)> = if self.variant == 1 { (0..=wish).rev().flat_map(|n| if n == 2 { vec![(2, 2)] } else { vec![(n, 2), (n, 1)] }).collect() } else { (0..=wish).rev().map(|n| (n, 2)).collect() };
        for (names, gap) in ladder {
            s.units.clear(); s.loose.clear(); let mut g = Graph::default();
            for (&lead, list) in &members {
                let mut rest: Vec<u32> = list.iter().copied().filter(|n| *n != lead).collect(); rest.sort_by_key(|n| (m.tickets[n].state, *n));
                let title = &m.tickets[&lead].title; let is_one = rest.is_empty(); let loose = is_one && !linked.contains(&lead);
                let (mut label, mut size, mut anchor, mut cols) = (String::new(), (1, 1), (0, 0), 1);
                match self.variant {
                    0 => { size = draw::dot_size(self.is('o'), s.full[&lead]); anchor = (size.0 / 2, size.1 / 2) }
                    1 if !is_one => {
                        while cols * cols * 5 < rest.len() as i32 * if gap == 2 { 8 } else { 14 } { cols += 1 }
                        let rows = (rest.len() as i32 + cols - 1) / cols; let block = gap * (cols - 1) + 1;
                        label = match names { 2 => draw::clip(&format!("#{lead} {title}"), (block - 2).max(18) as usize), 1 => format!("#{lead}"), _ => String::new() };
                        size = (block.max(label.chars().count() as i32 + 2), rows + 1); anchor = (size.0 / 2, size.1 / 2);
                    }
                    2 if !loose => {
                        label = match names { 2 if !is_one => format!("{} {}", draw::clip(&format!("#{lead} {title}"), 21), rest.len()), 0 => String::new(), _ => format!("#{lead}") };
                        size = (1 + if label.is_empty() { 0 } else { label.chars().count() as i32 + 1 }, 1);
                    }
                    _ => {}
                }
                if loose { s.loose.push(lead); size = (1, 1); anchor = (0, 0); }
                g.nodes.push(Node { key: lead, size, anchor, loose }); s.units.push(Unit { lead, members: rest, label, size, cols, gap });
            }
            let ix: BTreeMap<u32, usize> = g.nodes.iter().enumerate().map(|(i, n)| (n.key, i)).collect();
            g.edges = edges.iter().map(|e| (ix[&e.0], ix[&e.1])).collect(); s.groups = g.groups().0.len();
            let prev = if self.keep { old.pic.as_ref() } else { None };
            s.pic = compose(&g, w, h, self.how(), prev);
            if let Some(p) = &s.pic { if !p.rows && self.is('f') == 0 { s.note = "window too low for rows, small groups around the largest".into() } if names < wish && self.variant > 0 { s.note += ["no room for names", "no room for titles, only numbers"][names].into() } if gap == 1 { s.note += ", dots closer together" } break }
        }
        if let Some(pic) = &s.pic {
            for u in &s.units { let Some(&c) = pic.cell.get(&u.lead) else { continue };
                let a = if self.variant == 0 { (c.0 + u.size.0 / 2, c.1 + u.size.1 / 2) } else { c }; if shown(&u.lead) { s.at.insert(u.lead, a); }
                if self.variant == 1 { for (i, n) in u.members.iter().enumerate() { let i = i as i32; if shown(n) { s.at.insert(*n, (c.0 + u.gap * (i % u.cols), c.1 + 1 + i / u.cols)); } } }
            }
        }
        self.moved = match (&old.pic, &s.pic, self.made_for == Some((w, h))) { (Some(a), Some(b), true) if self.keep || self.moved.is_some() => Some(moved(a, b)), _ => None };
        self.scene = s; self.made_for = Some((w, h)); self.keep = false;
        self.chosen = self.chosen.map(|n| if self.variant == 2 { self.scene.unit.get(&n).copied().unwrap_or(n) } else { n }).filter(|n| self.scene.at.contains_key(n));
    }

    /// 0 none, 1 numbers, 2 titles
    pub fn names_wanted(&self) -> usize { [if self.variant == 0 { 1 } else { 2 }, 1, 2, 0][self.is('n')] }
    /// Tickets with many links, largest first.
    pub fn hubs(&self) -> Vec<u32> { let mut v: Vec<u32> = self.scene.at.keys().copied().collect(); v.sort_by_key(|n| (std::cmp::Reverse(self.scene.deg[n]), *n)); v.truncate(12); v }
    fn arrow(&mut self, dx: i32, dy: i32) {
        let Some(&(x, y)) = self.chosen.and_then(|n| self.scene.at.get(&n)) else { self.chosen = self.hubs().first().copied(); return };
        let best = self.scene.at.iter().filter_map(|(n, c)| { let (ex, ey) = (c.0 - x, 2 * (c.1 - y)); let (along, off) = if dx != 0 { (ex * dx, ey.abs()) } else { (ey * dy, ex.abs()) }; (along > 0 && off <= 2 * along).then_some((along + 2 * off, *n)) }).min();
        if let Some((_, n)) = best { self.chosen = Some(n) }
    }
    fn key(&mut self, k: KeyCode) -> bool {
        if self.is('c') == 3 { self.made_for = None } // the chosen ticket stays in sight
        match k {
            KeyCode::Char('q') => return false,
            KeyCode::Esc => { if self.chosen.is_none() { return false } self.chosen = None }
            KeyCode::Tab => { self.variant = (self.variant + 1) % 3; self.made_for = None }
            KeyCode::BackTab => { self.variant = (self.variant + 2) % 3; self.made_for = None }
            KeyCode::Char(c @ '1'..='3') => { self.variant = c as usize - '1' as usize; self.made_for = None }
            KeyCode::Char('r') => { self.repo = (self.repo + 1) % REPOS.len(); self.model = Model::load(self.repo); if self.is('p') > 0 { self.model.pretend() } self.upto = self.model.tickets.len(); self.chosen = None; self.made_for = None }
            KeyCode::Char('d') => { self.detail = !self.detail; self.made_for = None }
            KeyCode::Char('w') => self.bar = !self.bar,
            KeyCode::Char('0') => { self.set = [0; 15]; self.model = Model::load(self.repo); self.made_for = None }
            KeyCode::Char(c @ ('[' | ']')) => {
                let to = if c == '[' { self.upto.saturating_sub(1).max(2) } else { (self.upto + 1).min(self.model.tickets.len()) };
                if to != self.upto { self.upto = to; let (w, h) = self.made_for.unwrap_or((120, 25)); self.keep = self.is('e') == 1; self.moved = Some(0.0); self.make(w, h); }
            }
            KeyCode::Char(c @ (',' | '.')) => { let v = self.hubs(); if !v.is_empty() { let i = self.chosen.and_then(|n| v.iter().position(|m| *m == n)); self.chosen = Some(v[match (i, c) { (None, _) => 0, (Some(i), '.') => (i + 1) % v.len(), (Some(i), _) => (i + v.len() - 1) % v.len() }]) } }
            KeyCode::Left => self.arrow(-1, 0), KeyCode::Right => self.arrow(1, 0), KeyCode::Up => self.arrow(0, -1), KeyCode::Down => self.arrow(0, 1),
            KeyCode::Char(c) => if let Some(i) = SWITCHES.iter().position(|s| s.0 == c.to_ascii_lowercase()) { let n = SWITCHES[i].2.len(); self.set[i] = (self.set[i] + if c.is_uppercase() { n - 1 } else { 1 }) % n; self.made_for = None; if SWITCHES[i].0 == 'p' { self.model = Model::load(self.repo); if self.set[i] > 0 { self.model.pretend() } } },
            _ => {}
        }
        true
    }
}

fn keys(app: &mut App, w: u16, h: u16, keys: &str) -> ratatui::buffer::Buffer {
    app.bare = true; let mut t = Terminal::new(TestBackend::new(w, h)).unwrap(); t.draw(|f| app.draw(f)).unwrap();
    for c in keys.chars() { app.key(match c { '<' => KeyCode::Left, '>' => KeyCode::Right, '^' => KeyCode::Up, 'v' => KeyCode::Down, '=' => KeyCode::Tab, c => KeyCode::Char(c) }); t.draw(|f| app.draw(f)).unwrap(); }
    t.backend().buffer().clone()
}
fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect(); let mut app = App::new();
    match a.first().map(String::as_str) {
        Some(kind @ ("snap" | "html")) => {
            let (w, h) = a.get(1).and_then(|s| s.split_once('x')).expect("snap WIDTHxHEIGHT [keys]");
            let b = keys(&mut app, w.parse().unwrap(), h.parse().unwrap(), a.get(2).map_or("", String::as_str));
            if kind == "snap" { for y in 0..b.area.height { println!("{}", (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>().trim_end()); } return Ok(()) }
            let css = |c: Color, d: &str| match c { Color::Green => "#4e9a06", Color::Yellow => "#c4a000", Color::Blue => "#5c8fd6", Color::Magenta => "#c07ab8", Color::Cyan => "#06b0b0", Color::Indexed(238) => "#444444", _ => d }.to_string();
            println!("<meta charset=utf-8><body style='margin:0;background:#1e1e1e'><pre style='font:14px/17px Menlo;margin:8px'>");
            for y in 0..b.area.height { println!("{}", (0..b.area.width).map(|x| { let c = &b[(x, y)]; let (mut f, mut g) = (css(c.fg, "#d3d7cf"), css(c.bg, "#1e1e1e")); if c.modifier.contains(Modifier::REVERSED) { std::mem::swap(&mut f, &mut g) }
                format!("<span style='color:{f};background:{g};font-weight:{};opacity:{}'>{}</span>", if c.modifier.contains(Modifier::BOLD) { 700 } else { 400 }, if c.modifier.contains(Modifier::DIM) { 0.5 } else { 1.0 }, c.symbol()) }).collect::<String>()); }
            Ok(())
        }
        Some("replay") => { replay::run(); Ok(()) }
        Some("measure") => { measure(); Ok(()) }
        Some("fuzz") => { // random keys at many sizes, does anything crash?
            std::thread::scope(|t| for w in 0..16u64 { t.spawn(move || { let mut z = w + 1; let mut next = move || { z ^= z << 13; z ^= z >> 7; z ^= z << 17; z };
                for _ in 0..30 { let mut a = App::new(); let (x, y) = ((30 + next() % 150) as u16, (8 + next() % 50) as u16); let k: String = (0..25).map(|_| { let all = "123rrd[[]],.,.<>^v<>^volbkicutnhmfezwp="; all.as_bytes()[(next() % all.len() as u64) as usize] as char }).collect(); a.bar = next() % 2 == 0; let _ = keys(&mut a, x, y, &k); } }); });
            println!("480 sequences of 25 random keys, no crash"); Ok(()) }
        _ => {
            let mut t = ratatui::init();
            let r = loop { if let Err(e) = t.draw(|f| app.draw(f)) { break Err(e) } match event::read() { Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => if !app.key(k.code) { break Ok(()) }, Err(e) => break Err(e), _ => {} } };
            ratatui::restore(); r
        }
    }
}

fn measure() {
    let far = |a: Cell, b: Cell| { let (x, y) = (a.0 - b.0, 2 * (a.1 - b.1)); x * x + y * y };
    println!("## What stands in the picture\n");
    for (w, h) in [(120u16, 36u16), (100, 24), (80, 24)] { for repo in 0..3 { for (v, sw) in [(0, ""), (0, "f"), (1, ""), (2, "")] {
        let mut a = App::new(); while a.repo != repo { a.key(KeyCode::Char('r')); } a.variant = v;
        let b = keys(&mut a, w, h, sw); let s = &a.scene; let Some(pic) = &s.pic else { println!("{w}x{h} {:<12} {} does not fit", REPOS[repo].0, VARIANTS[v]); continue };
        let line = b.content.iter().filter(|c| c.symbol().chars().next().is_some_and(|c| ('\u{2801}'..='\u{28ff}').contains(&c))).count();
        // of the tickets nearest to a sub-ticket, how many belong to the same Container (as many as it has sub-tickets, at most 5)
        let (mut own, mut all) = (0, 0);
        if v < 2 { for (n, c) in &s.at { let Some(p) = a.model.tickets[n].parent else { continue }; let sib = a.model.subs(p); if sib.len() < 4 { continue }
            let mut o: Vec<(i32, u32)> = s.at.iter().filter(|(m, _)| *m != n).map(|(m, d)| (far(*c, *d), *m)).collect(); o.sort(); let k = sib.len().min(5);
            all += k; own += o.iter().take(k).filter(|(_, m)| *m == p || sib.contains(m)).count(); } }
        println!("{w}x{h} {:<12} {:<9} {:<11} {:>3} dots, {:>2} groups, {:>4.1} columns per link, {:>4} of {} cells are line, nearest five from the same Container {} {}", REPOS[repo].0, VARIANTS[v], if sw == "f" || !pic.rows { "around" } else { "rows" }, s.at.len(), s.groups, pic.scale, line, pic.w * pic.h, if all > 0 { format!("{:.0} %", 100.0 * own as f64 / all as f64) } else { "-".into() }, s.note);
    } } }
    println!("\n## The last 30 tickets, one by one: dots that move more than two cells, on average (worst), variant A at 120x36\n");
    let cases = [("as decided (age, rows)", ""), ("largest hub, rows", "m"), ("outliers, rows", "mm"), ("two largest hubs, rows", "mmm"), ("age, around the largest", "f"), ("largest hub, around", "mf"), ("outliers, around", "mmf"), ("two largest hubs, around", "mmmf"), ("from earlier positions, rows", "e"), ("from earlier, around", "ef")];
    println!("{:<28} {:^32} | {:^32} | {:^32}", "", VARIANTS[0], VARIANTS[1], VARIANTS[2]);
    let lines: Vec<String> = std::thread::scope(|t| { let runs: Vec<_> = cases.map(|(name, sw)| t.spawn(move || {
        let mut l = format!("{name:<28}");
        for v in 0..3 { for repo in 0..3 {
            let mut a = App::new(); while a.repo != repo { a.key(KeyCode::Char('r')); } a.variant = v; for c in sw.chars() { a.key(KeyCode::Char(c)); }
            a.upto -= 30; a.make(120, 25); let mut m = vec![]; for _ in 0..30 { a.key(KeyCode::Char(']')); if let Some(x) = a.moved { m.push(x) } }
            l += &if m.len() < 30 { "  no room ".into() } else { format!(" {:>3.0} ({:>3.0})", m.iter().sum::<f64>() / 30.0, m.iter().fold(0.0f64, |a, b| a.max(*b))) };
        } l += "  |" }
        l
    })).into_iter().collect(); runs.into_iter().map(|r| r.join().unwrap()).collect() });
    for l in lines { println!("{l}") }
}
