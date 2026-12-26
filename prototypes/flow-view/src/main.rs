//! PROTOTYPE, throwaway. Question: what does the Flow view look like with real tickets, and is it readable?
//! Three variants on the same data, switched with Tab or 1 2 3:
//!   A Rails: one ticket per row, links as rails on the left, like `git log --graph`
//!   B Boxes: a box per ticket with its number only, levels from left to right, titles in the detail area
//!   C Start list: no drawn links. Left what can start now, right what the chosen ticket frees
//! Run: `cargo run`. Text snapshot: `cargo run -- snap 100x40 [keys]`, for example `snap 100x40 2lljj`.
mod model;
mod paint;
use model::*;
use ratatui::{
    Frame, Terminal, backend::TestBackend, buffer::Buffer, crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Constraint, Layout, Rect}, style::{Color, Modifier, Style}, text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Widget, Wrap},
};
use std::{collections::{BTreeMap, BTreeSet}, sync::Arc};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const DIM: Color = Color::DarkGray;
const BLOCKER: Color = Color::Magenta;
const FREED: Color = Color::Cyan;

const VARIANTS: [&str; 3] = ["A Rails", "B Boxes", "C Start list"];
const LINKS: [&str; 2] = ["needed only", "all"];
const ORDER: [&str; 2] = ["by step", "chains together"];
const TEXT: [&str; 3] = ["mark ~#n", "dashed rail (A)", "off"];
const CONT: [&str; 3] = ["line on top", "tag per row", "off"];
const LOOSE: [&str; 3] = ["own section below", "among the others", "folded to one line"];
const INFO: [&str; 3] = ["title + what it frees", "title + frees + labels", "title only"];

struct App {
    variant: usize, repo: usize, links: usize, order: usize, text: usize, cont: usize, loose: usize, info: usize, detail: bool,
    done: Vec<u32>, model: Model, base: Model, sel: u32, note: String,
    boxes: Option<(BTreeMap<u32, Rect>, Vec<(u32, u32, Vec<(i32, i32)>)>, (u16, u16))>,
}

impl App {
    fn new() -> App {
        let none = BTreeSet::new();
        let mut a = App { variant: 0, repo: 0, links: 0, order: 0, text: 0, cont: 0, loose: 0, info: 0, detail: true, done: vec![],
            model: Model::load(0, &none), base: Model::load(0, &none), sel: 0, note: String::new(), boxes: None };
        a.sel = a.first();
        a
    }
    fn first(&self) -> u32 { self.selectable().first().copied().unwrap_or(0) }
    fn reload(&mut self) { self.model = Model::load(self.repo, &self.done.iter().copied().collect()); self.boxes = None; }
    fn drawn(&self) -> &Links { if self.links == 0 { &self.model.needed } else { &self.model.all } }
    fn next(&self, n: u32) -> Vec<u32> { self.drawn().iter().filter(|e| e.0 == n).map(|e| e.1).collect() }
    fn new_ready(&self, n: u32) -> bool { self.model.tickets[&n].state == State::Ready && self.base.tickets[&n].state == State::Blocked }

    /// Tickets drawn with links, in row order.
    fn chained(&self) -> Vec<u32> {
        let m = &self.model;
        let dashed = self.text == 1 && self.variant == 0;
        let nodes: BTreeSet<u32> = m.tickets.keys().filter(|n| {
            let work = m.tickets[n].state != State::Container;
            (work && m.linked(**n)) || (work && self.loose == 1) || (dashed && self.text_pairs().iter().any(|e| e.0 == **n || e.1 == **n))
        }).copied().collect();
        if self.order == 0 { let mut v: Vec<u32> = nodes.into_iter().collect(); v.sort_by_key(|n| m.rank(*n)); v } else { m.chain_order(&nodes) }
    }
    fn text_pairs(&self) -> Vec<(u32, u32)> { self.model.tickets.iter().flat_map(|(n, t)| t.text.iter().map(|m| (*n, *m))).collect() }
    fn unlinked(&self) -> Vec<u32> {
        let c = self.chained();
        let mut v: Vec<u32> = self.model.tickets.iter().filter(|(n, t)| t.state != State::Container && !c.contains(n)).map(|(n, _)| *n).collect();
        v.sort_by_key(|n| self.model.rank(*n)); v
    }
    fn startable(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.model.tickets.iter().filter(|(_, t)| matches!(t.state, State::Ready | State::Progress)).map(|(n, _)| *n).collect();
        v.sort_by_key(|n| self.model.rank(*n));
        if self.cont == 0 { let o = v.clone(); let group = |n: &u32| self.model.tickets[n].parent; v.sort_by_key(|n| o.iter().position(|m| group(m) == group(n))); }
        v
    }
    fn selectable(&self) -> Vec<u32> {
        if self.variant == 2 { return self.startable(); }
        let mut v = self.chained(); if self.loose != 2 { v.extend(self.unlinked()); } v
    }

    fn key(&mut self, k: KeyCode) -> bool {
        self.note.clear();
        let step = |x: &mut usize, n: usize| *x = (*x + 1) % n;
        match k {
            KeyCode::Char('q') | KeyCode::Esc => return false,
            KeyCode::Tab => step(&mut self.variant, 3),
            KeyCode::BackTab => self.variant = (self.variant + 2) % 3,
            KeyCode::Char(c @ '1'..='3') => self.variant = c as usize - '1' as usize,
            KeyCode::Char('l') => { step(&mut self.links, 2); self.boxes = None }
            KeyCode::Char('o') => step(&mut self.order, 2),
            KeyCode::Char('t') => step(&mut self.text, 3),
            KeyCode::Char('c') => step(&mut self.cont, 3),
            KeyCode::Char('u') => { step(&mut self.loose, 3); self.boxes = None }
            KeyCode::Char('i') => step(&mut self.info, 3),
            KeyCode::Char('d') => self.detail = !self.detail,
            KeyCode::Char('r') => { step(&mut self.repo, 4); self.done.clear(); self.reload(); self.base = Model::load(self.repo, &BTreeSet::new()); self.sel = 0; }
            KeyCode::Char(' ') => {
                if !self.model.tickets.contains_key(&self.sel) { return true; }
                if self.model.blockers(self.sel).is_empty() {
                    let next = self.model.at_once(self.sel);
                    self.done.push(self.sel); self.reload();
                    if let Some(n) = next.first() { self.sel = *n }
                    self.note = if next.is_empty() { "nothing new is Ready".into() } else { format!("now Ready: {}", nums(&next)) };
                } else { self.note = format!("#{} still waits for {}", self.sel, nums(&self.model.blockers(self.sel))); }
            }
            KeyCode::Backspace => if let Some(n) = self.done.pop() { self.reload(); self.sel = n; },
            KeyCode::Up | KeyCode::Char('k') => self.go(0, -1), KeyCode::Down | KeyCode::Char('j') => self.go(0, 1),
            KeyCode::Left => self.go(-1, 0), KeyCode::Right => self.go(1, 0),
            KeyCode::Char('g') => self.sel = self.first(), KeyCode::Char('G') => self.sel = self.selectable().last().copied().unwrap_or(0),
            _ => {}
        }
        if self.variant == 1 { self.layout_boxes(); }
        if !self.selectable().contains(&self.sel) { self.sel = self.first(); }
        true
    }
    fn go(&mut self, dx: i32, dy: i32) {
        if let (1, Some((b, ..))) = (self.variant, &self.boxes) && let Some(r) = b.get(&self.sel) {
            let at = |r: &Rect| (r.x as i32 + r.width as i32 / 2, r.y as i32);
            let (x, y) = at(r);
            let best = b.iter().filter(|(_, r)| { let p = at(r); if dx != 0 { (p.0 - x) * dx > 3 } else { (p.1 - y) * dy > 0 && (p.0 - x).abs() <= 3 } })
                .min_by_key(|(_, r)| { let p = at(r); if dx != 0 { ((p.0 - x).abs(), (p.1 - y).abs()) } else { (0, (p.1 - y).abs()) } });
            if let Some((n, _)) = best { self.sel = *n; return; }
            if dx != 0 { return; }
        }
        let v = self.selectable();
        let Some(i) = v.iter().position(|n| *n == self.sel) else { return };
        self.sel = v[(i as i32 + dy).clamp(0, v.len() as i32 - 1) as usize];
    }
    fn layout_boxes(&mut self) {
        if self.boxes.is_some() { return; }
        let mut g = orthodag::Graph::new();
        let nodes: BTreeSet<u32> = self.model.tickets.keys().filter(|n| self.model.linked(**n)).copied().collect();
        if nodes.is_empty() { self.boxes = Some((BTreeMap::new(), vec![], (0, 0))); return; }
        let ids: BTreeMap<u32, _> = nodes.iter().map(|n| (*n, g.add_node(orthodag::Node::new(format!("●{n}"))))).collect();
        for (a, b) in self.drawn() { g.add_edge(ids[a], ids[b]).unwrap(); }
        let rev: BTreeMap<_, u32> = ids.iter().map(|(n, i)| (*i, *n)).collect();
        let d = orthodag::layout(&g, orthodag::Options::new());
        let boxes = d.boxes().map(|b| (rev[&b.node], Rect::new(b.rect.x as u16, b.rect.y as u16, b.rect.w as u16, b.rect.h as u16))).collect();
        let routes = d.routes().map(|r| { let e = g.edge(r.edge).unwrap(); (rev[&e.from()], rev[&e.to()], r.points.to_vec()) }).collect();
        self.boxes = Some((boxes, routes, (d.size().0 as u16, d.size().1 as u16)));
    }

    // ---------- shared pieces ----------

    fn colour(&self, n: u32) -> Style {
        match self.model.tickets[&n].state { State::Ready => Style::new().fg(Color::Green), State::Progress => Style::new().fg(Color::Yellow), State::Blocked => Style::new().fg(Color::Gray), State::Container => Style::new().fg(Color::Blue) }
    }
    /// How a ticket relates to the selected one decides the colour of its number.
    fn relation(&self, n: u32) -> Style {
        let m = &self.model;
        if n == self.sel { Style::new().add_modifier(Modifier::BOLD) }
        else if m.all.contains(&(n, self.sel)) { Style::new().fg(BLOCKER).bold() }
        else if m.all.contains(&(self.sel, n)) { Style::new().fg(FREED).bold() }
        else { Style::new().fg(if m.tickets[&n].state == State::Blocked { DIM } else { Color::Reset }) }
    }
    /// `● #106 Title  ~#162            2  17`, exactly `w` columns.
    fn row(&self, n: u32, w: usize) -> Vec<Span<'static>> {
        let t = &self.model.tickets[&n];
        let mut tail: Vec<Span> = vec![];
        if self.text == 0 && !t.text.is_empty() { tail.push(Span::styled(format!(" ~{}", nums(&t.text.iter().copied().collect::<Vec<_>>())), Style::new().fg(DIM))); }
        if self.new_ready(n) { tail.push(Span::styled(" new", Style::new().fg(Color::Green).bold())); }
        if self.info == 1 { let l: Vec<&str> = t.labels.iter().map(String::as_str).collect(); if w > 60 { tail.push(Span::styled(format!(" {}", clip(&l.join(" "), w / 3)), Style::new().fg(DIM))); } }
        if self.cont == 1 { if let Some(p) = t.parent { tail.push(Span::styled(format!(" ▣{p}"), Style::new().fg(Color::Blue))); } }
        if self.info != 2 {
            let (now, all) = (self.model.at_once(n).len(), self.model.downstream(n).len());
            let f = |x: usize| if x == 0 { "·".to_string() } else { x.to_string() };
            tail.push(Span::styled(format!("{:>5}", f(now)), Style::new().fg(if now > 0 { FREED } else { DIM })));
            tail.push(Span::styled(format!("{:>6}", f(all - now)), Style::new().fg(DIM)));
        }
        let used: usize = tail.iter().map(|s| s.width()).sum();
        let num = format!("#{n} ");
        let room = w.saturating_sub(used + num.width() + 1);
        let title = clip(&t.title, room);
        let pad = " ".repeat(room.saturating_sub(title.width()) + 1);
        let mut out = vec![Span::styled(num, self.relation(n).add_modifier(Modifier::BOLD)), Span::styled(title, self.relation(n)), Span::raw(pad)];
        out.extend(tail);
        if n == self.sel { for s in &mut out { s.style = s.style.bg(Color::Indexed(238)).fg(Color::White); } }
        out
    }
    fn head_row(&self, left: usize, w: usize, what: &str) -> Line<'static> {
        let l = format!("{:<left$}{what}", "");
        let r = if self.info == 2 { String::new() } else { "frees later".into() };
        let pad = w.saturating_sub(l.width() + r.width());
        Line::styled(format!("{l}{}{r}", " ".repeat(pad)), Style::new().fg(DIM))
    }
    fn strip(&self) -> Vec<Line<'static>> {
        if self.cont != 0 { return vec![]; }
        self.model.tickets.iter().filter(|(_, t)| t.state == State::Container).map(|(n, t)| Line::from(vec![
            Span::styled(format!("▣ #{n} "), Style::new().fg(Color::Blue)), Span::raw(t.title.clone()), Span::styled(format!("  {} of {} closed", t.subs.0, t.subs.1), Style::new().fg(DIM)),
        ])).collect()
    }
    fn item(&self, n: u32, w: usize, extra: &str) -> Line<'static> {
        let t = &self.model.tickets[&n];
        let num = format!("#{n} ");
        let title = clip(&t.title, w.saturating_sub(4 + num.width() + extra.width()));
        Line::from(vec![Span::raw("  "), Span::styled(t.state.mark().to_string(), self.colour(n)), Span::raw(" "), Span::styled(num, Style::new().bold()), Span::raw(title), Span::styled(extra.to_string(), Style::new().fg(DIM))])
    }

    fn detail_head(&self) -> Vec<Line<'static>> {
        let Some(t) = self.model.tickets.get(&self.sel) else { return vec![] };
        let mut facts = vec![t.state.word().to_string()];
        if !t.assignees.is_empty() { facts.push(format!("@{}", t.assignees.join(" @"))); }
        if !t.labels.is_empty() { facts.push(t.labels.join(", ")); }
        facts.extend(t.milestone.clone());
        if let Some(p) = t.parent { facts.push(format!("part of ▣ #{p}")); }
        if !t.text.is_empty() { facts.push(format!("mentions {}", nums(&t.text.iter().copied().collect::<Vec<_>>()))); }
        vec![Line::from(vec![Span::styled(format!("{} ", t.state.mark()), self.colour(self.sel)), Span::styled(format!("#{} {}", self.sel, t.title), Style::new().bold())]), Line::styled(facts.join(" · "), Style::new().fg(DIM))]
    }
    fn waits(&self, w: usize) -> Vec<Line<'static>> {
        let m = &self.model;
        let b = m.blockers(self.sel);
        if b.is_empty() { return vec![Line::styled("Waits for nothing", Style::new().fg(BLOCKER))]; }
        let (need, rest): (Vec<u32>, Vec<u32>) = b.iter().partition(|x| self.drawn().contains(&(**x, self.sel)));
        let mut v = vec![Line::styled(format!("Waits for {}", b.len()), Style::new().fg(BLOCKER).bold())];
        v.extend(need.iter().map(|n| self.item(*n, w, "")));
        if !rest.is_empty() { v.push(Line::styled(format!("  and earlier ones: {}", nums(&rest)), Style::new().fg(DIM))); }
        v
    }
    fn frees(&self, w: usize) -> Vec<Line<'static>> {
        let m = &self.model;
        let (once, all) = (m.at_once(self.sel), m.downstream(self.sel));
        if all.is_empty() { return vec![Line::styled("Frees nothing", Style::new().fg(FREED))]; }
        let mut v = vec![Line::styled(format!("Frees {} at once, {} later", once.len(), all.len() - once.len()), Style::new().fg(FREED).bold())];
        v.extend(once.iter().map(|n| self.item(*n, w, "")));
        for n in self.next(self.sel).iter().filter(|n| !once.contains(n)) {
            let other: Vec<u32> = m.needed.iter().filter(|e| e.1 == *n && e.0 != self.sel).map(|e| e.0).collect();
            v.push(self.item(*n, w, &format!("  also needs {}", some(&other, 2))));
        }
        v
    }
    fn draw_detail(&self, f: &mut Frame, r: Rect, side: bool) {
        let b = Block::new().borders(if side { Borders::LEFT } else { Borders::TOP }).border_type(BorderType::Rounded).border_style(Style::new().fg(DIM));
        let i = b.inner(r); f.render_widget(b, r);
        let i = if side { Rect { x: i.x + 1, width: i.width.saturating_sub(1), ..i } } else { i };
        if side {
            let mut v = self.detail_head(); v.push(Line::default()); v.extend(self.waits(i.width as usize)); v.push(Line::default()); v.extend(self.frees(i.width as usize));
            v.push(Line::default()); v.extend(self.model.tickets[&self.sel].body.lines().map(|l| Line::styled(l.trim_end().to_string(), Style::new().fg(DIM))));
            f.render_widget(Paragraph::new(v).wrap(Wrap { trim: false }), i);
        } else {
            let [h, rest] = Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(i);
            let [l, x] = Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).spacing(2).areas(rest);
            f.render_widget(Paragraph::new(self.detail_head()), h);
            for (v, r) in [(self.waits(l.width as usize), l), (self.frees(x.width as usize), x)] { f.render_widget(Paragraph::new(short(v, r.height as usize)), r); }
        }
    }

    // ---------- variant A ----------

    fn rails(&self, w: usize) -> (Vec<Line<'static>>, usize) {
        use renderdag::{Ancestor, pipeline::GraphTextRenderer};
        let order = self.chained();
        let pos: BTreeMap<u32, usize> = order.iter().enumerate().map(|(i, n)| (*n, i)).collect();
        let sel = self.sel;
        let mut r = GraphTextRenderer::<u32>::default().configure(|o| o.min_row_height = 1).with_line_id_allocator(Some(Arc::new(move |c| match c.parent {
            Ancestor::Parent(p) | Ancestor::Ancestor(p) => if *p == sel { 1 } else if *c.node == sel { 2 } else { 0 }, _ => 0 })));
        let dashed: Vec<(u32, u32)> = if self.text == 1 { self.text_pairs().into_iter().filter(|e| pos.contains_key(&e.0) && pos.contains_key(&e.1)).map(|(a, b)| if pos[&a] < pos[&b] { (a, b) } else { (b, a) }).collect() } else { vec![] };
        let mut rows: Vec<(Option<u32>, Vec<(String, Option<usize>)>)> = vec![];
        for n in &order {
            let mut to: Vec<_> = self.drawn().iter().filter(|e| e.0 == *n).map(|e| Ancestor::Parent(e.1)).collect();
            to.extend(dashed.iter().filter(|e| e.0 == *n).map(|e| Ancestor::Ancestor(e.1)));
            for l in r.next_lines(*n, to, &self.model.tickets[n].state.mark().to_string(), ""){ let here = l.iter().any(|s| s.0.contains(['●', '◐', '○', '▣'])); rows.push((here.then_some(*n), l)); }
        }
        let wide = rows.iter().map(|(_, l)| l.iter().map(|s| s.0.width()).sum::<usize>()).max().unwrap_or(0) + 1;
        let gutter = if self.order == 0 { 5 } else { 0 };
        let mut out = self.strip();
        if !out.is_empty() { out.push(Line::default()); }
        if !order.is_empty() { out.push(self.head_row(gutter + wide, w, "")); }
        let (mut at, mut last) = (0, usize::MAX);
        for (n, l) in rows {
            let mut s: Vec<Span> = vec![];
            if gutter > 0 {
                let lv = n.map(|n| self.model.level[&n]);
                let show = lv.is_some_and(|v| v != last);
                if let Some(v) = lv { last = v; }
                s.push(Span::styled(format!("{:<gutter$}", if show { if last == 0 { "now".into() } else { format!("+{last}") } } else { String::new() }), Style::new().fg(DIM)));
            }
            let mut used = 0;
            for (t, id) in l {
                used += t.width();
                let line = match id { Some(1) => Style::new().fg(BLOCKER).bold(), Some(2) => Style::new().fg(FREED).bold(), _ => Style::new().fg(DIM) };
                for c in t.chars() { let mark = "●◐○▣".contains(c); s.push(Span::styled(c.to_string(), if mark { self.colour(n.unwrap()).bold() } else { line })); }
            }
            if let Some(n) = n {
                if n == sel { at = out.len(); }
                s.push(Span::raw(" ".repeat(wide - used)));
                s.extend(self.row(n, w.saturating_sub(gutter + wide)));
            }
            out.push(Line::from(s));
        }
        self.loose_rows(&mut out, &mut at, w, gutter);
        (out, at)
    }
    fn loose_rows(&self, out: &mut Vec<Line<'static>>, at: &mut usize, w: usize, gutter: usize) {
        let u = self.unlinked();
        if u.is_empty() { return; }
        let ready = u.iter().filter(|n| self.model.tickets[n].state == State::Ready).count();
        if out.last().is_some_and(|l| l.width() > 0) { out.push(Line::default()); }
        if self.loose == 2 { out.push(Line::styled(format!("▸ {} more without dependencies, {ready} of them Ready: {}", u.len(), nums(&u)), Style::new().fg(DIM))); return; }
        out.push(Line::styled(format!("Without dependencies: {}, {ready} of them Ready", u.len()), Style::new().fg(DIM)));
        for n in u {
            if n == self.sel { *at = out.len(); }
            let mut s = vec![Span::raw(" ".repeat(gutter)), Span::styled(self.model.tickets[&n].state.mark().to_string(), self.colour(n).bold()), Span::raw(" ")];
            s.extend(self.row(n, w.saturating_sub(gutter + 2)));
            out.push(Line::from(s));
        }
    }

    // ---------- variant B ----------

    fn draw_boxes(&self, f: &mut Frame, r: Rect) {
        let Some((boxes, routes, (bw, bh))) = &self.boxes else { return };
        let strip = self.strip();
        let (mut loose, mut at) = (vec![], 0);
        self.loose_rows(&mut loose, &mut at, r.width as usize, 0);
        let [top, mid, low] = Layout::vertical([Constraint::Length(strip.len() as u16 + !strip.is_empty() as u16), Constraint::Max(*bh + 1), Constraint::Min((loose.len() as u16 + 1).min(r.height / 3))]).areas(r);
        f.render_widget(Paragraph::new(strip), top);
        let mut b = Buffer::empty(Rect::new(0, 0, (*bw).max(1), (*bh).max(1)));
        let lines: Vec<paint::PLine> = routes.iter().map(|(x, y, p)| {
            let c = if *y == self.sel { Some(BLOCKER) } else if *x == self.sel { Some(FREED) } else { None };
            paint::PLine { points: p.clone(), style: c.map_or(Style::new().fg(DIM), |c| Style::new().fg(c).bold()), on_top: c.is_some() }
        }).collect();
        paint::lines(&mut b, &lines);
        for (n, q) in boxes {
            let rel = self.relation(*n);
            let s = if *n == self.sel { Style::new().fg(Color::Yellow).bold() } else { rel };
            let bl = Block::bordered().border_type(BorderType::Rounded).border_style(s);
            let inner = bl.inner(*q); bl.render(*q, &mut b);
            Line::from(vec![Span::styled(self.model.tickets[n].state.mark().to_string(), self.colour(*n).bold()), Span::styled(n.to_string(), s)]).centered().render(inner, &mut b);
        }
        let s = boxes.get(&self.sel).copied().unwrap_or_default();
        let off = |pos: u16, size: u16, view: u16, total: u16| if total <= view { 0 } else { (pos + size / 2).saturating_sub(view / 2).min(total - view) };
        let (ox, oy) = (off(s.x, s.width, mid.width, *bw), off(s.y, s.height, mid.height, *bh));
        for y in 0..mid.height.min(*bh) { for x in 0..mid.width.min(*bw) { f.buffer_mut()[(mid.x + x, mid.y + y)] = b[(x + ox, y + oy)].clone(); } }
        if *bw > mid.width || *bh > mid.height {
            let t = format!(" {}{} {}{} ", if ox > 0 { "◀" } else { " " }, if ox + mid.width < *bw { "▶" } else { " " }, if oy > 0 { "▲" } else { " " }, if oy + mid.height < *bh { "▼" } else { " " });
            let tw = t.width() as u16;
            f.render_widget(Span::styled(t, Style::new().fg(Color::Black).bg(Color::Yellow)), Rect::new(mid.right().saturating_sub(tw), mid.y, tw.min(mid.width), 1));
        }
        scroll(f, low, loose, at);
    }

    // ---------- variant C ----------

    fn draw_start(&self, f: &mut Frame, r: Rect) {
        let [l, x] = Layout::horizontal([Constraint::Percentage(if r.width < 100 { 50 } else { 46 }), Constraint::Min(0)]).areas(r);
        let w = l.width as usize - 1;
        let (mut out, mut at, mut group) = (vec![self.head_row(0, w, "What can start now")], 0, None);
        for n in self.startable() {
            let t = &self.model.tickets[&n];
            if self.cont == 0 && group != Some(t.parent) {
                group = Some(t.parent);
                out.push(match t.parent { Some(p) => { let c = &self.model.tickets[&p]; Line::styled(clip(&format!("▣ #{p} {}", c.title), w), Style::new().fg(Color::Blue)) }, None => Line::styled("Without a Container", Style::new().fg(Color::Blue)) });
            }
            if n == self.sel { at = out.len(); }
            let mut s = vec![Span::styled(format!("{} ", t.state.mark()), self.colour(n).bold())]; s.extend(self.row(n, w - 2));
            out.push(Line::from(s));
        }
        out.push(Line::default());
        out.push(Line::styled(format!("○ {} more wait for these", self.model.count(State::Blocked)), Style::new().fg(DIM)));
        scroll(f, Rect { width: l.width - 1, ..l }, out, at);

        let b = Block::new().borders(Borders::LEFT).border_type(BorderType::Rounded).border_style(Style::new().fg(DIM));
        let i = b.inner(x); f.render_widget(b, x);
        let i = Rect { x: i.x + 1, width: i.width.saturating_sub(1), ..i };
        if !self.model.tickets.contains_key(&self.sel) { return; }
        let (m, w) = (&self.model, i.width as usize);
        let mut v = if self.detail { self.detail_head() } else { vec![] };
        if self.detail { v.push(Line::default()); }
        v.extend(self.frees(w));
        let direct = self.next(self.sel);
        let mut later: Vec<u32> = m.downstream(self.sel).into_iter().filter(|n| !direct.contains(n)).collect();
        later.sort_by_key(|n| m.rank(*n));
        if !later.is_empty() { v.push(Line::default()); v.push(Line::styled(format!("After that {}", later.len()), Style::new().fg(FREED).bold())); }
        for n in later { let need: Vec<u32> = m.needed.iter().filter(|e| e.1 == n).map(|e| e.0).collect(); v.push(self.item(n, w, &format!("  after {}", some(&need, 2)))); }
        f.render_widget(Paragraph::new(v).wrap(Wrap { trim: false }), i);
    }

    // ---------- frame ----------

    fn draw(&self, f: &mut Frame) {
        let bar = self.bar();
        let bh = Paragraph::new(bar.clone()).wrap(Wrap { trim: true }).line_count(f.area().width) as u16;
        let [head, _, body, foot] = Layout::vertical([Constraint::Length(1), Constraint::Length(1), Constraint::Min(0), Constraint::Length(bh)]).areas(f.area());
        let m = &self.model;
        let mut h = vec![Span::styled(format!("RMKruse/{}", REPOS[self.repo].0), Style::new().bold()), "   ".into(), Span::styled(format!("● {} Ready", m.count(State::Ready)), Style::new().fg(Color::Green)), "   ".into(),
            Span::styled(format!("◐ {} In progress", m.count(State::Progress)), Style::new().fg(Color::Yellow)), "   ".into(), Span::styled(format!("○ {} Blocked", m.count(State::Blocked)), Style::new().fg(Color::Gray))];
        if !self.done.is_empty() { h.push(Span::styled(format!("   if closed: {}", nums(&self.done)), Style::new().fg(FREED))); }
        if !self.note.is_empty() { h.push(Span::styled(format!("   {}", self.note), Style::new().bold())); }
        f.render_widget(Line::from(h), head);
        f.render_widget(Paragraph::new(bar).wrap(Wrap { trim: true }).style(Style::new().fg(Color::Black).bg(Color::Yellow)), foot);
        if self.variant == 2 { return self.draw_start(f, body); }
        let side = body.width >= 150 && self.variant == 0;
        let (main, det) = if !self.detail || !m.tickets.contains_key(&self.sel) { (body, None) }
            else if side { let [a, b] = Layout::horizontal([Constraint::Min(0), Constraint::Length(body.width * 2 / 5)]).areas(body); (Rect { width: a.width - 1, ..a }, Some(b)) }
            else { let [a, b] = Layout::vertical([Constraint::Min(0), Constraint::Length((body.height / 3).clamp(6, 11))]).areas(body); (a, Some(b)) };
        if self.variant == 0 { let (l, at) = self.rails(main.width as usize); scroll(f, main, l, at); } else { self.draw_boxes(f, main); }
        if let Some(d) = det { self.draw_detail(f, d, side); }
    }
    fn bar(&self) -> Line<'static> {
        let mut s = vec![Span::styled(format!(" PROTOTYPE  Tab {} ", VARIANTS[self.variant]), Style::new().bold())];
        for (k, name, v) in [("l", "links", LINKS[self.links]), ("o", "order", ORDER[self.order]), ("t", "Text links", TEXT[self.text]), ("c", "Containers", CONT[self.cont]), ("u", "unlinked", LOOSE[self.loose]), ("i", "row", INFO[self.info]), ("d", "detail", if self.detail { "on" } else { "off" })] {
            if !["lotcuid", "ltcud", "ltcid"][self.variant].contains(k) { continue; }
            s.push(Span::raw("│ ")); s.push(Span::styled(k, Style::new().bold())); s.push(Span::raw(format!(" {name}: {v} ")));
        }
        s.push(Span::raw("│ r repository │ Space pretend closed, Backspace undo │ q quit"));
        Line::from(s)
    }
}

fn nums(v: &[u32]) -> String { v.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(" ") }
fn some(v: &[u32], k: usize) -> String { if v.len() <= k + 1 { nums(v) } else { format!("{} +{}", nums(&v[..k]), v.len() - k) } }
fn short(mut v: Vec<Line<'static>>, h: usize) -> Vec<Line<'static>> {
    if h > 0 && v.len() > h { let n = v.len() - h + 1; v.truncate(h - 1); v.push(Line::styled(format!("  … {n} more"), Style::new().fg(DIM))); } v
}
fn clip(s: &str, w: usize) -> String {
    if s.width() <= w { return s.into(); }
    let (mut out, mut used) = (String::new(), 0);
    for c in s.chars() { let cw = c.width().unwrap_or(0); if used + cw + 1 > w { break; } out.push(c); used += cw; }
    if w > 0 { out.push('…'); } out
}
fn scroll(f: &mut Frame, r: Rect, l: Vec<Line<'static>>, at: usize) {
    let (h, n) = (r.height as usize, l.len());
    // keep the heading lines in sight while the selection fits below them
    let off = if n <= h || at + 3 < h { 0 } else { (at + h / 3).min(n - 1).saturating_sub(h.saturating_sub(1)).max(at.saturating_sub(h * 2 / 3)).min(n - h) };
    f.render_widget(Paragraph::new(l).scroll((off as u16, 0)), r);
    for (y, c, on) in [(r.y, "▲", off > 0), (r.bottom().saturating_sub(1), "▼", off + h < n)] {
        if on && r.width > 0 { f.render_widget(Span::styled(c, Style::new().fg(Color::Black).bg(Color::Yellow)), Rect::new(r.right() - 1, y, 1, 1)); }
    }
}

fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut app = App::new();
    if a.first().is_some_and(|x| x == "snap") {
        let (w, h) = a.get(1).and_then(|s| s.split_once('x')).expect("snap WIDTHxHEIGHT [keys]");
        for c in a.get(2).map_or("", String::as_str).chars() { app.key(match c { '<' => KeyCode::Left, '>' => KeyCode::Right, '-' => KeyCode::Backspace, '_' => KeyCode::Char(' '), c => KeyCode::Char(c) }); }
        let mut t = Terminal::new(TestBackend::new(w.parse().unwrap(), h.parse().unwrap())).unwrap();
        t.draw(|f| app.draw(f)).unwrap();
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
    let mut t = ratatui::init();
    let r = loop {
        if let Err(e) = t.draw(|f| app.draw(f)) { break Err(e); }
        match event::read() { Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => if !app.key(k.code) { break Ok(()) }, Err(e) => break Err(e), _ => {} }
    };
    ratatui::restore();
    r
}
