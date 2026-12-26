//! PROTOTYPE. Line painter for the boxes, taken from the Flow prototype.
use ratatui::{buffer::Buffer, style::Style};
use std::collections::BTreeMap;

pub struct PLine { pub points: Vec<(i32, i32)>, pub style: Style, pub on_top: bool, pub arrow: bool }
const N: u8 = 1; const E: u8 = 2; const S: u8 = 4; const W: u8 = 8;
fn glyph(b: u8) -> char {
    match b {
        x if x & (E | W) == 0 => '│', x if x & (N | S) == 0 => '─',
        x if x == E | S => '╭', x if x == S | W => '╮', x if x == N | E => '╰', x if x == N | W => '╯',
        x if x == N | E | S => '├', x if x == N | W | S => '┤', x if x == E | S | W => '┬', x if x == N | E | W => '┴',
        _ => '┼',
    }
}
pub fn lines(buf: &mut Buffer, lines: &[PLine]) {
    let mut order: Vec<&PLine> = lines.iter().collect();
    order.sort_by_key(|l| l.on_top);
    let mut cells: BTreeMap<(i32, i32), (u8, Style)> = BTreeMap::new();
    for l in &order { for p in l.points.windows(2) {
        let ((mut x, mut y), end) = (p[0], p[1]);
        let (dx, dy) = ((end.0 - x).signum(), (end.1 - y).signum());
        let (go, back) = match (dx, dy) { (1, _) => (E, W), (-1, _) => (W, E), (_, 1) => (S, N), _ => (N, S) };
        loop {
            let c = cells.entry((x, y)).or_insert((0, l.style));
            if (x, y) != end { c.0 |= go; } if (x, y) != p[0] { c.0 |= back; }
            c.1 = l.style;
            if (x, y) == end { break; }
            x += dx; y += dy;
        }
    } }
    let a = buf.area;
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < a.width as i32 && y < a.height as i32;
    for ((x, y), (b, s)) in cells { if inside(x, y) { buf[(x as u16, y as u16)].set_char(glyph(b)).set_style(s); } }
    for l in order.into_iter().filter(|l| l.arrow) { if let Some(q) = l.points.last() { if inside(q.0, q.1) { buf[(q.0 as u16, q.1 as u16)].set_char('▶').set_style(l.style); } } }
}
