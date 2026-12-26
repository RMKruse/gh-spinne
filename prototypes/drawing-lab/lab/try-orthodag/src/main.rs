use common::*;
use orthodag::{Crossing, Graph, Node, NodeId, Options};
use ratatui::{Terminal, backend::TestBackend, layout::Rect, style::{Color, Style}};
use std::collections::BTreeMap;

fn main() {
    let d = load();
    let links = flow_links(&d);
    let w = arg("box", 24);
    let mut g = Graph::new();
    let mut ids: BTreeMap<u32, NodeId> = BTreeMap::new();
    let used: std::collections::BTreeSet<u32> = links.iter().flat_map(|e| [e.0, e.1]).collect();
    for n in &used { ids.insert(*n, g.add_node(Node::new(label(&d.tickets[n], w)))); }
    // tag = blocker: one logical flow per blocker, or per blocked ticket, or none
    let tag = std::env::args().find(|a| a.starts_with("tag=")).unwrap_or("tag=none".into());
    for (a, b) in &links {
        match &tag[4..] {
            "from" => { g.add_tagged_edge(ids[a], ids[b], [a.to_string()]).unwrap(); }
            "to" => { g.add_tagged_edge(ids[a], ids[b], [b.to_string()]).unwrap(); }
            _ => { g.add_edge(ids[a], ids[b]).unwrap(); }
        }
    }
    let mut o = Options::new();
    if arg("width", 0) > 0 { o = o.width(arg("width", 0)); }
    if std::env::args().any(|a| a == "bridge") { o = o.crossings(Crossing::Bridge); }
    let t0 = std::time::Instant::now();
    let dr = orthodag::layout(&g, o);
    let dt = t0.elapsed();
    println!("layout {:?}, size {:?}, score {}", dt, dr.size(), orthodag::score_with(&g, o).record());
    if std::env::args().any(|a| a == "raw") { let t = orthodag::draw_with(&g, o); print!("{t}");
        let rev: BTreeMap<NodeId, u32> = ids.iter().map(|(n, i)| (*i, *n)).collect();
        dump(if has("all") { "orthodag-all" } else { "orthodag" }, &t, &dr.boxes().map(|b| (rev[&b.node], b.rect.x, b.rect.y, b.rect.w, b.rect.h)).collect::<Vec<_>>()); return; }

    // the same geometry through our own painter, in a Ratatui TestBackend
    let sel = arg("sel", 0) as u32;
    let rev: BTreeMap<NodeId, u32> = ids.iter().map(|(n, i)| (*i, *n)).collect();
    let boxes: Vec<PBox> = dr.boxes().map(|b| {
        let n = rev[&b.node];
        let r = b.rect;
        PBox { rect: Rect::new(r.x as u16, r.y as u16, r.w as u16, r.h as u16), text: vec![label(&d.tickets[&n], r.w as usize - 2)],
            style: if n == sel { hot() } else { Style::new() }, border: true }
    }).collect();
    let lines: Vec<PLine> = dr.routes().map(|r| {
        let e = g.edge(r.edge).unwrap();
        let near = rev[&e.from()] == sel || rev[&e.to()] == sel;
        PLine { points: r.points.to_vec(), dashed: std::env::args().any(|a| a == "dash") && near, style: if near { hot() } else { Style::new().fg(Color::DarkGray) }, arrow: true, on_top: near }
    }).collect();
    let (fw, fh) = dr.size();
    let mut t = Terminal::new(TestBackend::new(fw as u16, fh as u16)).unwrap();
    t.draw(|f| paint(f.buffer_mut(), &boxes, &lines)).unwrap();
    print!("{}", to_text(t.backend().buffer()));
}
