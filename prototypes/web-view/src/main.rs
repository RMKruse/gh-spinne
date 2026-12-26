//! PROTOTYPE, throwaway. Question: what does the Web view look like, and how do you move through it?
//! Three variants on the same data, switched with Tab or 1 2 3:
//!   A Compass: a fixed side for each kind of link, titles visible, one step around the centre
//!   B Number web: boxes with numbers only, several steps, titles in the detail area
//!   C Outline: no drawn links. One list from top to bottom, neighbours unfold in place
//! Run: `cargo run`. Text snapshot: `cargo run -- snap 120x40 [keys]`, for example `snap 120x40 2n=`
//! (`=` Enter, `-` Backspace, `<` `>` `^` `j` arrows).
mod model;
mod paint;
use model::*;
use paint::PLine;
use ratatui::{
    Frame, Terminal, backend::TestBackend, buffer::Buffer, crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Constraint, Layout, Rect}, style::{Color, Modifier, Style}, text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Widget, Wrap},
};
use std::collections::{BTreeMap, BTreeSet};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const DIM: Color = Color::DarkGray;
const BLOCKER: Color = Color::Magenta;
const FREED: Color = Color::Cyan;
const PART: Color = Color::Blue;

const VARIANTS: [&str; 3] = ["A Compass", "B Number web", "C Outline"];
const STEPS: [[&str; 3]; 3] = [["1", "1, with a count beyond", "2, the second as numbers"], ["1", "2", "3"], ["1", "1, with a count beyond", "2 unfolded"]];
const CLOSED: [&str; 3] = ["dimmed, below the open ones", "folded to a count", "hidden"];
const LINKS: [&str; 2] = ["needed only", "all"];
const TEXT: [&str; 3] = ["shown", "a count", "off"];
const MOVE: [[&str; 2]; 3] = [["Enter", "same arrow again"], ["Enter", "at once"], ["Enter", "Enter"]];
const SLIDE: [&str; 2] = ["jumps", "slides"];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Side { Centre, Up, Left, Right, Subs, Text }

/// The neighbours on one side of a ticket.
#[derive(Default)]
struct Group { shown: Vec<u32>, open: usize, closed: usize, implied: usize }

struct Row { ticket: Option<u32>, side: Side, path: Vec<u32>, line: Line<'static> }

struct Boxes { at: BTreeMap<u32, Rect>, routes: Vec<(u32, u32, Vec<(i32, i32)>)> }

struct App {
    variant: usize, repo: usize, steps: usize, closed: usize, links: usize, text: usize, walk: usize, slide: usize, detail: bool,
    model: Model, centre: u32, sel: u32, side: Side, trail: Vec<u32>, example: Option<usize>,
    find: Option<(String, usize)>, unfolded: BTreeSet<Vec<u32>>, row: usize, boxes: Boxes, cols: std::cell::Cell<usize>, moved: (i32, i32),
}

impl App {
    fn new() -> App {
        let model = Model::load(0);
        let c = model.examples()[0].1;
        let mut a = App { variant: 0, repo: 0, steps: 1, closed: 0, links: 0, text: 0, walk: 0, slide: 0, detail: true, model, centre: c, sel: c, side: Side::Centre, trail: vec![], example: Some(0),
            find: None, unfolded: BTreeSet::new(), row: 0, boxes: Boxes { at: BTreeMap::new(), routes: vec![] }, cols: 1.into(), moved: (0, 0) };
        a.settle();
        a
    }

    // ---------- links ----------

    fn group(&self, c: u32, side: Side) -> Group {
        let m = &self.model;
        let ends = |l: &[(u32, u32)]| -> Vec<u32> { if side == Side::Left { l.iter().filter(|e| e.1 == c).map(|e| e.0).collect() } else { l.iter().filter(|e| e.0 == c).map(|e| e.1).collect() } };
        let (mut v, implied) = match side {
            Side::Centre => (vec![], 0),
            Side::Up => (m.tickets[&c].parent.into_iter().collect(), 0),
            Side::Left | Side::Right => { let all = ends(&m.all); if self.links == 1 { (all, 0) } else { let k = ends(&m.needed); let n = all.len() - k.len(); (k, n) } }
            Side::Subs => (m.subs(c), 0),
            Side::Text => (m.texts(c), 0),
        };
        v.sort_by_key(|n| (m.tickets[n].state, *n));
        let open = v.iter().filter(|n| m.tickets[n].state.open()).count();
        let closed = v.len() - open;
        if side != Side::Up && self.closed > 0 { v.truncate(open); }
        if side == Side::Text && self.text > 0 { v.clear(); }
        Group { shown: v, open, closed, implied }
    }
    fn head(&self, side: Side, g: &Group) -> Option<Line<'static>> {
        if g.open + g.closed == 0 || (side == Side::Text && self.text == 2) { return None; }
        let (name, c) = match side { Side::Left => ("Waits for", BLOCKER), Side::Right => ("Frees", FREED), Side::Subs => ("Contains", PART), Side::Text => ("Text links", DIM), _ => ("Part of", PART) };
        if g.open == 0 && self.closed == 2 { return None; }
        let mut s = vec![Span::styled(if g.open == 0 { format!("{name} {}, all closed", g.closed) } else { format!("{name} {}", g.open) }, Style::new().fg(if g.open == 0 { DIM } else { c }).bold())];
        if g.open > 0 && g.closed > 0 && self.closed < 2 { s.push(Span::styled(format!(" · {} closed", g.closed), Style::new().fg(DIM))); }
        if g.implied > 0 { s.push(Span::styled(format!(" · {} implied", g.implied), Style::new().fg(DIM))); }
        Some(Line::from(s))
    }
    /// What lies beyond a neighbour in the same direction.
    fn beyond(&self, n: u32, side: Side) -> Vec<u32> { if matches!(side, Side::Left | Side::Right | Side::Subs) { self.group(n, side).shown } else { vec![] } }

    // ---------- moving ----------

    fn settle(&mut self) { self.sel = self.centre; self.side = Side::Centre; self.unfolded.clear(); if self.variant == 1 { self.layout_boxes(); } self.row = self.rows(80).iter().position(|r| r.side == Side::Centre).unwrap_or(0); }
    fn go_to(&mut self, n: u32) {
        if n == self.centre { self.settle(); return; }
        self.moved = match self.side { Side::Left => (1, 0), Side::Right => (-1, 0), Side::Up => (0, 1), Side::Subs | Side::Text => (0, -1), Side::Centre => (0, 0) };
        self.trail.push(self.centre); self.centre = n; self.example = None; self.settle();
    }
    fn back(&mut self) { if let Some(n) = self.trail.pop() { let from = self.centre; self.centre = n; self.settle(); self.point_at(from); self.moved = match self.side { Side::Left => (-1, 0), Side::Right => (1, 0), Side::Up => (0, -1), Side::Centre => (0, 0), _ => (0, 1) }; } }
    /// Selects a neighbour of the centre if it is there.
    fn point_at(&mut self, n: u32) {
        for s in [Side::Left, Side::Right, Side::Up, Side::Subs, Side::Text] { if self.group(self.centre, s).shown.contains(&n) { self.sel = n; self.side = s; break; } }
        if let Some(i) = self.rows(80).iter().position(|r| r.ticket == Some(self.sel) && r.side == self.side) { self.row = i; }
    }
    fn first(&mut self, s: Side) -> bool { if let Some(n) = self.group(self.centre, s).shown.first() { self.sel = *n; self.side = s; true } else { false } }

    fn arrow(&mut self, dx: i32, dy: i32) {
        match self.variant { 0 => self.arrow_compass(dx, dy), 1 => self.arrow_boxes(dx, dy), _ => self.arrow_outline(dx, dy) }
    }
    fn arrow_compass(&mut self, dx: i32, dy: i32) {
        let list = self.group(self.centre, self.side).shown;
        let i = list.iter().position(|n| *n == self.sel).unwrap_or(0) as i32;
        let walk = |a: &mut App| if a.walk == 1 { let s = a.side; let n = a.sel; a.go_to(n); a.first(s); };
        let centre = |a: &mut App| { a.sel = a.centre; a.side = Side::Centre; };
        match self.side {
            Side::Centre => { let _ = if dx < 0 { self.first(Side::Left) } else if dx > 0 { self.first(Side::Right) } else if dy < 0 { self.first(Side::Up) } else { self.first(Side::Subs) || self.first(Side::Text) }; }
            Side::Up => if dy < 0 { walk(self) } else if dy > 0 { centre(self) } else { let _ = self.first(if dx < 0 { Side::Left } else { Side::Right }); },
            Side::Left | Side::Right => {
                let out = if self.side == Side::Left { -1 } else { 1 };
                if dx == out { walk(self) } else if dx == -out { centre(self) } else { self.sel = list[(i + dy).clamp(0, list.len() as i32 - 1) as usize]; }
            }
            Side::Subs | Side::Text => {
                let cols = self.cols.get() as i32;
                let j = i + dx + dy * cols;
                if dy < 0 && j < 0 { centre(self) }
                else if dx > 0 && (i % cols == cols - 1 || j as usize >= list.len()) { if self.side == Side::Subs { self.first(Side::Text); } }
                else if dx < 0 && i % cols == 0 { if self.side == Side::Text { self.first(Side::Subs); } }
                else if j < list.len() as i32 { self.sel = list[j as usize]; }
                else if dy > 0 && i / cols < (list.len() as i32 - 1) / cols { self.sel = *list.last().unwrap(); }
            }
        }
    }
    fn arrow_boxes(&mut self, dx: i32, dy: i32) {
        let b = &self.boxes.at;
        if let Some(r) = b.get(&self.sel).filter(|_| matches!(self.side, Side::Centre | Side::Left | Side::Right)) {
            let at = |r: &Rect| (r.x as i32 + r.width as i32 / 2, r.y as i32);
            let (x, y) = at(r);
            let linked: BTreeSet<u32> = self.boxes.routes.iter().filter_map(|(a, z, _)| if dx > 0 && *a == self.sel { Some(*z) } else if dx < 0 && *z == self.sel { Some(*a) } else { None }).collect();
            let best = b.iter().filter(|(n, r)| { let p = at(r); if dx != 0 { linked.contains(n) } else { (p.1 - y) * dy > 0 && (p.0 - x).abs() <= 3 } })
                .min_by_key(|(_, r)| { let p = at(r); if dx != 0 { ((p.0 - x).abs(), (p.1 - y).abs()) } else { (0, (p.1 - y).abs()) } }).map(|e| *e.0);
            if let Some(n) = best { let cx = at(&b[&self.centre]).0; let nx = at(&b[&n]).0; self.sel = n; self.side = if n == self.centre { Side::Centre } else if nx < cx { Side::Left } else { Side::Right }; if self.walk == 1 { self.go_to(n); } return; }
            if dy < 0 { self.first(Side::Up); } else if dy > 0 { let _ = self.first(Side::Subs) || self.first(Side::Text); }
            return;
        }
        let list = self.group(self.centre, self.side).shown;
        if list.is_empty() { return self.settle(); }
        let i = list.iter().position(|n| *n == self.sel).unwrap_or(0) as i32;
        if dx != 0 { self.sel = list[(i + dx).clamp(0, list.len() as i32 - 1) as usize]; return; }
        let home = |a: &mut App| { a.sel = a.centre; a.side = Side::Centre; };
        match (self.side, dy) { (Side::Up, 1) | (Side::Subs, -1) => home(self), (Side::Text, -1) => if !self.first(Side::Subs) { home(self) }, (Side::Subs, 1) => { self.first(Side::Text); } _ => {} }
    }
    fn arrow_outline(&mut self, dx: i32, dy: i32) {
        let rows = self.rows(80);
        if dy != 0 {
            let mut i = self.row as i32 + dy;
            while i >= 0 && (i as usize) < rows.len() { if rows[i as usize].ticket.is_some() { self.row = i as usize; break; } i += dy; }
        } else {
            let p = rows[self.row].path.clone();
            if p.is_empty() { return; }
            if dx > 0 { self.unfolded.insert(p); }
            else if !self.unfolded.remove(&p) { let up = p[..p.len() - 1].to_vec(); if let Some(i) = rows.iter().position(|r| !up.is_empty() && r.path == up) { self.row = i; } }
        }
        let rows = self.rows(80);
        self.sel = rows[self.row].ticket.unwrap_or(self.centre); self.side = rows[self.row].side;
    }

    fn matches(&self, q: &str) -> Vec<u32> {
        let q = q.to_lowercase();
        let mut v: Vec<u32> = self.model.tickets.iter().filter(|(n, t)| { let s = format!("#{n} {}", t.title.to_lowercase()); q.split_whitespace().all(|w| s.contains(w)) }).map(|e| *e.0).collect();
        v.sort_by_key(|n| (n.to_string() != q.trim_start_matches('#'), !self.model.tickets[n].state.open(), *n));
        v
    }

    fn key(&mut self, k: KeyCode) -> bool {
        self.moved = (0, 0);
        if let Some((mut q, mut i)) = self.find.take() {
            match k {
                KeyCode::Esc => return true,
                KeyCode::Enter => { if let Some(n) = self.matches(&q).get(i) { self.side = Side::Centre; self.go_to(*n); } return true; }
                KeyCode::Backspace => { q.pop(); i = 0; }
                KeyCode::Down => i = (i + 1).min(self.matches(&q).len().saturating_sub(1)), KeyCode::Up => i = i.saturating_sub(1),
                KeyCode::Char(c) => { q.push(c); i = 0; }
                _ => {}
            }
            self.find = Some((q, i));
            return true;
        }
        let step = |x: &mut usize, n: usize| *x = (*x + 1) % n;
        let before = (self.sel, self.side);
        match k {
            KeyCode::Char('q') | KeyCode::Esc => return false,
            KeyCode::Tab => step(&mut self.variant, 3),
            KeyCode::BackTab => self.variant = (self.variant + 2) % 3,
            KeyCode::Char(c @ '1'..='3') => self.variant = c as usize - '1' as usize,
            KeyCode::Char('s') => step(&mut self.steps, 3),
            KeyCode::Char('x') => step(&mut self.closed, 3),
            KeyCode::Char('l') => step(&mut self.links, 2),
            KeyCode::Char('t') => step(&mut self.text, 3),
            KeyCode::Char('v') => step(&mut self.walk, 2),
            KeyCode::Char('a') => step(&mut self.slide, 2),
            KeyCode::Char('d') => self.detail = !self.detail,
            KeyCode::Char('/') => self.find = Some((String::new(), 0)),
            KeyCode::Char('n') => { let e = self.model.examples(); let i = self.example.map_or(0, |i| (i + 1) % e.len()); self.side = Side::Centre; self.go_to(e[i].1); self.example = Some(i); }
            KeyCode::Char('r') => { step(&mut self.repo, 4); self.model = Model::load(self.repo); self.trail.clear(); self.example = Some(0); self.centre = self.model.examples()[0].1; self.settle(); }
            KeyCode::Enter => { let n = self.sel; self.go_to(n); }
            KeyCode::Backspace => self.back(),
            KeyCode::Up | KeyCode::Char('k') => self.arrow(0, -1), KeyCode::Down | KeyCode::Char('j') => self.arrow(0, 1),
            KeyCode::Left => self.arrow(-1, 0), KeyCode::Right => self.arrow(1, 0),
            KeyCode::Char('g') => self.settle(),
            _ => {}
        }
        // a switch may have removed what was selected
        if matches!(k, KeyCode::Tab | KeyCode::BackTab | KeyCode::Char('1'..='3' | 's' | 'x' | 'l' | 't')) { self.settle(); self.point_at(before.0); }
        true
    }

    // ---------- shared pieces ----------

    fn colour(&self, n: u32) -> Style {
        Style::new().fg(match self.model.tickets[&n].state { State::Ready => Color::Green, State::Progress => Color::Yellow, State::Blocked => Color::Gray, State::Container => PART, _ => DIM })
    }
    fn is_sel(&self, n: u32, side: Side) -> bool { self.find.is_none() && self.sel == n && self.side == side }
    /// `● #106 Title ↩`, at most `w` columns.
    fn cell(&self, n: u32, w: usize, side: Side) -> Vec<Span<'static>> {
        let t = &self.model.tickets[&n];
        let (num, came) = (format!("#{n} "), if self.trail.last() == Some(&n) { " ↩" } else { "" });
        let base = if t.state.open() { Style::new() } else { Style::new().fg(DIM) };
        let rel = match side { Side::Left if t.state.open() => Style::new().fg(BLOCKER), Side::Right if t.state.open() => Style::new().fg(FREED), _ => base };
        let mut v = vec![Span::styled(format!("{} ", t.state.mark()), self.colour(n).bold()), Span::styled(num.clone(), rel.bold()), Span::styled(clip(&t.title, w.saturating_sub(2 + num.width() + came.width())), base), Span::styled(came, Style::new().fg(Color::Yellow).bold())];
        if self.is_sel(n, side) { for s in &mut v { s.style = s.style.bg(Color::Indexed(238)).fg(Color::White); } }
        v
    }
    fn detail_lines(&self) -> Vec<Line<'static>> {
        let t = &self.model.tickets[&self.sel];
        let mut facts = vec![t.state.word().to_string()];
        if !t.assignees.is_empty() { facts.push(format!("@{}", t.assignees.join(" @"))); }
        if !t.labels.is_empty() { facts.push(t.labels.join(", ")); }
        facts.extend(t.milestone.clone());
        if t.subs.1 > 0 { facts.push(format!("{} of {} closed", t.subs.0, t.subs.1)); }
        if let Some(p) = t.parent { facts.push(format!("part of ▣ #{p}")); }
        let mut links = vec![];
        for (s, name, c) in [(Side::Left, "Waits for", BLOCKER), (Side::Right, "Frees", FREED)] {
            let v: Vec<u32> = self.group(self.sel, s).shown.into_iter().filter(|n| self.model.tickets[n].state.open()).collect();
            if !v.is_empty() { links.push(Span::styled(format!("{name} {}   ", some(&v, 5)), Style::new().fg(c))); }
        }
        let mut v = vec![Line::from(vec![Span::styled(format!("{} ", t.state.mark()), self.colour(self.sel)), Span::styled(format!("#{} {}", self.sel, t.title), Style::new().bold())]), Line::styled(facts.join(" · "), Style::new().fg(DIM))];
        if !links.is_empty() { v.push(Line::from(links)); }
        v.extend(t.body.lines().filter(|l| !l.trim().is_empty()).map(|l| Line::raw(l.trim_end().to_string())));
        v
    }
    fn draw_detail(&self, f: &mut Frame, r: Rect, side: bool) {
        let b = Block::new().borders(if side { Borders::LEFT } else { Borders::TOP }).border_type(BorderType::Rounded).border_style(Style::new().fg(DIM));
        let i = b.inner(r); f.render_widget(b, r);
        let i = if side { Rect { x: i.x + 1, width: i.width.saturating_sub(1), ..i } } else { i };
        let l = self.detail_lines();
        if side { f.render_widget(Paragraph::new(l).wrap(Wrap { trim: false }), i); } else { f.render_widget(Paragraph::new(l), i); }
    }

    // ---------- variant A ----------

    fn draw_compass(&self, f: &mut Frame, r: Rect) {
        let c = self.centre;
        let [up, left, right, subs, text] = [Side::Up, Side::Left, Side::Right, Side::Subs, Side::Text].map(|s| self.group(c, s));
        let (w, h) = (r.width as i32, r.height as i32);
        let mid = (w * 30 / 100).clamp(24, 44);
        let lw = (w - mid - 9) / 2;
        let (x0, x1) = (lw + 4, lw + 4 + mid); // the centre box is x0..x1
        let rx = x1 + 5; let rw = w - rx;
        // the centre never moves in the window
        let cy = (h * 3 / 10).max(5);

        // below: two panels side by side
        let (hs, ht) = (self.head(Side::Subs, &subs), self.head(Side::Text, &text));
        let (ns, nt) = (subs.shown.len() as i32, text.shown.len() as i32);
        let split = match (&hs, &ht) { (Some(_), None) => w, (None, _) => 0, _ => if ns > nt * 2 { x1 - 4 } else if nt > ns * 2 { x0 + 5 } else { (x0 + x1) / 2 } };
        let fit = |n: i32, w: i32, rows: i32| { let max = (w / 36).max(1); (1..=max).find(|c| n <= c * rows).unwrap_or(max) };
        let most = h - cy - 4;
        let need = |n: i32, w: i32| { let c = fit(n, w, most - 1); (n + c - 1) / c + 1 };
        let below = [(&hs, ns, split), (&ht, nt, w - split)].iter().filter(|p| p.0.is_some()).map(|p| need(p.1, p.2)).max().unwrap_or(0);
        let sides = left.shown.len().max(right.shown.len()) as i32 + 1;
        let below = if below + sides + 1 > h { below.min((h * 45 / 100).max(h - sides - 1)) } else { below }.min(most);
        let bottom = if below > 0 { h - below - 1 } else { h }; // first row the sides may not use

        let mut lines: Vec<PLine> = vec![];
        let mut put: Vec<(i32, i32, i32, Line<'static>)> = vec![]; // x, y, width, text
        for (side, g, x, cw) in [(Side::Left, &left, 0, lw), (Side::Right, &right, rx, rw)] {
            let Some(head) = self.head(side, g) else { continue };
            let rows = (bottom - 1).min(g.shown.len() as i32);
            let y0 = (cy - rows / 2).clamp(1, (bottom - rows).max(1));
            put.push((x, y0 - 1, cw, head));
            let at = if self.side == side { g.shown.iter().position(|n| *n == self.sel).unwrap_or(0) } else { 0 };
            for (i, (n, more)) in window(g.shown.len(), rows as usize, at).into_iter().enumerate() {
                let y = y0 + i as i32;
                if let Some(m) = more { put.push((x, y, cw, Line::styled(format!("  {m}"), Style::new().fg(Color::Yellow)))); continue; }
                let n = g.shown[n];
                let far = self.beyond(n, side);
                let far = match self.steps { 0 => String::new(), _ if far.is_empty() => String::new(), 1 => far.len().to_string(), _ => some(&far, 1) };
                let far = if self.steps > 0 && !far.is_empty() { if side == Side::Left { format!("{far} › ") } else { format!(" › {far}") } } else { far };
                let pad = if side == Side::Left && self.steps == 2 { 11usize.saturating_sub(far.width()) } else if side == Side::Left && self.steps == 1 { 5usize.saturating_sub(far.width()) } else { 0 };
                let mut s = self.cell(n, (cw as usize).saturating_sub(far.width() + pad), side);
                let far = Span::styled(format!("{}{far}", " ".repeat(pad)), Style::new().fg(DIM));
                if side == Side::Left { s.insert(0, far) } else { s.push(far) }
                let l = Line::from(s);
                let blocks = self.model.tickets[&n].state.open() && self.model.tickets[&c].state.open();
                let st = if self.is_sel(n, side) { Style::new().fg(Color::White).bold() } else if !blocks { Style::new().fg(DIM) } else if side == Side::Left { Style::new().fg(BLOCKER) } else { Style::new().fg(FREED) };
                let points = if side == Side::Left { vec![((l.width() as i32 + 1).min(lw), y), (lw + 1, y), (lw + 1, cy), (x0 - 1, cy)] } else { vec![(x1, cy), (x1 + 2, cy), (x1 + 2, y), (x1 + 3, y)] };
                lines.push(PLine { points, style: st, on_top: blocks || self.is_sel(n, side), arrow: true });
                put.push((x, y, cw, l));
            }
        }
        lines.sort_by_key(|l| l.style.fg == Some(Color::White));
        paint_at(f, r, &lines);

        let buf = f.buffer_mut();
        let dot = |buf: &mut Buffer, x: i32, y: i32, s: &str, st: Style| if x >= 0 && y >= 0 && x < w && y < h { buf.set_string(r.x + x as u16, r.y + y as u16, s, st); };
        if let Some(p) = up.shown.first() {
            put.push((x0, 0, mid, Line::from(self.cell(*p, mid as usize, Side::Up))));
            for y in 1..cy - 2 { dot(buf, x0 + 2, y, "│", Style::new().fg(PART)); }
        }
        // panels
        let top = h - below;
        for (side, g, head, x, pw, cx, link) in [(Side::Subs, &subs, hs, 0, split, x0 + 2, "│"), (Side::Text, &text, ht, split, w - split, x1 - 3, "┊")] {
            let Some(head) = head else { continue };
            if below < 1 { continue; }
            let st = Style::new().fg(if side == Side::Subs { PART } else { DIM });
            for y in cy + 3..top { dot(buf, cx, y, link, st); }
            dot(buf, x, top, &(if side == Side::Subs { "─" } else { "┄" }).repeat((pw - if side == Side::Subs && split < w { 2 } else { 0 }).max(0) as usize), st);
            dot(buf, cx, top, "┴", st);
            let hw = head.width() as i32 + 2;
            let hx = if cx - x > hw + 2 { x + 1 } else { cx + 2 };
            put.push((hx, top, hw, Line::from([vec![Span::raw(" ")], head.spans, vec![Span::raw(" ")]].concat())));
            let rows = below - 1; let n = g.shown.len();
            if rows < 1 && n > 0 { put.push((x + pw - 2, top, 1, Line::styled("▼", Style::new().fg(Color::Black).bg(Color::Yellow)))); }
            if rows < 1 || n == 0 { continue; }
            let cols = fit(n as i32, pw, rows) as usize;
            if self.side == side { self.cols.set(cols); }
            let at = if self.side == side { g.shown.iter().position(|n| *n == self.sel).unwrap_or(0) / cols } else { 0 };
            let cw = (pw as usize - 1) / cols;
            for (y, (row, more)) in window(n.div_ceil(cols), rows as usize, at).into_iter().enumerate() {
                let y = top + 1 + y as i32;
                if let Some(m) = more { let k: usize = m.split(' ').nth(1).unwrap().parse().unwrap(); let k = if m.starts_with('▲') { k * cols } else { n - row * cols }; put.push((x, y, pw, Line::styled(format!("  {} {k} more", &m[..3]), Style::new().fg(Color::Yellow)))); continue; }
                for (i, t) in g.shown.iter().skip(row * cols).take(cols).enumerate() { put.push((x + (i * cw) as i32, y, cw as i32 - 2, Line::from(self.cell(*t, cw - 2, side)))); }
            }
        }
        for (x, y, cw, l) in put { if y >= 0 && y < h && cw > 0 { f.buffer_mut().set_line(r.x + x as u16, r.y + y as u16, &l, cw as u16); } }
        self.centre_box(f, Rect::new(r.x + x0 as u16, r.y + (cy - 2) as u16, mid as u16, 5).intersection(r));
    }
    fn centre_box(&self, f: &mut Frame, r: Rect) {
        let t = &self.model.tickets[&self.centre];
        let on = self.side == Side::Centre;
        let b = Block::bordered().border_type(BorderType::Thick).border_style(if on { Style::new().fg(Color::White).bold() } else { Style::new().fg(Color::Yellow) });
        let i = b.inner(r); f.render_widget(b, r);
        let l = vec![Line::from(vec![Span::styled(format!("{} ", t.state.mark()), self.colour(self.centre).bold()), Span::styled(format!("#{}", self.centre), Style::new().bold()), Span::styled(format!("  {}", t.state.word()), Style::new().fg(DIM))]), Line::styled(t.title.clone(), if t.state.open() { Style::new().bold() } else { Style::new().fg(DIM) })];
        f.render_widget(Paragraph::new(l).wrap(Wrap { trim: true }), i);
    }

    // ---------- variant B ----------

    fn layout_boxes(&mut self) {
        let mut nodes = BTreeSet::from([self.centre]);
        let mut edges = BTreeSet::new();
        for side in [Side::Left, Side::Right] {
            let (mut front, mut seen) = (vec![self.centre], BTreeSet::from([self.centre]));
            for _ in 0..=self.steps { let mut next = vec![]; for n in front { for m in self.group(n, side).shown { edges.insert(if side == Side::Left { (m, n) } else { (n, m) }); if seen.insert(m) { next.push(m); } } } front = next; }
            nodes.extend(seen);
        }
        let mut g = orthodag::Graph::new();
        let ids: BTreeMap<u32, _> = nodes.iter().map(|n| (*n, g.add_node(orthodag::Node::new(format!("●{n}"))))).collect();
        for (a, b) in &edges { let _ = g.add_edge(ids[a], ids[b]); }
        let rev: BTreeMap<_, u32> = ids.iter().map(|(n, i)| (*i, *n)).collect();
        let d = orthodag::layout(&g, orthodag::Options::new());
        self.boxes = Boxes {
            at: d.boxes().map(|b| (rev[&b.node], Rect::new(b.rect.x as u16, b.rect.y as u16, b.rect.w as u16, b.rect.h as u16))).collect(),
            routes: d.routes().map(|r| { let e = g.edge(r.edge).unwrap(); (rev[&e.from()], rev[&e.to()], r.points.to_vec()) }).collect(),
        };
    }
    fn draw_boxes(&self, f: &mut Frame, r: Rect) {
        let mut low: Vec<Line> = vec![];
        for s in [Side::Subs, Side::Text] {
            let g = self.group(self.centre, s);
            let Some(h) = self.head(s, &g) else { continue };
            let mut cur = h.spans; cur.push(Span::raw("  "));
            for n in g.shown {
                let t = &self.model.tickets[&n];
                let mut st = if self.is_sel(n, s) { Style::new().bg(Color::Indexed(238)).fg(Color::White).bold() } else { self.colour(n) };
                if s == Side::Text { st = st.add_modifier(Modifier::ITALIC); }
                let chip = format!("{}{n}{}", t.state.mark(), if self.trail.last() == Some(&n) { "↩" } else { "" });
                if cur.iter().map(|s| s.width()).sum::<usize>() + chip.width() + 1 > r.width as usize { low.push(Line::from(std::mem::take(&mut cur))); cur.push(Span::raw("  ")); }
                cur.push(Span::styled(chip, st)); cur.push(Span::raw(" "));
            }
            low.push(Line::from(cur));
        }
        let up = self.group(self.centre, Side::Up).shown;
        let [top, mid, bot] = Layout::vertical([Constraint::Length(1), Constraint::Min(5), Constraint::Length((low.len() as u16).min(r.height / 3))]).areas(r);
        if let Some(p) = up.first() { let mut s = vec![Span::styled("Part of ", Style::new().fg(PART))]; s.extend(self.cell(*p, r.width as usize - 10, Side::Up)); f.render_widget(Line::from(s), top); }
        let cut = low.len() > bot.height as usize;
        f.render_widget(Paragraph::new(low), bot);
        if cut && bot.height > 0 { f.buffer_mut().set_string(bot.right() - 1, bot.bottom() - 1, "▼", Style::new().fg(Color::Black).bg(Color::Yellow)); }
        // the window looks at the chosen ticket, or at the centre while everything fits
        let c = self.boxes.at[&self.centre];
        let s = self.boxes.at.get(&self.sel).copied().unwrap_or(c);
        let (bw, bh) = self.boxes.at.values().fold((0, 0), |m, r| (m.0.max(r.right() as i32), m.1.max(r.bottom() as i32)));
        let off = |c: i32, s: i32, view: i32, total: i32| { if total <= view { (c - view / 2).clamp(total - view, 0) } else { let o = c - view / 2; let o = if s - 6 < o { s - 6 } else if s + 6 > o + view { s + 6 - view } else { o }; o.clamp(0, total - view) } };
        let (ox, oy) = (off(c.x as i32 + c.width as i32 / 2, s.x as i32 + s.width as i32 / 2, mid.width as i32, bw), off(c.y as i32 + 1, s.y as i32 + 1, mid.height as i32, bh));
        let open = |n: &u32| self.model.tickets[n].state.open();
        let lines: Vec<PLine> = self.boxes.routes.iter().map(|(a, b, p)| {
            let hot = if *b == self.sel { Some(BLOCKER) } else if *a == self.sel { Some(FREED) } else { None };
            PLine { points: p.iter().map(|q| (q.0 - ox, q.1 - oy)).collect(), style: hot.filter(|_| open(a) && open(b)).map_or(Style::new().fg(if hot.is_some() { Color::Gray } else { DIM }), |c| Style::new().fg(c).bold()), on_top: hot.is_some(), arrow: true }
        }).collect();
        paint_at(f, mid, &lines);
        let mut hidden = [false; 4];
        for (n, q) in &self.boxes.at {
            let (x, y) = (q.x as i32 - ox, q.y as i32 - oy);
            let out = [x < 0, x + q.width as i32 > mid.width as i32, y < 0, y + q.height as i32 > mid.height as i32];
            if out.contains(&true) { for i in 0..4 { hidden[i] |= out[i]; } continue; }
            let q = Rect::new(mid.x + x as u16, mid.y + y as u16, q.width, q.height);
            let st = if *n == self.sel { Style::new().fg(Color::White).bold() } else if *n == self.centre { Style::new().fg(Color::Yellow).bold() } else if open(n) { Style::new() } else { Style::new().fg(DIM) };
            let bl = Block::bordered().border_type(if *n == self.centre { BorderType::Thick } else { BorderType::Rounded }).border_style(st);
            let i = bl.inner(q); Clear.render(q, f.buffer_mut()); bl.render(q, f.buffer_mut());
            Line::from(vec![Span::styled(self.model.tickets[n].state.mark().to_string(), self.colour(*n).bold()), Span::styled(n.to_string(), if self.trail.last() == Some(n) { st.underlined() } else { st })]).centered().render(i, f.buffer_mut());
        }
        for (on, c, x, y) in [(hidden[0], "◀", mid.x, mid.y + mid.height / 2), (hidden[1], "▶", mid.right() - 1, mid.y + mid.height / 2), (hidden[2], "▲", mid.x + mid.width / 2, mid.y), (hidden[3], "▼", mid.x + mid.width / 2, mid.bottom() - 1)] {
            if on { f.buffer_mut().set_string(x, y, c, Style::new().fg(Color::Black).bg(Color::Yellow)); }
        }
    }

    // ---------- variant C ----------

    fn rows(&self, w: usize) -> Vec<Row> {
        let mut out: Vec<Row> = vec![];
        let c = self.centre;
        let text = |l: Line<'static>| Row { ticket: None, side: Side::Centre, path: vec![], line: l };
        // Containers from the outside in
        let (mut ups, mut p) = (vec![], self.model.tickets[&c].parent);
        while let Some(n) = p { if ups.contains(&n) { break; } ups.push(n); p = self.model.tickets[&n].parent; }
        for (i, n) in ups.iter().rev().enumerate() { let mut s = vec![Span::raw("  ".repeat(i))]; s.extend(self.cell(*n, w.saturating_sub(i * 2), Side::Up)); out.push(Row { ticket: Some(*n), side: Side::Up, path: vec![], line: Line::from(s) }); }
        for side in [Side::Left, Side::Centre, Side::Right, Side::Subs, Side::Text] {
            if side == Side::Centre {
                let t = &self.model.tickets[&c];
                if !out.is_empty() { out.push(text(Line::default())); }
                let label = format!("━━ {} #{c} {} ", t.state.mark(), clip(&t.title, w.saturating_sub(16)));
                let fill = "━".repeat(w.saturating_sub(label.width()));
                out.push(Row { ticket: Some(c), side, path: vec![], line: Line::styled(format!("{label}{fill}"), if self.side == Side::Centre { Style::new().fg(Color::White).bg(Color::Indexed(238)).bold() } else { Style::new().fg(Color::Yellow).bold() }) });
                continue;
            }
            let g = self.group(c, side);
            let Some(h) = self.head(side, &g) else { continue };
            out.push(text(Line::default())); out.push(text(h));
            self.tree(&mut out, g.shown, side, vec![], w);
        }
        for (i, r) in out.iter_mut().enumerate() { if i == self.row && r.ticket.is_some() { for s in &mut r.line.spans { s.style = s.style.bg(Color::Indexed(238)).fg(Color::White); } } }
        out
    }
    fn tree(&self, out: &mut Vec<Row>, list: Vec<u32>, side: Side, path: Vec<u32>, w: usize) {
        for n in list {
            let mut p = path.clone(); if p.is_empty() { p.push(side as u32); } p.push(n);
            let far = self.group(n, side).shown;
            let cyc = path.contains(&n) || n == self.centre;
            let open = !cyc && !far.is_empty() && (self.unfolded.contains(&p) ^ (self.steps == 2 && path.is_empty() && side != Side::Text));
            let fold = if far.is_empty() || cyc { "  " } else if open { "▾ " } else { "▸ " };
            let mut tail = String::new();
            if self.steps > 0 && !far.is_empty() && !open && !cyc { tail = format!("  {} {}", far.len(), match side { Side::Left => "before it", Side::Right => "after it", Side::Subs => "inside", _ => "more" }); }
            if side == Side::Right { let also: Vec<u32> = self.group(n, Side::Left).shown.into_iter().filter(|m| *m != *path.last().unwrap_or(&self.centre) && self.model.tickets[m].state.open()).collect(); if !also.is_empty() { tail = format!("  also needs {}{tail}", some(&also, 2)); } }
            let ind = path.len().saturating_sub(1).max(!path.is_empty() as usize) * 3;
            // selection is painted per row, not per ticket
            let mut s = vec![Span::raw(" ".repeat(ind)), Span::styled(fold, Style::new().fg(DIM))];
            let mut cell = self.cell(n, w.saturating_sub(ind + 2 + tail.width()), side);
            if self.is_sel(n, side) { let t = &self.model.tickets[&n]; let st = if t.state.open() { Style::new() } else { Style::new().fg(DIM) }; for s in &mut cell { s.style = st; } }
            s.extend(cell); s.push(Span::styled(tail, Style::new().fg(DIM)));
            out.push(Row { ticket: Some(n), side, path: p.clone(), line: Line::from(s) });
            if open { self.tree(out, far, side, p, w); }
        }
    }

    // ---------- frame ----------

    fn draw(&self, f: &mut Frame) {
        let bar = self.bar();
        let bh = Paragraph::new(bar.clone()).wrap(Wrap { trim: true }).line_count(f.area().width) as u16;
        let [head, _, body, foot] = Layout::vertical([Constraint::Length(1), Constraint::Length(1), Constraint::Min(0), Constraint::Length(bh)]).areas(f.area());
        let m = &self.model;
        let mut h = vec![Span::styled(format!("RMKruse/{}", REPOS[self.repo].0), Style::new().bold()), Span::styled(format!("   ● {}  ◐ {}  ○ {}  ✓ {}", m.count(State::Ready), m.count(State::Progress), m.count(State::Blocked), m.count(State::Closed) + m.count(State::Dropped)), Style::new().fg(DIM))];
        if !self.trail.is_empty() { h.push(Span::styled(format!("   ↩ {}", nums(&self.trail[self.trail.len().saturating_sub(5)..]).replace(' ', " › ")), Style::new().fg(Color::Yellow))); }
        if let Some(i) = self.example { let e = self.model.examples(); h.push(Span::raw(format!("   example {}/{}: {}", i + 1, e.len(), e[i].0))); }
        f.render_widget(Line::from(h), head);
        f.render_widget(Paragraph::new(bar).wrap(Wrap { trim: true }).style(Style::new().fg(Color::Black).bg(Color::Yellow)), foot);
        let side = self.variant == 2 && body.width >= 110;
        let (main, det) = if !self.detail { (body, None) }
            else if side { let [a, b] = Layout::horizontal([Constraint::Min(0), Constraint::Length(body.width * 2 / 5)]).areas(body); (Rect { width: a.width - 1, ..a }, Some(b)) }
            else { let [a, b] = Layout::vertical([Constraint::Min(0), Constraint::Length((body.height / 4).clamp(4, 10))]).areas(body); (a, Some(b)) };
        match self.variant { 0 => self.draw_compass(f, main), 1 => self.draw_boxes(f, main), _ => scroll(f, main, self.rows(main.width as usize - 1).into_iter().map(|r| r.line).collect(), self.row) }
        if let Some(d) = det { self.draw_detail(f, d, side); }
        if let Some((q, at)) = &self.find { self.draw_find(f, body, q, *at); }
    }
    fn draw_find(&self, f: &mut Frame, r: Rect, q: &str, at: usize) {
        let v = self.matches(q);
        let r = Rect::new(r.x + r.width / 10, r.y + 1, r.width * 8 / 10, r.height.saturating_sub(2).min(18));
        let b = Block::bordered().border_type(BorderType::Rounded).title(format!(" Go to a ticket: {q}▏ ")).title_bottom(format!(" {} found · number or words of the title · Enter · Esc ", v.len()));
        let i = b.inner(r); f.render_widget(Clear, r); f.render_widget(b, r);
        let l = window(v.len(), i.height as usize, at).into_iter().map(|(k, more)| match more { Some(m) => Line::styled(format!("  {m}"), Style::new().fg(Color::Yellow)), None => {
            let l = Line::from(self.cell(v[k], i.width as usize, Side::Centre)); if k == at { l.patch_style(Style::new()).spans.into_iter().map(|s| { let st = s.style.bg(Color::Indexed(238)).fg(Color::White); s.style(st) }).collect() } else { l } } }).collect::<Vec<_>>();
        f.render_widget(Paragraph::new(l), i);
    }
    fn bar(&self) -> Line<'static> {
        let v = self.variant;
        let mut s = vec![Span::styled(format!(" PROTOTYPE  Tab {} ", VARIANTS[v]), Style::new().bold())];
        for (k, name, val) in [("s", "steps", STEPS[v][self.steps]), ("x", "closed", CLOSED[self.closed]), ("l", "links", LINKS[self.links]), ("t", "Text links", TEXT[self.text]), ("v", "centre moves with", MOVE[v][self.walk]), ("a", "picture", SLIDE[self.slide]), ("d", "detail", if self.detail { "on" } else { "off" })] {
            if v == 2 && (k == "v" || k == "a") { continue; }
            s.push(Span::raw("│ ")); s.push(Span::styled(k, Style::new().bold())); s.push(Span::raw(format!(" {name}: {val} ")));
        }
        s.push(Span::raw(if v == 2 { "│ ↑↓ choose, → unfold, ← fold, " } else { "│ arrows choose, " }));
        s.push(Span::raw("Enter centre, Backspace back │ / go to │ n example │ r repository │ q quit"));
        Line::from(s)
    }
}

/// Which of `n` rows are visible: index and, instead of a row, a line that says how many more there are.
fn window(n: usize, rows: usize, at: usize) -> Vec<(usize, Option<String>)> {
    if n <= rows { return (0..n).map(|i| (i, None)).collect(); }
    if rows == 0 { return vec![]; }
    let s = at.saturating_sub(rows / 2).min(n - rows);
    (s..s + rows).map(|i| (i, if i == s && s > 0 { Some(format!("▲ {} more", s + 1)) } else if i == s + rows - 1 && s + rows < n { Some(format!("▼ {} more", n - i)) } else { None })).collect()
}
fn paint_at(f: &mut Frame, r: Rect, lines: &[PLine]) {
    let mut b = Buffer::empty(Rect::new(0, 0, r.width, r.height));
    paint::lines(&mut b, lines);
    for y in 0..r.height { for x in 0..r.width { f.buffer_mut()[(r.x + x, r.y + y)] = b[(x, y)].clone(); } }
}
fn nums(v: &[u32]) -> String { v.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(" ") }
fn some(v: &[u32], k: usize) -> String { if v.len() <= k { nums(v) } else { format!("{} +{}", nums(&v[..k]), v.len() - k) } }
fn clip(s: &str, w: usize) -> String {
    if s.width() <= w { return s.into(); }
    let (mut out, mut used) = (String::new(), 0);
    for c in s.chars() { let cw = c.width().unwrap_or(0); if used + cw + 1 > w { break; } out.push(c); used += cw; }
    if w > 0 { out.push('…'); } out
}
fn scroll(f: &mut Frame, r: Rect, l: Vec<Line<'static>>, at: usize) {
    let (h, n) = (r.height as usize, l.len());
    let off = if n <= h { 0 } else { at.saturating_sub(h / 2).min(n - h) };
    f.render_widget(Paragraph::new(l).scroll((off as u16, 0)), r);
    for (y, c, on) in [(r.y, "▲", off > 0), (r.bottom().saturating_sub(1), "▼", off + h < n)] {
        if on && r.width > 0 { f.render_widget(Span::styled(c, Style::new().fg(Color::Black).bg(Color::Yellow)), Rect::new(r.right() - 1, y, 1, 1)); }
    }
}
/// One picture pushes the other out of the window. Header and footer stay.
fn push(f: &mut Frame, old: &Buffer, dir: (i32, i32), part: f64) {
    let a = f.area();
    if old.area != a || a.height < 6 { return; }
    let new = f.buffer_mut().clone();
    let (y0, h, w) = (2i32, a.height as i32 - 4, a.width as i32);
    let (dx, dy) = ((dir.0 as f64 * w as f64 * part) as i32, (dir.1 as f64 * h as f64 * part) as i32);
    for y in 0..h { for x in 0..w {
        let (sx, sy) = (x - dx, y - dy);
        let c = if sx >= 0 && sx < w && sy >= 0 && sy < h { &old[(sx as u16, (sy + y0) as u16)] } else { &new[((sx + dir.0 * w) as u16, (sy + dir.1 * h + y0) as u16)] };
        f.buffer_mut()[(x as u16, (y + y0) as u16)] = c.clone();
    } }
}

fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut app = App::new();
    if a.first().is_some_and(|x| x == "snap") {
        let (w, h) = a.get(1).and_then(|s| s.split_once('x')).expect("snap WIDTHxHEIGHT [keys]");
        let mut t = Terminal::new(TestBackend::new(w.parse().unwrap(), h.parse().unwrap())).unwrap();
        t.draw(|f| app.draw(f)).unwrap();
        for c in a.get(2).map_or("", String::as_str).chars() { app.key(match c { '<' => KeyCode::Left, '>' => KeyCode::Right, '^' => KeyCode::Up, 'j' => KeyCode::Down, '-' => KeyCode::Backspace, '=' => KeyCode::Enter, c => KeyCode::Char(c) }); t.draw(|f| app.draw(f)).unwrap(); }
        let b = t.backend().buffer();
        if a.get(3).is_some() {
            let css = |c: Color, d: &str| match c { Color::Green => "#4e9a06", Color::Yellow => "#c4a000", Color::Blue => "#5c8fd6", Color::Magenta => "#c07ab8", Color::Cyan => "#06b0b0", Color::DarkGray => "#6b6e69", Color::Gray => "#d3d7cf", Color::White => "#ffffff", Color::Black => "#000000", Color::Indexed(_) => "#444444", _ => d }.to_string();
            println!("<meta charset=utf-8><body style='margin:0;background:#1e1e1e'><pre style='font:14px/17px Menlo;margin:8px'>");
            for y in 0..b.area.height { println!("{}", (0..b.area.width).map(|x| { let c = &b[(x, y)]; format!("<span style='color:{};background:{};font-weight:{}'>{}</span>", css(c.fg, "#d3d7cf"), css(c.bg, "transparent"), if c.modifier.contains(Modifier::BOLD) { 700 } else { 400 }, c.symbol()) }).collect::<String>()); }
            return Ok(());
        }
        for y in 0..b.area.height { println!("{}", (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>().trim_end()); }
        return Ok(());
    }
    if a.first().is_some_and(|x| x == "measure") { return measure(); }
    let mut t = ratatui::init();
    let mut old = Buffer::default();
    let r = loop {
        if app.slide == 1 && app.moved != (0, 0) && app.variant < 2 {
            for i in 1..8 { let p = i as f64 / 8.0; let _ = t.draw(|f| { app.draw(f); push(f, &old, app.moved, 1.0 - (1.0 - p) * (1.0 - p)); }); std::thread::sleep(std::time::Duration::from_millis(22)); }
        }
        match t.draw(|f| app.draw(f)) { Ok(c) => old = c.buffer.clone(), Err(e) => break Err(e) }
        match event::read() { Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => if !app.key(k.code) { break Ok(()) }, Err(e) => break Err(e), _ => app.moved = (0, 0) }
    };
    ratatui::restore();
    r
}

/// For every ticket: is everything around it in sight without scrolling?
fn measure() -> std::io::Result<()> {
    for (w, h) in [(80u16, 24u16), (120, 36), (160, 50)] { for repo in 0..4 {
        let mut app = App::new();
        while app.repo != repo { app.key(KeyCode::Char('r')); }
        let mut line = format!("{w}x{h} {:<12}", REPOS[repo].0);
        for (v, s) in [(0, 1), (1, 1), (1, 2), (2, 1)] {
            (app.variant, app.steps) = (v, s);
            let (mut fit, mut all) = ([0, 0], [0, 0]);
            for n in app.model.tickets.keys().copied().collect::<Vec<_>>() {
                app.centre = n; app.settle();
                let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
                t.draw(|f| app.draw(f)).unwrap();
                let ok = !t.backend().buffer().content.iter().any(|c| (c.bg == Color::Yellow || c.fg == Color::Yellow) && ["▲", "▼", "◀", "▶"].contains(&c.symbol()));
                let i = !app.model.tickets[&n].state.open() as usize; all[i] += 1; fit[i] += ok as usize;
            }
            line += &format!("  {}{}: open {}/{} closed {}/{}", ["A", "B", "C"][v], if v == 1 { format!(" {} steps", s + 1) } else { String::new() }, fit[0], all[0], fit[1], all[1]);
        }
        println!("{line}");
    } }
    Ok(())
}
