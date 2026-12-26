//! Rails as Ratatui lines, with every link of one selected ticket highlighted.
//! Prints the picture and, beside it, only the highlighted cells.
use common::*;
use ratatui::{Terminal, backend::TestBackend, style::{Color, Style}, text::{Line, Span, Text}};
use renderdag::{Ancestor, pipeline::GraphTextRenderer};
use std::sync::Arc;

fn main() {
    let d = load();
    let links = flow_links(&d);
    let sel = arg("sel", 179) as u32;
    let mut v: Vec<u32> = links.iter().flat_map(|e| [e.0, e.1]).collect(); v.sort_by_key(|n| (d.tickets[n].level, *n)); v.dedup();
    // line id 1 = a link of the selected ticket, 0 = any other
    let mut r = GraphTextRenderer::<u32>::default().configure(|o| o.min_row_height = 1)
        .with_line_id_allocator(Some(Arc::new(move |c| match c.parent { Ancestor::Parent(p) | Ancestor::Ancestor(p) => (*c.node == sel || *p == sel) as usize, _ => 0 })));
    let mut lines = vec![];
    for n in v {
        let to = links.iter().filter(|e| e.0 == n).map(|e| Ancestor::Parent(e.1)).collect();
        let t = &d.tickets[&n];
        for l in r.next_lines(n, to, &mark(&t.state).to_string(), &format!("#{n} {}", clip(&t.title, 40))) {
            lines.push(Line::from(l.into_iter().map(|(s, id)| Span::styled(s, match id { Some(1) => hot(), Some(_) => Style::new().fg(Color::DarkGray), None if n == sel => hot(), None => Style::new() })).collect::<Vec<_>>()));
        }
    }
    let h = lines.len() as u16;
    let mut t = Terminal::new(TestBackend::new(64, h)).unwrap();
    t.draw(|f| f.render_widget(Text::from(lines), f.area())).unwrap();
    let b = t.backend().buffer();
    let only: Vec<String> = (0..h).map(|y| (0..64).map(|x| if b[(x, y)].fg == Color::Yellow { b[(x, y)].symbol() } else { " " }).collect::<String>()).collect();
    for (l, o) in to_text(b).lines().zip(only) { println!("{l:<64}┃{}", o.trim_end()); }
}
