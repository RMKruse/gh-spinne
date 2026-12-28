//! PROTOTYPE, throwaway. Question: how do you move through the Graph, choose a ticket and read about it?
//! Three ways to move on the same picture, switched with Tab or 1 2 3:
//!   A Compass: an arrow chooses the nearest dot in that direction
//!   B Walk: an arrow follows a line to a linked ticket
//!   C Crosshair: arrows move a crosshair, the dot nearest to it is chosen
//! Run: `cargo run`. Text snapshot: `cargo run -- snap 120x36 [keys]`, where `@30,12;` is a click.
mod draw;
mod model;
mod place;
use model::*;
use place::*;
use ratatui::{Terminal, backend::TestBackend, crossterm::{event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind}, execute, style::Print}, layout::Rect, style::{Color, Modifier}};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// One switch per open question.
pub const SWITCHES: [(char, &str, &[&str]); 17] = [
    ('a', "arrows", &["nearest dot that way", "along a line", "along a line, else nearest", "move a crosshair"]),
    ('b', "opposite arrow", &["goes back", "chooses afresh"]),
    ('v', "visible part", &["follows at the edge", "keeps the choice centred"]),
    ('z', "zoom step", &["x2", "x1.5"]),
    ('n', "names closer up", &["numbers, then titles", "numbers", "only at hubs"]),
    ('i', "neighbours", &["bright", "bright, with numbers", "bright, the rest fades", "all it waits for and frees", "only their lines", "only lines and numbers"]),
    ('p', "area", &["below, as in the Web", "below, an eighth", "on the right", "card beside the dot"]),
    ('u', "nothing chosen", &["what the picture means", "the largest hubs"]),
    ('s', "at the start", &["nothing", "largest hub", "first Ready ticket"]),
    ('m', "a click means", &["nearest dot, up to 3 columns", "only the exact cell", "nearest dot, however far"]),
    ('e', "click on nothing", &["chooses nothing", "changes nothing"]),
    ('d', "click on the chosen dot", &["opens it", "zooms in", "does nothing"]),
    ('w', "wheel", &["zooms at the pointer", "moves the picture", "does nothing"]),
    ('f', "dragging", &["moves the picture", "does nothing"]),
    ('c', "closed", &["dim", "hidden"]),
    ('t', "Text links", &["off", "on"]),
    ('x', "window", &["whole", "120x36", "100x24", "80x24"]),
];
pub const VARIANTS: [&str; 3] = ["A Compass", "B Walk", "C Crosshair"];
/// What each variant starts with, in the order of `SWITCHES`. The last three stay as they are.
const PRESETS: [[usize; 14]; 3] = [
    [0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0],
    [2, 0, 1, 0, 0, 2, 3, 0, 1, 0, 1, 0, 1, 0],
    [3, 0, 0, 1, 0, 1, 2, 1, 2, 2, 1, 1, 0, 0],
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind { Text, Sub, Dep }
#[derive(Clone, Copy)]
pub struct Link { pub a: u32, pub b: u32, pub kind: Kind }

/// The picture at the current zoom.
#[derive(Default)]
pub struct World {
    pub graph: Graph, pub base: Option<Picture>,
    /// the middle of every dot that is shown
    pub at: BTreeMap<u32, Cell>,
    pub size: Cell, pub loose_from: i32, pub z: f64,
    /// links that are drawn
    pub links: Vec<Link>, pub deg: BTreeMap<u32, usize>, pub loose: Vec<u32>, pub groups: usize,
}

pub struct App {
    pub variant: usize, pub repo: usize, pub set: [usize; 17], pub model: Model, pub chosen: Option<u32>,
    /// the arrow that led here and the ticket before
    back: Option<(Cell, u32)>,
    pub world: World, made_for: Option<Cell>, pub zoom: usize, /// top left cell of the visible part
    pub org: Cell, pub cross: Cell, /// where the picture stands on the screen
    pub pic: Rect, /// ticket under every screen cell with a dot or a name
    pub hit: BTreeMap<Cell, u32>,
    pub scroll: usize, pub say: String, pub mouse: bool, pub last: String, press: Option<(Cell, Cell, bool)>, pub bar: bool, pub bare: bool, opened: bool,
}

/// Nearest dot in a direction. A row counts as two columns. `cone`: how far to the side, in steps per step ahead.
pub fn nearest(at: &BTreeMap<u32, Cell>, from: Cell, dir: Cell, cone: f64, side: f64) -> Option<u32> {
    at.iter().filter_map(|(n, c)| { let (along, off) = split(from, *c, dir); (along > 0.0 && off <= cone * along).then_some((along + side * off, *n)) }).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map(|x| x.1)
}
/// The linked dot whose line runs most in that direction.
pub fn along(at: &BTreeMap<u32, Cell>, linked: &BTreeSet<u32>, from: Cell, dir: Cell) -> Option<u32> {
    linked.iter().filter_map(|n| { let (along, off) = split(from, *at.get(n)?, dir); (along > 0.0 && off <= 2.0 * along).then_some((off / along + (along + off) / 200.0, *n)) }).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map(|x| x.1)
}
fn split(from: Cell, to: Cell, dir: Cell) -> (f64, f64) { let (x, y) = ((to.0 - from.0) as f64, 2.0 * (to.1 - from.1) as f64); if dir.0 != 0 { (x * dir.0 as f64, y.abs()) } else { (y * dir.1 as f64, x.abs()) } }
fn far(a: Cell, b: Cell) -> i32 { let (x, y) = (a.0 - b.0, 2 * (a.1 - b.1)); x * x + y * y }

impl App {
    fn new(repo: usize) -> App {
        let mut set = [0; 17]; set[..14].copy_from_slice(&PRESETS[0]);
        App { variant: 0, repo, set, model: Model::load(repo), chosen: None, back: None, world: World::default(), made_for: None, zoom: 0, org: (0, 0), cross: (0, 0), pic: Rect::default(), hit: BTreeMap::new(), scroll: 0, say: String::new(), mouse: true, last: "no click yet".into(), press: None, bar: true, bare: false, opened: false }
    }
    pub fn is(&self, key: char) -> usize { self.set[SWITCHES.iter().position(|s| s.0 == key).unwrap()] }
    pub fn factor(&self) -> f64 { [[1.0, 2.0, 4.0, 8.0], [1.0, 1.5, 2.25, 3.375]][self.is('z')][self.zoom.min(3)] * if self.is('z') == 1 && self.zoom > 3 { [1.5, 2.25][self.zoom.min(5) - 4] } else { 1.0 } }
    fn zooms(&self) -> usize { [2, 4][self.is('z')] }
    pub fn linked(&self, n: u32) -> BTreeSet<u32> { self.world.links.iter().filter_map(|l| if l.a == n { Some(l.b) } else if l.b == n { Some(l.a) } else { None }).collect() }
    /// Tickets with many links, largest first.
    pub fn hubs(&self) -> Vec<u32> { let mut v: Vec<u32> = self.world.at.keys().copied().collect(); v.sort_by_key(|n| (std::cmp::Reverse(self.world.deg[n]), *n)); v.truncate(12); v }

    /// Works out the picture for this many cells.
    pub fn make(&mut self, w: i32, h: i32) {
        if self.made_for == Some((w, h)) { return }
        let m = &self.model; let mut s = World::default(); let needed: BTreeSet<(u32, u32)> = m.needed.iter().copied().collect();
        let mut all: Vec<Link> = vec![]; for (n, t) in &m.tickets { if let Some(p) = t.parent { all.push(Link { a: p, b: *n, kind: Kind::Sub }) } }
        for e in &m.all { all.push(Link { a: e.0, b: e.1, kind: Kind::Dep }) }
        let drawn: Vec<Link> = all.iter().filter(|l| l.kind == Kind::Sub || needed.contains(&(l.a, l.b))).copied().collect();
        let hides = self.is('c') == 1; let pick = self.chosen; let shown = |n: &u32| !hides || m.tickets[n].state.open() || Some(*n) == pick;
        let count = |all: bool| { let pairs: BTreeSet<(u32, u32)> = drawn.iter().filter(|l| all || shown(&l.a) && shown(&l.b)).map(|l| (l.a.min(l.b), l.a.max(l.b))).collect();
            let mut d: BTreeMap<u32, usize> = m.tickets.keys().map(|n| (*n, 0)).collect(); for (a, b) in &pairs { *d.get_mut(a).unwrap() += 1; *d.get_mut(b).unwrap() += 1; } d };
        let full = count(true); s.deg = count(false);
        let edges: BTreeSet<(u32, u32)> = all.iter().map(|l| (l.a.min(l.b), l.a.max(l.b))).collect(); let tied: BTreeSet<u32> = edges.iter().flat_map(|e| [e.0, e.1]).collect();
        for &n in m.tickets.keys() { let size = draw::dot_size(full[&n]); let loose = !tied.contains(&n); if loose { s.loose.push(n) } s.graph.nodes.push(Node { key: n, size, anchor: (size.0 / 2, size.1 / 2), loose }); }
        let ix: BTreeMap<u32, usize> = s.graph.nodes.iter().enumerate().map(|(i, n)| (n.key, i)).collect(); s.graph.edges = edges.iter().map(|e| (ix[&e.0], ix[&e.1])).collect();
        s.groups = s.graph.groups().0.len();
        s.links = drawn; if self.is('t') == 1 { s.links.extend(m.text.iter().filter(|e| e.0 < e.1).map(|e| Link { a: e.0, b: e.1, kind: Kind::Text })) }
        s.links.retain(|l| shown(&l.a) && shown(&l.b));
        s.base = compose(&s.graph, w, h, How { hub: 2.5, turn: Turn::Older, rows: true, loose_rows: true }, None);
        self.world = s; self.made_for = Some((w, h)); self.magnify();
        if !self.opened { self.opened = true; self.start() }
        self.chosen = self.chosen.filter(|n| self.world.at.contains_key(n)); self.follow();
    }
    fn magnify(&mut self) {
        let z = self.factor(); let hides = self.is('c') == 1; let w = &mut self.world; let Some(base) = &w.base else { return };
        let cells = magnify(&w.graph, base, z); w.z = z; w.size = ((base.w as f64 * z) as i32, (base.h as f64 * z) as i32); w.loose_from = (base.loose_from as f64 * z) as i32;
        w.at = w.graph.nodes.iter().filter(|n| !hides || self.model.tickets[&n.key].state.open() || self.chosen == Some(n.key)).map(|n| { let c = cells[&n.key]; (n.key, (c.0 + n.size.0 / 2, c.1 + n.size.1 / 2)) }).collect();
    }
    fn start(&mut self) {
        self.zoom = 0; self.magnify(); self.org = (0, 0); self.back = None; self.scroll = 0;
        self.chosen = match self.is('s') { 0 => None, 1 => self.hubs().first().copied(), _ => self.model.tickets.iter().find(|(_, t)| t.state == State::Ready).map(|(n, _)| *n) }.filter(|n| self.world.at.contains_key(n));
        self.cross = self.chosen.map_or((self.world.size.0 / 2, self.world.size.1 / 2), |n| self.world.at[&n]);
    }

    // ---------- the visible part ----------

    fn clamp(&mut self) {
        let (w, h) = (self.pic.width as i32, self.pic.height as i32); let s = self.world.size;
        let (mx, my) = if self.is('v') == 1 && self.zoom > 0 { (w / 2, h / 2) } else { (0, 0) };
        self.org = (self.org.0.clamp(-mx, (s.0 - w).max(0) + mx), self.org.1.clamp(-my, (s.1 - h).max(0) + my));
    }
    fn focus(&self) -> Option<Cell> { if self.is('a') == 3 { Some(self.cross) } else { self.chosen.and_then(|n| self.world.at.get(&n)).copied() } }
    /// Keeps the chosen dot, or the crosshair, in sight.
    fn follow(&mut self) {
        let (w, h) = (self.pic.width as i32, self.pic.height as i32); let Some(c) = self.focus() else { return self.clamp() };
        if self.is('v') == 1 { self.org = (c.0 - w / 2, c.1 - h / 2) } else {
            let (mx, my) = (w / 8, h / 6);
            self.org.0 = self.org.0.clamp((c.0 + mx + 1 - w).min(c.0 - mx), c.0 - mx); self.org.1 = self.org.1.clamp((c.1 + my + 1 - h).min(c.1 - my), c.1 - my);
        }
        self.clamp();
    }
    /// `at`: the point of the screen that stays where it is, None for the choice or the middle.
    fn zoom(&mut self, closer: bool, at: Option<Cell>) {
        let to = if closer { (self.zoom + 1).min(self.zooms()) } else { self.zoom.saturating_sub(1) }; if to == self.zoom { self.say = if closer { "As close as it gets" } else { "This is the whole picture" }.into(); return }
        let (w, h) = (self.pic.width as i32, self.pic.height as i32); let seen = |c: Cell, o: Cell| c.0 >= o.0 && c.1 >= o.1 && c.0 < o.0 + w && c.1 < o.1 + h;
        if self.world.base.is_none() || self.made_for.is_none() { return } let held = at.is_none().then_some(self.chosen).flatten().filter(|n| self.world.at.get(n).is_some_and(|c| seen(*c, self.org)));
        let old = held.map(|n| self.world.at[&n]).unwrap_or_else(|| { let p = at.unwrap_or((w / 2, h / 2)); (self.org.0 + p.0, self.org.1 + p.1) }); let spot = (old.0 - self.org.0, old.1 - self.org.1);
        let before = self.world.z; self.zoom = to; self.magnify(); let k = self.world.z / before; let by = |c: Cell| ((c.0 as f64 * k).round() as i32, (c.1 as f64 * k).round() as i32);
        let new = held.map(|n| self.world.at[&n]).unwrap_or(by(old)); self.cross = by(self.cross); if let (Some(n), 3) = (self.chosen, self.is('a')) { self.cross = self.world.at[&n] }
        self.org = (new.0 - spot.0, new.1 - spot.1); if self.is('v') == 1 && at.is_none() { self.follow() } self.clamp();
    }
    fn pan(&mut self, dx: i32, dy: i32) { if self.zoom == 0 { self.say = "The whole picture is visible, + goes closer".into() } self.org = (self.org.0 + dx, self.org.1 + dy); self.clamp() }

    // ---------- choosing ----------

    fn choose(&mut self, n: Option<u32>) {
        if n != self.chosen { self.scroll = 0 } self.chosen = n;
        if self.is('c') == 1 { let c = self.made_for.take(); if let Some((w, h)) = c { self.make(w, h) } }
    }
    fn arrow(&mut self, dir: Cell, fast: bool) {
        let rule = self.is('a'); if self.world.base.is_none() { return }
        if rule == 3 {
            let k = if fast { 4 } else { 1 }; let s = self.world.size;
            self.cross = ((self.cross.0 + 2 * k * dir.0).clamp(0, s.0 - 1), (self.cross.1 + k * dir.1).clamp(0, s.1 - 1));
            let n = self.world.at.iter().min_by_key(|(n, c)| (far(**c, self.cross), **n)).map(|x| *x.0); self.choose(n); return self.follow();
        }
        if fast { let (w, h) = (self.pic.width as i32 / 4, self.pic.height as i32 / 4); return self.pan(dir.0 * w, dir.1 * h) }
        let Some((n, &c)) = self.chosen.and_then(|n| Some((n, self.world.at.get(&n)?))) else { let n = self.hubs().first().copied(); self.choose(n); return self.follow() };
        if self.is('b') == 0 && let Some((d, p)) = self.back && (d.0, d.1) == (-dir.0, -dir.1) && self.world.at.contains_key(&p) { self.choose(Some(p)); self.back = Some((dir, n)); return self.follow() }
        let line = || along(&self.world.at, &self.linked(n), c, dir); let near = || nearest(&self.world.at, c, dir, 1.0, 2.0);
        let to = match rule { 0 => near(), 1 => line(), _ => line().or_else(near) };
        match to { Some(t) => { self.choose(Some(t)); self.back = Some((dir, n)) } None => self.say = if rule == 1 { "No line leads that way" } else { "Nothing further that way" }.into() }
        self.follow();
    }
    fn open(&mut self) { self.say = match self.chosen { Some(n) => format!("Here the tool would open #{n} in the Web"), None => "Nothing is chosen".into() } }
    fn click(&mut self, p: Cell) {
        let world = (p.0 + self.org.0, p.1 + self.org.1); let exact = self.hit.get(&p).copied(); let rule = self.is('m');
        let (w, h) = (self.pic.width as i32, self.pic.height as i32);
        let near = self.world.at.iter().filter(|(_, c)| { let (x, y) = (c.0 - self.org.0, c.1 - self.org.1); x >= 0 && y >= 0 && x < w && y < h }).map(|(n, c)| (far(*c, world), *n)).min();
        let n = exact.or(near.filter(|(d, _)| rule == 2 || rule == 0 && *d <= 9).map(|x| x.1));
        self.last += &match (n, exact) { (Some(n), Some(_)) => format!(" on #{n}"), (Some(n), _) => format!(" near #{n}"), _ => " on nothing".into() };
        match n {
            Some(n) if self.chosen == Some(n) => match self.is('d') { 0 => self.open(), 1 => self.zoom(true, Some(p)), _ => {} },
            Some(n) => { self.choose(Some(n)); self.back = None; self.cross = self.world.at[&n] }
            None if self.is('e') == 0 => self.choose(None),
            None => {}
        }
    }
    fn mouse(&mut self, e: MouseEvent) {
        let inside = e.column >= self.pic.x && e.row >= self.pic.y && e.column < self.pic.right() && e.row < self.pic.bottom(); let p = (e.column as i32 - self.pic.x as i32, e.row as i32 - self.pic.y as i32);
        self.say.clear(); let drags = self.is('f') == 0;
        match e.kind {
            MouseEventKind::Down(MouseButton::Left) => { self.last = format!("click at {},{}", e.column, e.row); if !inside { self.last += " outside the picture"; return } if drags { self.press = Some((p, self.org, false)) } else { self.click(p) } }
            MouseEventKind::Drag(MouseButton::Left) => if let Some((from, org, _)) = self.press && drags && from != p { self.press = Some((from, org, true)); self.last = "dragging".into(); self.org = org; self.pan(from.0 - p.0, from.1 - p.1) },
            MouseEventKind::Up(MouseButton::Left) => if let Some((from, _, moved)) = self.press.take() && !moved { self.click(from) },
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => { let up = e.kind == MouseEventKind::ScrollUp; self.last = format!("wheel {} at {},{}", if up { "up" } else { "down" }, e.column, e.row);
                if !inside { self.scroll = if up { self.scroll.saturating_sub(1) } else { self.scroll + 1 }; return }
                match self.is('w') { 0 => self.zoom(up, Some(p)), 1 => self.pan(0, if up { -2 } else { 2 }), _ => {} } }
            _ => self.last = format!("{:?} at {},{}", e.kind, e.column, e.row),
        }
    }
    fn preset(&mut self, v: usize) { self.variant = v; self.set[..14].copy_from_slice(&PRESETS[v]); self.chosen = None; self.opened = false; self.made_for = None }
    fn key(&mut self, k: KeyCode, shift: bool) -> bool {
        self.say.clear();
        match k {
            KeyCode::Char('q') => return false,
            KeyCode::Esc => { self.choose(None); self.back = None }
            KeyCode::Tab => self.preset((self.variant + 1) % 3), KeyCode::BackTab => self.preset((self.variant + 2) % 3),
            KeyCode::Char(c @ '1'..='3') => self.preset(c as usize - '1' as usize),
            KeyCode::Char('r') => { self.repo = (self.repo + 1) % REPOS.len(); self.model = Model::load(self.repo); self.chosen = None; self.opened = false; self.made_for = None }
            KeyCode::Char('0') => { self.set[14..].fill(0); self.preset(self.variant) }
            KeyCode::Char('o') => self.bar = !self.bar,
            KeyCode::Char('y') => self.mouse = !self.mouse,
            KeyCode::Char('+' | '=') => self.zoom(true, None), KeyCode::Char('-') => self.zoom(false, None),
            KeyCode::Char(c @ (',' | '.')) => { let v = self.hubs(); if !v.is_empty() { let i = self.chosen.and_then(|n| v.iter().position(|m| *m == n)); let n = v[match (i, c) { (None, _) => 0, (Some(i), '.') => (i + 1) % v.len(), (Some(i), _) => (i + v.len() - 1) % v.len() }]; self.choose(Some(n)); self.back = None; self.cross = self.world.at[&n]; self.follow() } }
            KeyCode::Enter => self.open(),
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(3), KeyCode::PageDown => self.scroll += 3,
            KeyCode::Left => self.arrow((-1, 0), shift), KeyCode::Right => self.arrow((1, 0), shift), KeyCode::Up => self.arrow((0, -1), shift), KeyCode::Down => self.arrow((0, 1), shift),
            KeyCode::Char('h' | 'H') => self.arrow((-1, 0), k == KeyCode::Char('H')), KeyCode::Char('l' | 'L') => self.arrow((1, 0), k == KeyCode::Char('L')),
            KeyCode::Char('k' | 'K') => self.arrow((0, -1), k == KeyCode::Char('K')), KeyCode::Char('j' | 'J') => self.arrow((0, 1), k == KeyCode::Char('J')),
            KeyCode::Char(c) => if let Some(i) = SWITCHES.iter().position(|s| s.0 == c.to_ascii_lowercase()) {
                let n = SWITCHES[i].2.len(); self.set[i] = (self.set[i] + if c.is_uppercase() { n - 1 } else { 1 }) % n; self.zoom = self.zoom.min(self.zooms());
                if c.to_ascii_lowercase() == 's' { self.opened = false } if let Some(n) = self.chosen && let Some(c) = self.world.at.get(&n) { self.cross = *c } self.made_for = None },
            _ => {}
        }
        true
    }
}

fn play(app: &mut App, w: u16, h: u16, keys: &str) -> ratatui::buffer::Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap(); t.draw(|f| app.draw(f)).unwrap(); let mut c = keys.chars();
    while let Some(k) = c.next() {
        if k == '@' { let s: String = c.by_ref().take_while(|c| *c != ';').collect(); let (x, y) = s.split_once(',').unwrap(); for kind in [MouseEventKind::Down(MouseButton::Left), MouseEventKind::Up(MouseButton::Left)] { app.mouse(MouseEvent { kind, column: x.parse().unwrap(), row: y.parse().unwrap(), modifiers: KeyModifiers::NONE }) } }
        else { app.key(match k { '\n' => KeyCode::Enter, '!' => KeyCode::Esc, '~' => KeyCode::PageDown, k => KeyCode::Char(k) }, false); }
        t.draw(|f| app.draw(f)).unwrap();
    }
    t.backend().buffer().clone()
}
/// Asks for clicks, and for movement while a button is held if dragging is on. `crossterm` alone would ask for every movement.
fn ask(on: Option<bool>) { let _ = execute!(std::io::stdout(), Print(match on { Some(true) => "\x1b[?1000l\x1b[?1002h\x1b[?1006h", Some(false) => "\x1b[?1002l\x1b[?1000h\x1b[?1006h", None => "\x1b[?1006l\x1b[?1002l\x1b[?1000l" })); }

fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect(); let mut app = App::new(0);
    match a.first().map(String::as_str) {
        Some(kind @ ("snap" | "html")) => {
            let (w, h) = a.get(1).and_then(|s| s.split_once('x')).expect("snap WIDTHxHEIGHT [keys]"); app.bare = true;
            let b = play(&mut app, w.parse().unwrap(), h.parse().unwrap(), a.get(2).map_or("", String::as_str));
            if kind == "snap" { for y in 0..b.area.height { println!("{}", (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>().trim_end()); } return Ok(()) }
            let css = |c: Color, d: &str| match c { Color::Green => "#4e9a06", Color::Yellow => "#c4a000", Color::Blue => "#5c8fd6", Color::Magenta => "#c07ab8", Color::Cyan => "#06b0b0", _ => d }.to_string();
            println!("<meta charset=utf-8><body style='margin:0;background:#1e1e1e'><pre style='font:14px/17px Menlo;margin:8px'>");
            for y in 0..b.area.height { println!("{}", (0..b.area.width).map(|x| { let c = &b[(x, y)]; let (mut f, mut g) = (css(c.fg, "#d3d7cf"), css(c.bg, "#1e1e1e")); if c.modifier.contains(Modifier::REVERSED) { std::mem::swap(&mut f, &mut g) }
                format!("<span style='color:{f};background:{g};font-weight:{};opacity:{}'>{}</span>", if c.modifier.contains(Modifier::BOLD) { 700 } else { 400 }, if c.modifier.contains(Modifier::DIM) { 0.5 } else { 1.0 }, c.symbol()) }).collect::<String>()); }
            Ok(())
        }
        Some("measure") => { measure(); Ok(()) }
        Some("fuzz") => { // random keys, clicks, wheel and drags at many sizes, does anything crash?
            std::thread::scope(|t| for w in 0..16u64 { t.spawn(move || { let mut z = w * 7919 + 1; let mut next = move || { z ^= z << 13; z ^= z >> 7; z ^= z << 17; z };
                for _ in 0..30 {
                    let mut a = App::new((next() % 4) as usize); let (x, y) = ((30 + next() % 170) as u16, (8 + next() % 60) as u16); a.bar = next() % 2 == 0; let mut t = Terminal::new(TestBackend::new(x, y)).unwrap(); t.draw(|f| a.draw(f)).unwrap();
                    for _ in 0..80 {
                        if next() % 3 == 0 { let kind = [MouseEventKind::Down(MouseButton::Left), MouseEventKind::Up(MouseButton::Left), MouseEventKind::Drag(MouseButton::Left), MouseEventKind::ScrollUp, MouseEventKind::ScrollDown, MouseEventKind::Down(MouseButton::Right)][(next() % 6) as usize]; a.mouse(MouseEvent { kind, column: (next() % 65536) as u16 % if next() % 9 == 0 { 65535 } else { x }, row: (next() % y as u64) as u16, modifiers: KeyModifiers::NONE }) }
                        else { let all = "123r++++--,.,.hjklhjklhjklHJKLabvznipusmedwfctx!~0o"; let k = all.as_bytes()[(next() % all.len() as u64) as usize] as char; a.key(match k { '!' => KeyCode::Esc, '~' => KeyCode::PageDown, k => KeyCode::Char(k) }, false); }
                        t.draw(|f| a.draw(f)).unwrap();
                    } } }); });
            println!("480 sequences of 80 random keys and mouse events, no crash"); Ok(()) }
        _ => {
            let mut t = ratatui::init(); let hook = std::panic::take_hook(); std::panic::set_hook(Box::new(move |i| { ask(None); hook(i) }));
            let mut asked = None;
            let r = loop {
                let want = app.mouse.then_some(app.is('f') == 0); if asked != Some(want) { ask(None); if want.is_some() { ask(want) } asked = Some(want) }
                if let Err(e) = t.draw(|f| app.draw(f)) { break Err(e) }
                match event::read() { Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => if !app.key(k.code, k.modifiers.contains(KeyModifiers::SHIFT)) { break Ok(()) }, Ok(Event::Mouse(m)) => app.mouse(m), Err(e) => break Err(e), _ => {} }
            };
            ask(None); ratatui::restore(); r
        }
    }
}

fn measure() {
    const DIRS: [Cell; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    println!("From every ticket to every other one with arrows alone, whole picture\n");
    println!("{:<34} {:<8} {:<12} {:>9} {:>12} {:>8} {:>7} {:>10}", "arrow", "window", "repository", "reached", "never found", "presses", "worst", "and back");
    type Rule = (&'static str, Box<dyn Fn(&App, u32, Cell) -> Option<u32>>);
    let near = |cone: f64, side: f64| move |a: &App, n: u32, d: Cell| nearest(&a.world.at, a.world.at[&n], d, cone, side);
    let rules: Vec<Rule> = vec![
        ("nearest, 45 degrees", Box::new(near(1.0, 2.0))), ("nearest, 63 degrees", Box::new(near(2.0, 2.0))), ("nearest, 63 degrees, side counts 1", Box::new(near(2.0, 1.0))), ("nearest, 76 degrees", Box::new(near(4.0, 2.0))), ("nearest, everything ahead", Box::new(near(1e9, 2.0))),
        ("along a line", Box::new(|a, n, d| along(&a.world.at, &a.linked(n), a.world.at[&n], d))),
        ("along a line, else nearest", Box::new(move |a, n, d| along(&a.world.at, &a.linked(n), a.world.at[&n], d).or_else(|| near(1.0, 2.0)(a, n, d)))),
    ];
    for (name, rule) in &rules { for (w, h) in [(120u16, 36u16), (80, 24)] { for repo in 0..3 {
        let mut a = App::new(repo); a.bare = true; play(&mut a, w, h, "");
        let next: BTreeMap<u32, Vec<u32>> = a.world.at.keys().map(|&n| (n, DIRS.iter().filter_map(|d| rule(&a, n, *d)).collect())).collect();
        let (mut pairs, mut sum, mut worst) = (0usize, 0usize, 0usize); let mut found: BTreeSet<u32> = BTreeSet::new();
        for &s in next.keys() { let mut d = BTreeMap::from([(s, 0usize)]); let mut q = VecDeque::from([s]); while let Some(n) = q.pop_front() { for m in &next[&n] { if !d.contains_key(m) { d.insert(*m, d[&n] + 1); q.push_back(*m) } } } pairs += d.len() - 1; sum += d.values().sum::<usize>(); worst = worst.max(*d.values().max().unwrap()); found.extend(d.keys().filter(|n| **n != s)); }
        let (mut back, mut all) = (0, 0); for &n in next.keys() { for d in DIRS { if let Some(m) = rule(&a, n, d) { all += 1; back += (rule(&a, m, (-d.0, -d.1)) == Some(n)) as usize } } }
        let n = next.len(); println!("{name:<34} {:<8} {:<12} {:>7.1} % {:>5} of {n:<3} {:>8.1} {worst:>7} {:>8.0} %", format!("{w}x{h}"), REPOS[repo].0, 100.0 * pairs as f64 / (n * (n - 1)) as f64, n - found.len(), sum as f64 / pairs.max(1) as f64, 100.0 * back as f64 / all as f64);
    } } }
    for (w, h) in [(120u16, 36u16), (80, 24)] { for repo in 0..3 {
        let mut a = App::new(repo); a.bare = true; play(&mut a, w, h, ""); let at = &a.world.at; let n = at.len();
        let won: BTreeSet<u32> = (0..a.world.size.1).flat_map(|y| (0..a.world.size.0 / 2).map(move |x| (2 * x, y))).filter_map(|p| at.iter().min_by_key(|(n, c)| (far(**c, p), **n)).map(|x| *x.0)).collect();
        let steps: Vec<i32> = at.values().flat_map(|c| at.values().map(move |e| (c.0 - e.0).abs() / 2 + (c.1 - e.1).abs())).collect();
        println!("{:<34} {:<8} {:<12} {:>9} {:>5} of {n:<3} {:>8.1} {:>7}", "crosshair, 2 columns or 1 row", format!("{w}x{h}"), REPOS[repo].0, "", n - won.len(), steps.iter().sum::<i32>() as f64 / (n * (n - 1)) as f64, steps.iter().max().unwrap());
    } }
    println!("\nNames in the picture around the largest hub, by zoom\n");
    for (w, h) in [(120u16, 36u16), (80, 24)] { for repo in 0..3 { for z in 0..3 {
        let mut a = App::new(repo); a.bare = true; play(&mut a, w, h, &format!(".{}", "+".repeat(z))); let seen: BTreeSet<u32> = a.world.at.iter().filter(|(_, c)| { let (x, y) = (c.0 - a.org.0, c.1 - a.org.1); x >= 0 && y >= 0 && x < a.pic.width as i32 && y < a.pic.height as i32 }).map(|x| *x.0).collect();
        let mut cells: BTreeMap<u32, usize> = BTreeMap::new(); for n in a.hit.values() { *cells.entry(*n).or_default() += 1 }
        let named = seen.iter().filter(|n| cells.get(n).copied().unwrap_or(0) as i32 > draw::dot_size(a.world.deg[n]).0 * draw::dot_size(a.world.deg[n]).1).count(); let cellmates = { let mut v: Vec<Cell> = a.world.at.values().copied().collect(); let l = v.len(); v.sort(); v.dedup(); l - v.len() };
        println!("{:<8} {:<12} x{:<4} {:>3} of {} dots visible, {:>3} with a name, {} share a cell", format!("{w}x{h}"), REPOS[repo].0, a.factor(), seen.len(), a.world.at.len(), named, cellmates);
    } } }
}
