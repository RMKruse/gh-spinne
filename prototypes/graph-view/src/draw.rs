//! PROTOTYPE. Draws the window around the picture as the tool would, the picture, and the bar with the switches below.
use crate::{App, Kind, SWITCHES, VARIANTS, model::*, place::*};
use ratatui::{Frame, buffer::Buffer, layout::Rect, style::{Color, Modifier, Style}, text::{Line, Span}};
use std::collections::{BTreeMap, BTreeSet};
use unicode_width::UnicodeWidthStr;

const BLOCKER: Color = Color::Magenta; const FREED: Color = Color::Cyan; const PART: Color = Color::Blue;
fn dim() -> Style { Style::new().add_modifier(Modifier::DIM) }
pub fn clip(s: &str, w: usize) -> String { if s.chars().count() <= w { s.into() } else { let t: String = s.chars().take(w.saturating_sub(1)).collect(); format!("{}…", t.trim_end()) } }
/// Cells a ticket with this many links takes.
pub fn dot_size(dots: usize, links: usize) -> Cell { match (dots, links) { (0, 30..) => (5, 3), (0 | 2, 10..) => (3, 1), _ => (1, 1) } }
fn colour(s: State) -> Style { match s { State::Ready => Style::new().fg(Color::Green).bold(), State::Progress => Style::new().fg(Color::Yellow).bold(), State::Blocked => Style::new().bold(), State::Container => Style::new().fg(PART).bold(), _ => dim() } }
fn round(links: usize) -> &'static str { match links { 0 => "·", 1..=2 => "•", 3..=9 => "●", _ => "◉" } }

struct Canvas { w: i32, h: i32, cells: Vec<(u32, Style)> }
impl Canvas {
    fn new(w: i32, h: i32) -> Canvas { Canvas { w, h, cells: vec![(0, Style::new()); (w * h) as usize] } }
    /// `gap`: every how many points one is set
    fn line(&mut self, a: Cell, b: Cell, gap: usize, style: Style, wide: bool) {
        let end = |c: Cell| (2 * c.0 + 1, 4 * c.1 + 2);
        for (i, (x, y)) in line(end(a), end(b)).into_iter().enumerate() { if i % gap != 0 { continue } for d in 0..=wide as i32 {
            let steep = (a.1 - b.1).abs() * 2 > (a.0 - b.0).abs(); let (x, y) = if steep { (x + d, y) } else { (x, y + d) };
            let (cx, cy) = (x.div_euclid(2), y.div_euclid(4)); if cx < 0 || cy < 0 || cx >= self.w || cy >= self.h { continue }
            let c = &mut self.cells[(cy * self.w + cx) as usize]; c.0 |= [[1, 8], [2, 16], [4, 32], [64, 128]][y.rem_euclid(4) as usize][x.rem_euclid(2) as usize]; c.1 = style;
        } }
    }
    fn put(&self, buf: &mut Buffer, r: Rect) { for (i, (m, s)) in self.cells.iter().enumerate() { if *m > 0 { let (x, y) = (i as i32 % self.w, i as i32 / self.w); buf[(r.x + x as u16, r.y + y as u16)].reset(); buf[(r.x + x as u16, r.y + y as u16)].set_char(char::from_u32(0x2800 + m).unwrap()).set_style(*s); } } }
}

impl App {
    pub fn draw(&mut self, f: &mut Frame) {
        let all = f.area(); let bar = if self.bare || !self.bar { vec![] } else { self.bar(all.width as usize) };
        let mut w = Rect { height: all.height.saturating_sub(bar.len() as u16), ..all };
        if self.is('z') > 0 { let (x, y) = [(120, 36), (100, 24), (80, 24)][self.is('z') - 1]; w.width = w.width.min(x); w.height = w.height.min(y); }
        let buf = f.buffer_mut();
        for (i, l) in bar.iter().enumerate() { let y = (w.bottom() + i as u16).min(all.bottom() - 1); buf.set_style(Rect::new(0, y, all.width, 1), Style::new().fg(Color::Black).bg(Color::Yellow)); buf.set_line(0, y, l, all.width); }
        if w.right() < all.right() { for y in 0..w.bottom() { buf[(w.right(), y)].set_char('▏').set_style(Style::new().fg(Color::Yellow)); } }
        if w.width < 40 || w.height < 14 { return }
        let top = if w.height < 20 { 1 } else { 2 };
        let view = Rect::new(w.x, w.y + top, w.width, w.height - 1 - top);
        let detail = if self.detail { (view.height.saturating_sub(12) / 3).clamp(2, 10) } else { 0 };
        let pic = Rect { height: view.height - detail - (detail > 0) as u16, ..view };
        if self.made_for != Some((pic.width as i32, pic.height as i32)) { self.make(pic.width as i32, pic.height as i32) }
        self.header(buf, w); self.picture(buf, pic);
        if detail > 0 {
            for x in w.x..w.right() { buf[(x, pic.bottom())].set_char('─').set_style(dim()); }
            for (i, l) in self.detail_lines(w.width as usize).into_iter().take(detail as usize).enumerate() { buf.set_line(w.x, pic.bottom() + 1 + i as u16, &l, w.width); }
        }
        let y = w.bottom() - 1; buf.set_line(w.x, y, &Line::styled(format!("RMKruse/{} · snapshot", REPOS[self.repo].0), dim()), w.width);
        let keys = "←↑↓→ choose · , . hubs · Esc none · q quit"; if w.width > 80 { buf.set_string(w.right() - keys.width() as u16, y, keys, dim()); }
    }
    fn header(&self, buf: &mut Buffer, w: Rect) {
        let there = self.numbers(); let count = |s: State| there.iter().filter(|n| self.model.tickets[n].state == s).count();
        let mut l = vec![Span::styled(format!("RMKruse/{}", REPOS[self.repo].0), Style::new().bold())];
        for s in [State::Ready, State::Progress, State::Blocked] { l.push(Span::raw("   ")); l.push(Span::styled(s.mark().to_string(), colour(s))); l.push(Span::raw(format!(" {} {}", count(s), s.word()))); }
        buf.set_line(w.x, w.y, &Line::from(l), w.width);
    }
    /// The switches. Not part of the design.
    fn bar(&self, w: usize) -> Vec<Line<'static>> {
        let mut items = vec![format!("PROTOTYPE  Tab {}", VARIANTS[self.variant]), format!("r {}", REPOS[self.repo].0), format!("[ ] {} of {} tickets{}", self.upto, self.model.tickets.len(), self.moved.map_or(String::new(), |m| format!(", {m:.0} % of the dots moved"))), "0 reset".into(), "w hide this bar".into(), format!("d detail {}", if self.detail { "on" } else { "off" })];
        if !self.scene.note.is_empty() { items.push(format!("({})", self.scene.note)); }
        items.extend(SWITCHES.iter().enumerate().map(|(i, s)| format!("{} {}: {}", s.0, s.1, s.2[self.set[i]])));
        let mut rows = vec![String::new()];
        for i in items { let last = rows.last_mut().unwrap(); if last.width() + i.width() + 3 > w && !last.is_empty() { rows.push(format!(" {i}")) } else { if !last.is_empty() { *last += " │" } *last += &format!(" {i}") } }
        rows.into_iter().map(Line::raw).collect()
    }

    // ---------- the picture ----------

    fn dot(&self, n: u32, links: usize) -> (Vec<String>, Style) {
        let s = self.model.tickets[&n].state; let mut st = colour(s);
        if s == State::Pretended { let one = "◇".to_string(); let z = dot_size(self.is('o'), links); return (match (self.is('p'), z) { (2, (5, 3)) => vec!["▗▄▄▄▖".into(), "▐█◇█▌".into(), "▝▀▀▀▘".into()], (2, (3, 1)) => vec!["▐◇▌".into()], _ => vec![one] }, st) }
        if !s.open() { match self.is('c') { 1 => return (vec!["·".into()], st), 2 => return (vec![], st), _ => {} } }
        let v = match self.is('o') {
            1 => vec![round(links).to_string()],
            2 => { if links < 3 { st = st.remove_modifier(Modifier::BOLD) } vec![if links >= 10 { format!("({})", s.mark()) } else { s.mark().to_string() }] }
            _ => match links { 0 => vec!["·".into()], 1..=2 => vec!["•".into()], 3..=9 => vec!["●".into()], 10..=29 => vec!["▐█▌".into()], _ => vec!["▗▄▄▄▖".into(), "▐███▌".into(), "▝▀▀▀▘".into()] },
        };
        (v, st)
    }
    fn picture(&self, buf: &mut Buffer, r: Rect) {
        let s = &self.scene; let m = &self.model; let Some(pic) = &s.pic else { buf.set_string(r.x + 2, r.y + 1, "The picture does not fit into this window.", Style::new().fg(Color::Red)); return };
        let open = |n: u32| m.tickets[&n].state.open(); let shown = |n: u32| self.is('c') != 3 || open(n) || self.chosen == Some(n);
        let (lines, kinds) = (self.is('l'), self.is('k'));
        let base = match self.is('b') { 0 => dim(), 1 => Style::new().fg(Color::Indexed(238)), _ => Style::new() };
        let style = |k: Kind| if kinds == 1 && k == Kind::Sub { base.fg(PART) } else { base };
        let gap = |k: Kind| if k == Kind::Text { 4 } else if kinds == 2 && k == Kind::Sub { 2 } else if lines == 0 { 3 } else { 1 };
        // where a line ends: at the ticket, or at the middle of its island
        let units: BTreeMap<u32, &crate::Unit> = s.units.iter().map(|u| (u.lead, u)).collect();
        let end = |u: u32| -> Option<Cell> { let c = pic.cell.get(&u)?; let z = units[&u].size; Some(match self.variant { 0 | 1 => (c.0 + z.0 / 2, c.1 + z.1 / 2), _ => *c }) };
        let mut back = Canvas::new(r.width as i32, r.height as i32); let mut front = Canvas::new(r.width as i32, r.height as i32);
        let mine = |l: &crate::Link| self.chosen.is_some_and(|c| if self.variant == 2 { s.unit[&l.a] != s.unit[&l.b] && (s.unit[&l.a] == c || s.unit[&l.b] == c) } else { l.a == c || l.b == c });
        let mut near: BTreeSet<u32> = BTreeSet::new();
        let mut bundles: BTreeMap<(u32, u32), (usize, Kind, bool)> = BTreeMap::new();
        for l in &s.links {
            if !shown(l.a) || !shown(l.b) { continue }
            if mine(l) && !(l.implied && self.is('i') == 0) {
                let from = self.variant == 2; let (a, b) = if from { (s.unit[&l.a], s.unit[&l.b]) } else { (l.a, l.b) }; near.extend([a, b]);
                let c = self.chosen.unwrap(); let st = match l.kind { Kind::Text => dim(), Kind::Sub => Style::new().fg(PART), Kind::Dep if b == c => Style::new().fg(BLOCKER), Kind::Dep => Style::new().fg(FREED) };
                if let (Some(p), Some(q)) = (s.at.get(&a), s.at.get(&b)) { front.line(*p, *q, if l.kind == Kind::Text { 3 } else { 1 }, st, false) }
            }
            if lines == 3 || (lines == 2 && !(open(l.a) && open(l.b))) || (l.implied && self.is('i') == 0) { continue }
            let (a, b) = (s.unit[&l.a], s.unit[&l.b]); if a == b { continue }
            if self.variant == 0 { if let (Some(p), Some(q)) = (end(a), end(b)) { back.line(p, q, gap(l.kind), style(l.kind), false) } }
            else { let e = bundles.entry((a.min(b), a.max(b))).or_insert((0, l.kind, false)); e.0 += 1; e.1 = e.1.max(l.kind); }
        }
        for ((a, b), (n, k, _)) in bundles { if let (Some(p), Some(q)) = (end(a), end(b)) { back.line(p, q, if n < 3 && lines != 1 { 3 } else { gap(k) }, style(k), n >= 5) } }
        back.put(buf, r); front.put(buf, r);
        // blocks and names stand on the lines
        let put = |buf: &mut Buffer, x: i32, y: i32, t: &str, st: Style| { if y < 0 || y >= r.height as i32 { return } for (i, c) in t.chars().enumerate() { let x = x + i as i32; if x >= 0 && x < r.width as i32 { let cell = &mut buf[(r.x + x as u16, r.y + y as u16)]; cell.reset(); cell.set_char(c).set_style(st); } } };
        if self.variant > 0 { for u in &s.units { let Some(&c) = pic.cell.get(&u.lead) else { continue }; if u.label.is_empty() && u.members.is_empty() { continue }
            if self.variant == 1 { for y in 0..u.size.1 { put(buf, c.0, c.1 + y, &" ".repeat(u.size.0 as usize), Style::new()) } }
            let st = if self.chosen == Some(u.lead) { Style::new().bold().add_modifier(Modifier::REVERSED) } else if open(u.lead) { Style::new().bold() } else if u.members.is_empty() { dim() } else { Style::new() };
            put(buf, c.0 + if self.variant == 1 { 2 } else { 1 }, c.1, &if self.variant == 2 && !u.label.is_empty() { format!(" {}", u.label) } else { u.label.clone() }, st);
        } }
        for (n, c) in &s.at {
            let u = units.get(n); let links = if self.variant == 2 { u.map_or(0, |u| u.members.len()).max(1) } else { s.deg[n] }; let links = if s.loose.contains(n) { 0 } else { links };
            let (rows, mut st) = if self.variant == 1 && u.is_some_and(|u| !u.members.is_empty()) { (vec!["▣".to_string()], if open(*n) { colour(State::Container) } else { dim() }) } else { let (mut v, st) = self.dot(*n, links); if self.variant > 0 && v.len() > 1 { v = vec!["█".into()] } if self.variant > 0 { v = v.into_iter().map(|t| if t.chars().count() > 1 { t.chars().nth(1).unwrap().to_string() } else { t }).collect() } (v, st) };
            if near.contains(n) { st = st.remove_modifier(Modifier::DIM).add_modifier(Modifier::BOLD) }
            let rows = if (near.contains(n) || self.chosen == Some(*n)) && rows.is_empty() { vec!["•".into()] } else { rows };
            if self.chosen == Some(*n) { st = Style::new().bold(); if rows.len() == 1 && rows[0].chars().count() == 1 { st = st.add_modifier(Modifier::REVERSED) } }
            for (i, t) in rows.iter().enumerate() { put(buf, c.0 - t.chars().count() as i32 / 2, c.1 - rows.len() as i32 / 2 + i as i32, t, st) }
        }
        if self.variant == 0 && self.names_wanted() > 0 { self.names(buf, r, &put) }
        if self.is('c') == 3 { let n = self.numbers().iter().filter(|n| !open(**n)).count(); let t = format!("{n} closed hidden"); put(buf, r.width as i32 - t.len() as i32, if s.loose.is_empty() { r.height as i32 - 1 } else { pic.loose_from }, &t, dim()); }
        if !s.loose.is_empty() {
            let open_ones: Vec<u32> = s.loose.iter().copied().filter(|n| open(*n)).collect(); let y = pic.loose_from; let n = s.loose.len();
            let text = match self.is('u') { 0 => format!("{n} loose tickets"), _ => format!("{n} loose tickets, {} open", open_ones.len()) };
            put(buf, 0, y, &format!("{text} "), dim());
            if self.is('u') == 1 { let mut x = text.len() as i32 + 1; for n in open_ones { let t = format!("#{n}  "); put(buf, x, y, &self.model.tickets[&n].state.mark().to_string(), colour(self.model.tickets[&n].state)); put(buf, x + 1, y, &t, Style::new()); x += 1 + t.len() as i32; } }
        }
    }
    /// Names beside the hubs, where they cover no dot and as few lines as possible.
    fn names(&self, buf: &mut Buffer, r: Rect, put: &dyn Fn(&mut Buffer, i32, i32, &str, Style)) {
        let s = &self.scene; let mut taken: BTreeSet<Cell> = BTreeSet::new();
        for (n, c) in &s.at { let z = dot_size(self.is('o'), s.deg[n]); for y in 0..z.1 { for x in 0..z.0 { taken.insert((c.0 - z.0 / 2 + x, c.1 - z.1 / 2 + y)); } } }
        for n in self.chosen.into_iter().chain(self.hubs().into_iter().filter(|n| s.deg[n] >= 7 && self.chosen != Some(*n))) {
            let t = &self.model.tickets[&n]; let text = if self.names_wanted() == 2 { clip(&format!("#{n} {}", t.title), 26) } else { format!("#{n}") };
            let (c, z, w) = (s.at[&n], dot_size(self.is('o'), s.deg[&n]), text.chars().count() as i32);
            let (left, right, up, down) = (c.0 - z.0 / 2 - 1 - w, c.0 + z.0 / 2 + 2, c.1 - z.1 / 2 - 1, c.1 + z.1 / 2 + 1);
            let spots = [(right, c.1), (left, c.1), (c.0 - w / 2, up), (c.0 - w / 2, down), (right - 1, up), (left + 1, up), (right - 1, down), (left + 1, down)];
            let best = spots.iter().enumerate().filter(|(_, p)| p.0 >= 0 && p.0 + w <= r.width as i32 && p.1 >= 0 && p.1 < r.height as i32 && (0..w).all(|i| !taken.contains(&(p.0 + i, p.1))))
                .min_by_key(|(i, p)| ((0..w).filter(|x| buf[(r.x + (p.0 + x) as u16, r.y + p.1 as u16)].symbol() != " ").count(), *i));
            if let Some((_, p)) = best { put(buf, p.0, p.1, &text, if self.chosen == Some(n) { Style::new().bold().add_modifier(Modifier::REVERSED) } else { Style::new().bold() }); for i in -1..=w { taken.insert((p.0 + i, p.1)); } }
        }
    }

    // ---------- below the picture ----------

    fn detail_lines(&self, w: usize) -> Vec<Line<'static>> {
        let s = &self.scene; let m = &self.model;
        let Some(n) = self.chosen else {
            // nothing chosen: what the picture means
            let mark = |t: &str, st: Style, w: &str| vec![Span::styled(t.to_string(), st), Span::raw(format!(" {w}   "))];
            let hub = self.hubs().first().map_or(String::new(), |h| format!(" · most links: #{h} with {}", s.deg[h]));
            let mut v = vec![Line::raw(format!("{} tickets · {} groups · {} loose tickets{hub}", self.upto, s.groups, s.loose.len()))];
            v.push(Line::from([mark("●", colour(State::Ready), "Ready"), mark("●", colour(State::Progress), "In progress"), mark("●", colour(State::Blocked), "Blocked"), mark("●", colour(State::Container), "Container"), mark("●", dim(), "closed"), if self.is('p') > 0 { mark("◇", dim(), "pretended closed") } else { vec![] }].concat()));
            v.push(Line::styled(match self.variant { 0 => ["Size is the number of links: • 1-2, ● 3-9, █ 10 or more. Lines: Dependencies, sub-tickets.", "Size is the number of links: • 1-2, ● 3-9, ◉ 10 or more. Lines: Dependencies, sub-tickets.", "Bold from 3 links on, in brackets from 10. Lines: Dependencies, sub-tickets."][self.is('o')], 1 => "▣ is a Container with its sub-tickets below. Dotted lines: links between them.", _ => "A dot with a title is a Container, the number says how many sub-tickets it has." }, dim()));
            return v;
        };
        let t = &m.tickets[&n]; let mut facts = vec![t.state.word().to_string()];
        if t.subs.1 > 0 { facts.push(format!("{} of {} sub-tickets closed", t.subs.0, t.subs.1)) }
        if !t.assignees.is_empty() { facts.push(format!("assigned to {}", t.assignees.join(", "))) }
        if !t.labels.is_empty() { facts.push(t.labels.join(", ")) } facts.extend(t.milestone.clone()); if let Some(p) = t.parent { facts.push(format!("part of {} #{p}", m.tickets[&p].state.mark())) }
        facts.push(format!("{} links drawn", s.deg[&n]));
        let mut v = vec![Line::from(vec![Span::styled(format!("{} ", t.state.mark()), colour(t.state)), Span::styled(clip(&format!("#{n} {}", t.title), w - 2), Style::new().bold())]), Line::raw(clip(&facts.join(" · "), w))];
        let ends = |f: &dyn Fn(&(u32, u32)) -> Option<u32>| m.needed.iter().filter_map(f).filter(|n| m.tickets[n].state.open()).map(|n| format!("#{n}")).collect::<Vec<_>>().join(" ");
        let (a, b) = (ends(&|e| (e.1 == n).then_some(e.0)), ends(&|e| (e.0 == n).then_some(e.1)));
        if t.state.open() && !(a.is_empty() && b.is_empty()) { let mut l = vec![]; if !a.is_empty() { l.push(Span::styled(format!("Waits for {a}   "), Style::new().fg(BLOCKER))) } if !b.is_empty() { l.push(Span::styled(format!("Frees {b}"), Style::new().fg(FREED))) } v.push(Line::from(l)) }
        v.extend(t.body.lines().filter(|l| !l.trim().is_empty()).map(|l| Line::raw(clip(l.trim_end(), w))));
        v
    }
}
