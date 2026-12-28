//! PROTOTYPE. Draws the window as the tool would, and the yellow bar with the switches below. The look is decided in issue 22.
use crate::{App, Kind, SWITCHES, VARIANTS, model::*, place::*};
use ratatui::{Frame, buffer::Buffer, layout::Rect, style::{Color, Modifier, Style}, text::{Line, Span}};
use std::collections::{BTreeMap, BTreeSet};
use unicode_width::UnicodeWidthStr;

const BLOCKER: Color = Color::Magenta; const FREED: Color = Color::Cyan; const PART: Color = Color::Blue;
fn dim() -> Style { Style::new().add_modifier(Modifier::DIM) }
fn bold() -> Style { Style::new().bold() }
pub fn clip(s: &str, w: usize) -> String { if s.chars().count() <= w { s.into() } else { let t: String = s.chars().take(w.saturating_sub(1)).collect(); format!("{}…", t.trim_end()) } }
fn wrap(s: &str, w: usize) -> Vec<String> {
    let w = w.max(8); let mut v = vec![]; let mut l = String::new();
    for word in s.split_whitespace() { let mut word: String = word.into(); if !l.is_empty() && l.width() + 1 + word.width() > w { v.push(std::mem::take(&mut l)) } while word.width() > w { let head: String = word.chars().take(w).collect(); word = word.chars().skip(w).collect(); v.push(head) } if !l.is_empty() { l.push(' ') } l += &word }
    if !l.is_empty() { v.push(l) } v
}
/// Cells a ticket with this many links takes.
pub fn dot_size(links: usize) -> Cell { match links { 30.. => (5, 3), 10.. => (3, 1), _ => (1, 1) } }
fn colour(s: State) -> Style { match s { State::Ready => bold().fg(Color::Green), State::Progress => bold().fg(Color::Yellow), State::Blocked => bold(), State::Container => bold().fg(PART), _ => dim() } }

struct Canvas { w: i32, h: i32, cells: Vec<(u32, Style)> }
impl Canvas {
    fn new(w: i32, h: i32) -> Canvas { Canvas { w, h, cells: vec![(0, Style::new()); (w * h) as usize] } }
    /// `gap`: every how many points one is set
    fn line(&mut self, a: Cell, b: Cell, gap: usize, style: Style) {
        let end = |c: Cell| (2 * c.0 + 1, 4 * c.1 + 2);
        for (i, (x, y)) in line(end(a), end(b)).into_iter().enumerate() { if i % gap != 0 { continue }
            let (cx, cy) = (x.div_euclid(2), y.div_euclid(4)); if cx < 0 || cy < 0 || cx >= self.w || cy >= self.h { continue }
            let c = &mut self.cells[(cy * self.w + cx) as usize]; c.0 |= [[1, 8], [2, 16], [4, 32], [64, 128]][y.rem_euclid(4) as usize][x.rem_euclid(2) as usize]; c.1 = style;
        }
    }
    fn put(&self, buf: &mut Buffer, r: Rect) { for (i, (m, s)) in self.cells.iter().enumerate() { if *m > 0 { let (x, y) = (i as i32 % self.w, i as i32 / self.w); let c = &mut buf[(r.x + x as u16, r.y + y as u16)]; c.reset(); c.set_char(char::from_u32(0x2800 + m).unwrap()).set_style(*s); } } }
}

impl App {
    pub fn draw(&mut self, f: &mut Frame) {
        let all = f.area(); let bar = if self.bare || !self.bar { vec![] } else { self.bar(all.width as usize) };
        let mut w = Rect { height: all.height.saturating_sub(bar.len() as u16), ..all };
        if self.is('x') > 0 { let (x, y) = [(120, 36), (100, 24), (80, 24)][self.is('x') - 1]; w.width = w.width.min(x); w.height = w.height.min(y); }
        let buf = f.buffer_mut();
        for (i, l) in bar.iter().enumerate() { let y = (w.bottom() + i as u16).min(all.bottom() - 1); buf.set_style(Rect::new(0, y, all.width, 1), Style::new().fg(Color::Black).bg(Color::Yellow)); buf.set_line(0, y, l, all.width); }
        if w.right() < all.right() { for y in 0..w.bottom() { buf[(w.right(), y)].set_char('▏').set_style(Style::new().fg(Color::Yellow)); } }
        self.hit.clear(); self.pic = Rect::default();
        if w.width < 40 || w.height < 14 { buf.set_line(0, 0, &Line::raw("The window is too small. o hides the yellow bar."), all.width); return }
        let top = if w.height < 20 { 1 } else { 2 };
        let view = Rect::new(w.x, w.y + top, w.width, w.height - 1 - top);
        // the picture must not jump when something is chosen, so the area keeps its size
        let (pic, area) = match self.is('p') {
            p @ (0 | 1) => { let rows = if p == 0 { (view.height.saturating_sub(12) / 3).clamp(2, 10) } else { (w.height / 8).max(2) }; let pic = Rect { height: view.height - rows - 1, ..view }; for x in w.x..w.right() { buf[(x, pic.bottom())].set_char('─').set_style(dim()); } (pic, Some(Rect::new(w.x, pic.bottom() + 1, w.width, rows))) }
            2 => { let cols = (w.width * 3 / 8).clamp(26, 46).min(w.width / 2); let pic = Rect { width: view.width - cols - 2, ..view }; for y in view.y..view.bottom() { buf[(pic.right(), y)].set_char('│').set_style(dim()); } (pic, Some(Rect { x: pic.right() + 2, width: cols, ..view })) }
            _ => (view, None),
        };
        self.pic = pic; self.make(pic.width as i32, pic.height as i32);
        self.header(buf, w); self.picture(buf, pic);
        match area {
            Some(r) => { let lines = self.detail(r.width as usize, r.height > 12); self.scroll = self.scroll.min(lines.len().saturating_sub(r.height as usize)); let more = lines.len() > self.scroll + r.height as usize;
                for (i, l) in lines.iter().skip(self.scroll).take(r.height as usize).enumerate() { buf.set_line(r.x, r.y + i as u16, l, r.width); }
                if more { buf.set_string(r.right() - 2, r.bottom() - 1, " ▾", dim()) } }
            None => self.card(buf, pic),
        }
        let y = w.bottom() - 1; let left = if self.say.is_empty() { Line::styled(format!("RMKruse/{} · snapshot", REPOS[self.repo].0), dim()) } else { Line::styled(self.say.clone(), Style::new().fg(Color::Yellow)) }; buf.set_line(w.x, y, &left, w.width);
        let keys = "←↑↓→ choose · + - zoom · ⇧ arrows move · , . hubs · Enter open · Esc none"; if w.width as usize > keys.width() + self.say.width().max(30) + 2 { buf.set_string(w.right() - keys.width() as u16, y, keys, dim()); }
    }
    fn header(&self, buf: &mut Buffer, w: Rect) {
        let mut l = vec![Span::styled(format!("RMKruse/{}", REPOS[self.repo].0), bold())];
        for s in [State::Ready, State::Progress, State::Blocked] { l.push(Span::raw("   ")); l.push(Span::styled(s.mark().to_string(), colour(s))); l.push(Span::raw(format!(" {} {}", self.model.count(s), s.word()))); }
        buf.set_line(w.x, w.y, &Line::from(l), w.width);
        if self.zoom > 0 { let n = self.world.at.values().filter(|c| self.seen(**c)).count(); let t = format!("{}x · {n} of {} dots", self.factor(), self.world.at.len()); buf.set_string(w.right().saturating_sub(t.width() as u16), w.y, t, Style::new()); }
    }
    /// The switches. Not part of the design.
    fn bar(&self, w: usize) -> Vec<Line<'static>> {
        let mut items = vec![format!("PROTOTYPE  Tab {}", VARIANTS[self.variant]), format!("r {}", REPOS[self.repo].0), "0 reset".into(), "o hide this bar".into(), format!("y clicks {}: {}", if self.mouse { "on" } else { "off" }, self.last)];
        items.extend(SWITCHES.iter().enumerate().map(|(i, s)| format!("{} {}: {}", s.0, s.1, s.2[self.set[i]])));
        let mut rows = vec![String::new()];
        for i in items { let last = rows.last_mut().unwrap(); if last.width() + i.width() + 3 > w && !last.is_empty() { rows.push(format!(" {i}")) } else { if !last.is_empty() { *last += " │" } *last += &format!(" {i}") } }
        rows.into_iter().map(Line::raw).collect()
    }
    fn seen(&self, c: Cell) -> bool { let (x, y) = (c.0 - self.org.0, c.1 - self.org.1); x >= 0 && y >= 0 && x < self.pic.width as i32 && y < self.pic.height as i32 }

    // ---------- the picture ----------

    fn dot(&self, n: u32) -> (Vec<&'static str>, Style) {
        let s = self.model.tickets[&n].state; let links = self.world.deg[&n];
        (match links { 0 if self.world.loose.contains(&n) => vec!["·"], 0..=2 => vec!["•"], 3..=9 => vec!["●"], 10..=29 => vec!["▐█▌"], _ => vec!["▗▄▄▄▖", "▐███▌", "▝▀▀▀▘"] }, colour(s))
    }
    /// Lines of the chosen ticket and the tickets they lead to.
    fn reach(&self) -> (Vec<(crate::Link, Color)>, BTreeSet<u32>) {
        let Some(c) = self.chosen else { return (vec![], BTreeSet::new()) }; let links = &self.world.links;
        let mut v: Vec<(crate::Link, Color)> = links.iter().filter(|l| l.a == c || l.b == c).map(|l| (*l, match l.kind { Kind::Text => Color::Reset, Kind::Sub => PART, Kind::Dep if l.b == c => BLOCKER, Kind::Dep => FREED })).collect();
        if self.is('i') == 3 { for up in [true, false] { let mut seen = BTreeSet::from([c]); let mut stack = vec![c]; while let Some(n) = stack.pop() { for l in links.iter().filter(|l| l.kind == Kind::Dep && if up { l.b == n } else { l.a == n }) { if n != c { v.push((*l, if up { BLOCKER } else { FREED })) } let m = if up { l.a } else { l.b }; if seen.insert(m) { stack.push(m) } } } } }
        let near = v.iter().flat_map(|(l, _)| [l.a, l.b]).filter(|n| *n != c).collect(); (v, near)
    }
    fn picture(&mut self, buf: &mut Buffer, r: Rect) {
        if self.world.base.is_none() { buf.set_string(r.x + 1, r.y + 1, "The picture does not fit into this window.", Style::new().fg(Color::Red)); return }
        let s = &self.world; let o = self.org; let on = |c: Cell| (c.0 - o.0, c.1 - o.1); let (w, h) = (r.width as i32, r.height as i32); let (mine, near) = self.reach(); let fades = matches!(self.is('i'), 2 | 3) && self.chosen.is_some(); let same = self.is('i') >= 4;
        let mut back = Canvas::new(w, h); let mut front = Canvas::new(w, h);
        for l in &s.links { back.line(on(s.at[&l.a]), on(s.at[&l.b]), if l.kind == Kind::Text { 4 } else { 3 }, dim()) }
        for (l, c) in &mine { front.line(on(s.at[&l.a]), on(s.at[&l.b]), if l.kind == Kind::Text { 3 } else { 1 }, if l.kind == Kind::Text { dim() } else { Style::new().fg(*c) }) }
        back.put(buf, r); front.put(buf, r);
        let mut hit: BTreeMap<Cell, u32> = BTreeMap::new();
        let put = |buf: &mut Buffer, x: i32, y: i32, t: &str, st: Style| { if y < 0 || y >= h { return } for (i, c) in t.chars().enumerate() { let x = x + i as i32; if x >= 0 && x < w { let cell = &mut buf[(r.x + x as u16, r.y + y as u16)]; cell.reset(); cell.set_char(c).set_style(st); } } };
        if !s.loose.is_empty() { put(buf, 0, s.loose_from - o.1, &format!("{} loose tickets", s.loose.len()), dim()) }
        if self.is('c') == 1 { let n = self.model.tickets.values().filter(|t| !t.state.open()).count(); let t = format!("{n} closed hidden"); put(buf, w - t.len() as i32, h - 1, &t, dim()) }
        for (n, c) in &s.at {
            let c = on(*c); let (rows, mut st) = self.dot(*n);
            if near.contains(n) && !same { st = st.remove_modifier(Modifier::DIM).add_modifier(Modifier::BOLD) } else if fades { st = st.remove_modifier(Modifier::BOLD).add_modifier(Modifier::DIM) }
            if self.chosen == Some(*n) { st = bold(); if rows == ["·"] || rows[0].chars().count() == 1 { st = st.add_modifier(Modifier::REVERSED) } }
            for (i, t) in rows.iter().enumerate() { let (x, y) = (c.0 - t.chars().count() as i32 / 2, c.1 - rows.len() as i32 / 2 + i as i32); put(buf, x, y, t, st); for k in 0..t.chars().count() as i32 { hit.insert((x + k, y), *n); } }
        }
        self.names(buf, r, &put, &near, &mut hit);
        if self.is('a') == 3 { let c = on(self.cross); if c.0 >= 0 && c.1 >= 0 && c.0 < w && c.1 < h && !hit.contains_key(&c) { put(buf, c.0, c.1, "┼", bold().fg(Color::Yellow)) } }
        hit.retain(|c, _| c.0 >= 0 && c.1 >= 0 && c.0 < w && c.1 < h); self.hit = hit;
    }
    /// Names where they cover no dot and as few lines as possible: the chosen one, its neighbours if wanted, then by number of links.
    fn names(&self, buf: &mut Buffer, r: Rect, put: &dyn Fn(&mut Buffer, i32, i32, &str, Style), near: &BTreeSet<u32>, hit: &mut BTreeMap<Cell, u32>) {
        let s = &self.world; let (w, h) = (r.width as i32, r.height as i32); let z = s.z; let mut taken: BTreeSet<Cell> = hit.keys().copied().collect();
        let level = match self.is('n') { 0 if z >= 3.3 => 2, 0 | 1 if z >= 1.9 => 1, _ => 0 };
        let mut hubs = self.hubs(); hubs.retain(|n| s.deg[n] >= 7);
        let mut order: Vec<u32> = self.chosen.into_iter().collect(); if matches!(self.is('i'), 1 | 5) { order.extend(near.iter().take(40)) } order.extend(&hubs);
        if level > 0 { let mut rest: Vec<u32> = s.at.iter().filter(|(_, c)| self.seen(**c)).map(|x| *x.0).collect(); rest.sort_by_key(|n| (!self.model.tickets[n].state.open(), std::cmp::Reverse(s.deg[n]), *n)); order.extend(rest) }
        let mut done = BTreeSet::new();
        for n in order {
            if !done.insert(n) || !s.at.get(&n).is_some_and(|c| self.seen(*c)) { continue }
            let t = &self.model.tickets[&n]; let short = format!("#{n}"); let long = clip(&format!("#{n} {}", t.title), 28); let texts = if level == 2 { vec![long, short] } else { vec![short] };
            let c = (s.at[&n].0 - self.org.0, s.at[&n].1 - self.org.1); let d = dot_size(s.deg[&n]);
            let chosen = self.chosen == Some(n); let st = if chosen { bold().add_modifier(Modifier::REVERSED) } else if near.contains(&n) || s.deg[&n] >= 7 { bold() } else if t.state.open() { Style::new() } else { dim() };
            for text in texts {
                let l = text.chars().count() as i32; let (left, right, up, down) = (c.0 - d.0 / 2 - 1 - l, c.0 + d.0 / 2 + 2, c.1 - d.1 / 2 - 1, c.1 + d.1 / 2 + 1);
                let spots = [(right, c.1), (left, c.1), (c.0 - l / 2, up), (c.0 - l / 2, down), (right - 1, up), (left + 1, up), (right - 1, down), (left + 1, down)];
                let best = spots.iter().enumerate().filter(|(_, p)| p.0 >= 0 && p.0 + l <= w && p.1 >= 0 && p.1 < h && (0..l).all(|i| !taken.contains(&(p.0 + i, p.1))))
                    .min_by_key(|(i, p)| ((0..l).filter(|x| buf[(r.x + (p.0 + x) as u16, r.y + p.1 as u16)].symbol() != " ").count(), *i));
                if let Some((_, p)) = best { put(buf, p.0, p.1, &text, st); for i in 0..l { hit.insert((p.0 + i, p.1), n); } for i in -1..=l { taken.insert((p.0 + i, p.1)); } break }
            }
        }
    }

    // ---------- about the chosen ticket ----------

    /// A box beside the chosen dot, where it covers the fewest dots.
    fn card(&self, buf: &mut Buffer, r: Rect) {
        let cols = (r.width / 2).min(50); let lines = self.detail(cols as usize - 4, false); let rows = (lines.len() as u16).min(if self.chosen.is_some() { (r.height / 4).clamp(3, 7) } else { 6 }); let (w, h) = (cols as i32, rows as i32 + 2);
        let (pw, ph) = (r.width as i32, r.height as i32); let c = self.chosen.and_then(|n| self.world.at.get(&n)).map(|c| (c.0 - self.org.0, c.1 - self.org.1));
        let spots: Vec<Cell> = match c { Some(c) => vec![(c.0 + 9, c.1 - h / 2), (c.0 - 9 - w, c.1 - h / 2), (c.0 + 4, c.1 + 3), (c.0 + 4, c.1 - 2 - h), (c.0 - 3 - w, c.1 + 3), (c.0 - 3 - w, c.1 - 2 - h), (c.0 - w / 2, c.1 + 3), (c.0 - w / 2, c.1 - 2 - h)], None => vec![(0, ph - h), (pw - w, 0), (pw - w, ph - h), (0, 0)] };
        let (_, near) = self.reach(); let cost = |p: &Cell| { let (x, y) = (p.0.clamp(0, (pw - w).max(0)), p.1.clamp(0, (ph - h).max(0))); let mut k = 0; for (n, d) in &self.world.at { let d = (d.0 - self.org.0, d.1 - self.org.1); if d.0 >= x - 1 && d.0 <= x + w && d.1 >= y && d.1 < y + h { k += if self.chosen == Some(*n) { 1000 } else if near.contains(n) { 5 } else { 1 } } } (k + (p.0 - x).abs() + (p.1 - y).abs(), (x, y)) };
        let Some((_, (x, y))) = spots.iter().map(cost).min_by_key(|c| c.0) else { return }; if h > ph || w > pw { return }
        let (x, y) = (r.x + x as u16, r.y + y as u16); let h = h as u16;
        for j in 0..h { for i in 0..cols { let ch = match (i, j) { (0, 0) => '╭', (i, 0) if i == cols - 1 => '╮', (0, j) if j == h - 1 => '╰', (i, j) if i == cols - 1 && j == h - 1 => '╯', (_, j) if j == 0 || j == h - 1 => '─', (i, _) if i == 0 || i == cols - 1 => '│', _ => ' ' }; let c = &mut buf[(x + i, y + j)]; c.reset(); c.set_char(ch); } }
        for (i, l) in lines.iter().skip(self.scroll.min(lines.len().saturating_sub(rows as usize))).take(rows as usize).enumerate() { buf.set_line(x + 2, y + 1 + i as u16, l, cols - 4); }
    }
    /// `tall`: with a title for every linked ticket, one per row.
    fn detail(&self, w: usize, tall: bool) -> Vec<Line<'static>> {
        let s = &self.world; let m = &self.model; let plain = |t: &str| wrap(t, w).into_iter().map(Line::raw).collect::<Vec<_>>();
        let row = |n: u32, extra: &str| { let t = &m.tickets[&n]; Line::from(vec![Span::styled(format!("{} ", t.state.mark()), colour(t.state)), Span::styled(clip(&format!("#{n}{extra} {}", t.title), w.saturating_sub(2)), if t.state.open() { Style::new() } else { dim() })]) };
        let Some(n) = self.chosen else {
            let mut v = plain(&format!("{} tickets · {} groups · {} loose tickets", m.tickets.len(), s.groups, s.loose.len()));
            if self.is('u') == 1 { v.extend(self.hubs().into_iter().map(|h| row(h, &format!(" ({} links)", s.deg[&h])))); return v }
            let mut l: Vec<Span> = vec![]; let mut used = 0;
            for (t, st, word) in [("●", colour(State::Ready), "Ready"), ("●", colour(State::Progress), "In progress"), ("●", colour(State::Blocked), "Blocked"), ("●", colour(State::Container), "Container"), ("●", dim(), "closed")] { let k = word.len() + 5; if used + k > w + 3 { v.push(Line::from(std::mem::take(&mut l))); used = 0 } used += k; l.push(Span::styled(t, st)); l.push(Span::raw(format!(" {word}   "))) }
            v.push(Line::from(l)); v.extend(plain("Size is the number of links: • up to 2, ● up to 9, █ 10 or more").into_iter().map(|l| l.patch_style(dim()))); return v;
        };
        let t = &m.tickets[&n]; let mut v = vec![];
        for (i, l) in wrap(&format!("#{n} {}", t.title), w.saturating_sub(2)).into_iter().enumerate() { v.push(Line::from(vec![Span::styled(if i == 0 { format!("{} ", t.state.mark()) } else { "  ".into() }, colour(t.state)), Span::styled(l, bold())])) }
        let mut facts = vec![t.state.word().to_string()]; if t.subs.1 > 0 { facts.push(format!("{} of {} sub-tickets closed", t.subs.0, t.subs.1)) } if !t.assignees.is_empty() { facts.push(format!("assigned to {}", t.assignees.join(", "))) } if !t.labels.is_empty() { facts.push(t.labels.join(", ")) } facts.extend(t.milestone.clone());
        if tall { v.extend(plain(&facts.join(" · "))) } else { v.push(Line::raw(clip(&facts.join(" · "), w))) }
        // linked tickets in the colours of their lines, open ones first
        let of = |f: &dyn Fn(&(u32, u32)) -> Option<u32>| { let mut v: Vec<u32> = m.needed.iter().filter_map(f).collect(); v.sort_by_key(|n| (!m.tickets[n].state.open(), *n)); v }; let mut subs = m.subs(n); subs.sort_by_key(|n| (!m.tickets[n].state.open(), *n));
        let kinds = [(if t.state.open() { "Waits for" } else { "Waited for" }, of(&|e| (e.1 == n).then_some(e.0)), BLOCKER), (if t.state.open() { "Frees" } else { "Freed" }, of(&|e| (e.0 == n).then_some(e.1)), FREED), ("Part of", t.parent.into_iter().collect(), PART), ("Sub-tickets", subs, PART)];
        if tall { for (word, list, c) in kinds { if list.is_empty() { continue } v.push(Line::default()); v.push(Line::styled(format!("{word} ({})", list.len()), Style::new().fg(c))); let k = if list.len() > 8 { 7 } else { 8 }; v.extend(list.iter().take(k).map(|n| row(*n, ""))); if list.len() > k { v.push(Line::styled(format!("  and {} more", list.len() - k), dim())) } } v.push(Line::default()) }
        else { let mut l: Vec<Span> = vec![]; let mut used = 0; let some = kinds.iter().filter(|k| !k.1.is_empty()).count().max(1); for (word, list, c) in kinds { if list.is_empty() { continue } let room = (w / some).max(20); let mut t = format!("{word}"); let mut k = 0; for n in &list { let x = format!(" {}#{n}", m.tickets[n].state.mark()); if t.width() + x.width() + 6 > room { break } t += &x; k += 1 } if k < list.len() { t += &format!(" +{}", list.len() - k) } t += "   "; if used > 0 && used + t.width() > w + 3 { v.push(Line::from(std::mem::take(&mut l))); used = 0 } used += t.width(); l.push(Span::styled(t, Style::new().fg(c))) } if !l.is_empty() { v.push(Line::from(l)) } }
        v.extend(t.body.lines().filter(|l| !l.trim().is_empty()).flat_map(|l| plain(l)));
        v
    }
}
