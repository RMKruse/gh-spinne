//! Throwaway: test data and one painter for boxes plus orthogonal polylines.
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
};
use std::collections::BTreeMap;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Clone, Debug)]
pub struct Ticket { pub number: u32, pub title: String, pub state: String, pub level: Option<usize> }

#[derive(Clone, Debug)]
pub struct Data {
    pub tickets: BTreeMap<u32, Ticket>,
    pub flow: Vec<(u32, u32)>,
    pub reduced: Vec<(u32, u32)>,
    pub deps: Vec<(u32, u32)>,
    pub subs: Vec<(u32, u32)>,
    pub text: Vec<(u32, u32)>,
}

pub fn load() -> Data {
    let path = if has("whole") { concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/graph-all.json") } else { concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/graph.json") };
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let pairs = |k: &str| v[k].as_array().unwrap().iter()
        .map(|e| (e[0].as_u64().unwrap() as u32, e[1].as_u64().unwrap() as u32)).collect::<Vec<_>>();
    let tickets = v["tickets"].as_array().unwrap().iter().map(|t| {
        let n = t["number"].as_u64().unwrap() as u32;
        (n, Ticket { number: n, title: t["title"].as_str().unwrap().into(),
            state: t["state"].as_str().unwrap().into(), level: t["level"].as_u64().map(|x| x as usize) })
    }).collect();
    Data { tickets, flow: pairs("flow"), reduced: pairs("reduced"), deps: pairs("deps"), subs: pairs("subs"), text: pairs("text") }
}

/// Which links the Flow should draw: `reduced` (default) or `all`.
pub fn flow_links(d: &Data) -> Vec<(u32, u32)> {
    if std::env::args().any(|a| a == "all") { d.flow.clone() } else { d.reduced.clone() }
}
pub fn arg(name: &str, default: usize) -> usize {
    let p = format!("{name}=");
    std::env::args().find_map(|a| a.strip_prefix(&p).and_then(|v| v.parse().ok())).unwrap_or(default)
}

pub fn clip(s: &str, w: usize) -> String {
    if s.width() <= w { return s.into(); }
    let (mut out, mut used) = (String::new(), 0);
    for c in s.chars() {
        let cw = c.width().unwrap_or(0);
        if used + cw + 1 > w { break; }
        out.push(c); used += cw;
    }
    out.push('…'); out
}
pub fn mark(state: &str) -> char {
    match state { "ready" => '●', "progress" => '◐', "container" => '▣', "closed" => '✓', _ => '○' }
}
pub fn label(t: &Ticket, w: usize) -> String {
    if has("num") { return format!("#{}", t.number); }
    clip(&format!("{} #{} {}", mark(&t.state), t.number, t.title), w) }

pub struct PBox { pub rect: Rect, pub text: Vec<String>, pub style: Style, pub border: bool }
pub struct PLine { pub points: Vec<(i32, i32)>, pub dashed: bool, pub style: Style, pub arrow: bool, pub on_top: bool }

const N: u8 = 1; const E: u8 = 2; const S: u8 = 4; const W: u8 = 8;
fn glyph(b: u8, dashed: bool) -> char {
    match b {
        x if x == N | S || x == N || x == S => if dashed { '┊' } else { '│' },
        x if x == E | W || x == E || x == W => if dashed { '┈' } else { '─' },
        x if x == E | S => '╭', x if x == S | W => '╮', x if x == N | E => '╰', x if x == N | W => '╯',
        x if x == N | E | S => '├', x if x == N | W | S => '┤', x if x == E | S | W => '┬', x if x == N | E | W => '┴',
        _ => '┼',
    }
}

/// Paints lines first, then boxes, then arrow heads.
pub fn paint(buf: &mut Buffer, boxes: &[PBox], lines: &[PLine]) {
    let mut order: Vec<&PLine> = lines.iter().collect();
    order.sort_by_key(|l| l.on_top);
    // (bits, all dashed, style)
    let mut cells: BTreeMap<(i32, i32), (u8, bool, Style)> = BTreeMap::new();
    for l in &order {
        for p in l.points.windows(2) {
            let ((x0, y0), (x1, y1)) = (p[0], p[1]);
            let (dx, dy) = ((x1 - x0).signum(), (y1 - y0).signum());
            let (go, back) = match (dx, dy) { (1, _) => (E, W), (-1, _) => (W, E), (_, 1) => (S, N), _ => (N, S) };
            let (mut x, mut y) = (x0, y0);
            loop {
                let end = (x, y) == (x1, y1);
                let mut bits = 0;
                if !end { bits |= go; }
                if (x, y) != (x0, y0) { bits |= back; }
                let c = cells.entry((x, y)).or_insert((0, true, l.style));
                c.0 |= bits; c.1 &= l.dashed; c.2 = l.style;
                if end { break; }
                x += dx; y += dy;
            }
        }
    }
    let a = buf.area;
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < a.width as i32 && y < a.height as i32;
    for ((x, y), (b, d, s)) in cells {
        if inside(x, y) { buf[(x as u16, y as u16)].set_char(glyph(b, d)).set_style(s); }
    }
    for b in boxes {
        let r = b.rect;
        if b.border {
            use ratatui::widgets::{Block, BorderType, Widget};
            Block::bordered().border_type(BorderType::Rounded).border_style(b.style).render(r.intersection(a), buf);
            for (i, t) in b.text.iter().enumerate() { buf.set_stringn(r.x + 1, r.y + 1 + i as u16, t, r.width as usize - 2, b.style); }
        } else {
            for (i, t) in b.text.iter().enumerate() { buf.set_stringn(r.x, r.y + i as u16, format!("{t:<w$}", w = r.width as usize), r.width as usize, b.style); }
        }
    }
    for l in order.iter().filter(|l| l.arrow && l.points.len() > 1) {
        let (p, q) = (l.points[l.points.len() - 2], l.points[l.points.len() - 1]);
        let c = match ((q.0 - p.0).signum(), (q.1 - p.1).signum()) { (1, _) => '▶', (-1, _) => '◀', (_, 1) => '▼', _ => '▲' };
        if inside(q.0, q.1) { buf[(q.0 as u16, q.1 as u16)].set_char(c).set_style(l.style); }
    }
}

pub fn to_text(buf: &Buffer) -> String {
    let mut out = String::new();
    for y in 0..buf.area.height {
        let mut line = String::new();
        let mut skip = 0;
        for x in 0..buf.area.width {
            if skip > 0 { skip -= 1; continue; }
            let s = buf[(x, y)].symbol();
            skip = s.width().saturating_sub(1);
            line.push_str(s);
        }
        out.push_str(line.trim_end()); out.push('\n');
    }
    out
}
pub fn hot() -> Style { Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD) }

/// Writes `<name>.dump` (JSON: rows and box rectangles) for data/trace.py.
pub fn dump(name: &str, rows: &str, boxes: &[(u32, i32, i32, i32, i32)]) {
    let v = serde_json::json!({ "rows": rows.lines().collect::<Vec<_>>(),
        "boxes": boxes.iter().map(|b| serde_json::json!([b.0, b.1, b.2, b.3, b.4])).collect::<Vec<_>>() });
    std::fs::write(format!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../out/{}.dump"), name), v.to_string()).unwrap();
}
pub fn has(a: &str) -> bool { std::env::args().any(|x| x == a) }
