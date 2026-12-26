use common::*;
use rataflow::*;
use ratatui::{Terminal, backend::TestBackend};
use std::collections::{BTreeMap, BTreeSet};

fn dump_flow(flow: &mut Flow<TextContent, StepEdge>, used: &BTreeSet<u32>, w: u16, h: u16, name: &str) {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| f.render_widget(&mut *flow, f.area())).unwrap();
    let boxes: Vec<_> = used.iter().filter_map(|n| flow.node_terminal_rect(&n.to_string()).map(|r| (*n, r.0, r.1, r.2 - r.0, r.3 - r.1))).collect();
    let s = to_text(t.backend().buffer());
    print!("{s}");
    dump(name, &s, &boxes);
}

fn main() {
    let d = load();
    let bw = arg("box", 24);
    if has("web") { return web(&d, bw); }
    let links = flow_links(&d);
    let used: BTreeSet<u32> = links.iter().flat_map(|e| [e.0, e.1]).collect();
    let nodes: Vec<Node<TextContent>> = used.iter().map(|n| Node::from_text(n.to_string(), (0.0, 0.0), label(&d.tickets[n], bw))).collect();
    let edges: Vec<Edge<StepEdge>> = links.iter().map(|(a, b)| Edge::new(format!("{a}-{b}"), a.to_string(), b.to_string())).collect();
    let mut flow: Flow<TextContent, StepEdge> = Flow::with_graph(nodes, edges).unwrap();
    let t0 = std::time::Instant::now();
    let vertical = has("tb");
    if has("sugiyama") {
        flow.apply_layout(if vertical { Sugiyama::vertical() } else { Sugiyama::horizontal() });
    } else {
        let l = if vertical { Dagre::vertical() } else { Dagre::horizontal() };
        flow.apply_layout(l.with_node_spacing(1.0).with_rank_spacing(6.0));
    }
    println!("layout {:?}", t0.elapsed());
    let (mut mx, mut my) = (0.0f64, 0.0f64);
    for n in &used { let r = flow.node_bounds(&n.to_string()).unwrap(); mx = mx.max(r.x() + r.width()); my = my.max(r.y() + r.height()); }
    println!("world size {mx:.0} x {my:.0}");
    let name = if has("sugiyama") { "rataflow-sugiyama" } else { "rataflow-dagre" };
    dump_flow(&mut flow, &used, mx as u16 + 3, my as u16 + 3, name);
}

/// The Web with our own fixed-side positions, drawn and navigated by rataflow.
fn web(d: &Data, bw: usize) {
    let c = arg("c", 199) as u32;
    let mut at: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    let mut edges: Vec<Edge<StepEdge>> = vec![];
    let side = |v: Vec<u32>, x: f64, at: &mut BTreeMap<u32, (f64, f64)>| { let k = v.len() as f64; for (i, n) in v.iter().enumerate() { at.insert(*n, (x, 14.0 + (i as f64 - (k - 1.0) / 2.0) * 4.0)); } };
    let (w, gap) = (bw as f64 + 2.0, 10.0);
    side(d.deps.iter().filter(|e| e.1 == c).map(|e| e.0).collect(), 0.0, &mut at);
    side(d.deps.iter().filter(|e| e.0 == c).map(|e| e.1).collect(), 2.0 * (w + gap), &mut at);
    at.insert(c, (w + gap, 14.0));
    for e in &d.subs { if e.1 == c { at.insert(e.0, (w + gap, 2.0)); } }
    for (i, e) in d.text.iter().filter(|e| e.0 == c || e.1 == c).enumerate() { at.insert(if e.0 == c { e.1 } else { e.0 }, (w + gap, 24.0 + 4.0 * i as f64)); }
    for (a, b) in d.deps.iter().chain(&d.subs).chain(&d.text).filter(|e| e.0 == c || e.1 == c) {
        let mut st = EdgeStyle::default();
        let mut e = Edge::new(format!("{a}-{b}"), a.to_string(), b.to_string()).with_source_handle(Some("s-right".into())).with_target_handle(Some("t-left".into()));
        if d.text.contains(&(*a, *b)) { st = EdgeStyle::dotted().with_no_markers(); e = e.with_source_handle(Some("s-bottom".into())).with_target_handle(Some("t-top".into())); }
        if d.subs.contains(&(*a, *b)) { e = e.with_source_handle(Some("s-bottom".into())).with_target_handle(Some("t-top".into())); }
        edges.push(e.with_content(StepEdge::default().with_style(st)));
    }
    let side_handles = |n: Node<TextContent>| n.with_handles(vec![Handle::target(HandlePosition::Left).with_id("t-left").with_hidden(true), Handle::source(HandlePosition::Right).with_id("s-right").with_hidden(true),
        Handle::target(HandlePosition::Top).with_id("t-top").with_hidden(true), Handle::source(HandlePosition::Bottom).with_id("s-bottom").with_hidden(true)]);
    let nodes = at.iter().map(|(n, p)| side_handles(Node::from_text(n.to_string(), *p, label(&d.tickets[n], bw)))).collect();
    let mut flow: Flow<TextContent, StepEdge> = Flow::with_graph(nodes, edges).unwrap();
    flow.select_node(&c.to_string());
    let used: BTreeSet<u32> = at.keys().copied().collect();
    dump_flow(&mut flow, &used, 110, 30, "rataflow-web");
    for dir in [Direction::Left, Direction::Up, Direction::Down] {
        flow.select_node_in_direction(dir);
        println!("{dir:?} -> #{}", flow.first_selected_node_id().unwrap());
    }
}
