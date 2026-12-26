use ascii_dag::{Direction, Graph, LayoutConfig, QUALITY, RenderOptions};
use common::*;
use std::time::Instant;

fn main() {
    let d = load();
    let links = flow_links(&d);
    let w = arg("box", 24);
    let mut g = Graph::new();
    let used: std::collections::BTreeSet<u32> = links.iter().flat_map(|e| [e.0, e.1]).collect();
    let labels: Vec<(usize, String)> = used.iter().map(|n| (*n as usize, label(&d.tickets[n], w))).collect();
    for (n, l) in &labels { g.add_node(*n, l.as_str()); }
    for (a, b) in &links { g.add_edge(*a as usize, *b as usize, None); }
    g.set_crossing_pipeline(QUALITY);
    let mut c = LayoutConfig::standard();
    c.direction = if std::env::args().any(|a| a == "tb") { Direction::TopDown } else { Direction::LeftRight };
    c.node_spacing = arg("gap", 1);
    let t0 = Instant::now();
    let ir = g.compute_layout_with_config(&c);
    let dt = t0.elapsed();
    let s = ir.render_string(&RenderOptions::plain());
    let width = s.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    println!("layout {:?}, {} columns x {} rows", dt, width, s.lines().count());
    if std::env::args().any(|a| a == "ir") {
        for n in ir.nodes() { println!("{} {},{} {}x{}", n.id, n.x, n.y, n.width, n.height); }
        for e in ir.edges() { println!("{}->{} {:?}", e.from_id, e.to_id, e.path); }
        return;
    }
    print!("{s}");
    let name = format!("ascii-dag{}{}", if has("tb") { "-tb" } else { "" }, if has("all") { "-all" } else { "" });
    dump(&name, &s, &ir.nodes().iter().map(|n| (n.id as u32, n.x as i32, n.y as i32, n.width as i32, n.height as i32)).collect::<Vec<_>>());
}
