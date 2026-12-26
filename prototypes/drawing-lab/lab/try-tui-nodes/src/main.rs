use common::*;
use ratatui::{Terminal, backend::TestBackend, widgets::{Paragraph, StatefulWidget, Widget}};
use tui_nodes::{Connection, NodeGraph, NodeLayout};
use std::collections::BTreeMap;

fn main() {
    let d = load();
    let links = flow_links(&d);
    let w = arg("box", 24);
    let used: std::collections::BTreeSet<u32> = links.iter().flat_map(|e| [e.0, e.1]).collect();
    let ix: BTreeMap<u32, usize> = used.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let labels: Vec<String> = used.iter().map(|n| label(&d.tickets[n], w)).collect();
    let (mut ins, mut outs) = (BTreeMap::<u32, usize>::new(), BTreeMap::<u32, usize>::new());
    // one port per blocker; all outgoing links share port 0
    let conns: Vec<Connection> = links.iter().map(|(a, b)| {
        let p = ins.entry(*b).or_default(); *p += 1; outs.entry(*a).or_insert(1);
        Connection::new(ix[a], 0, ix[b], *p - 1)
    }).collect();
    let nodes: Vec<NodeLayout> = used.iter().map(|n| NodeLayout::new((w as u16 + 2, 2 + (*ins.get(n).unwrap_or(&1)).max(1) as u16))).collect();
    let (cw, ch) = (arg("cw", 330) as u16, arg("ch", 80) as u16);
    let mut g = NodeGraph::new(nodes, conns, cw as usize, ch as usize);
    let t0 = std::time::Instant::now();
    g.calculate();
    println!("layout+routing {:?}; unrouted links (alias letters): {}", t0.elapsed(), g.conn_layout.alias_connections.keys().filter(|k| k.0).count());
    let mut boxes = vec![];
    let mut t = Terminal::new(TestBackend::new(cw, ch)).unwrap();
    t.draw(|f| {
        let zones = g.split(f.area());
        for (i, n) in used.iter().enumerate() { let z = zones[i]; if z.width > 0 { boxes.push((*n, z.x as i32 - 1, z.y as i32 - 1, z.width as i32 + 2, z.height as i32 + 2)); } }
        let a = f.area();
        StatefulWidget::render(g, a, f.buffer_mut(), &mut ());
        for (i, z) in zones.iter().enumerate() { Paragraph::new(labels[i].as_str()).render(*z, f.buffer_mut()); }
    }).unwrap();
    println!("placed {} of {} tickets", boxes.len(), used.len());
    let s = to_text(t.backend().buffer());
    print!("{s}"); dump("tui-nodes", &s, &boxes);
}
