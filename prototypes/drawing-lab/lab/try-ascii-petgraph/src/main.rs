use ascii_petgraph::{BoxBorder, RenderedGraph};
use common::*;
use petgraph::graph::DiGraph;
use std::collections::{BTreeMap, BTreeSet};

fn main() {
    let d = load();
    let centre = arg("web", 0) as u32;
    let links: Vec<(u32, u32)> = if centre > 0 {
        d.deps.iter().chain(&d.subs).chain(&d.text).filter(|e| e.0 == centre || e.1 == centre).copied().collect()
    } else { flow_links(&d) };
    let used: BTreeSet<u32> = links.iter().flat_map(|e| [e.0, e.1]).collect();
    let mut g = DiGraph::<String, &str>::new();
    let ix: BTreeMap<u32, _> = used.iter().map(|n| (*n, g.add_node(label(&d.tickets[n], arg("box", 24))))).collect();
    for (a, b) in &links { g.add_edge(ix[a], ix[b], ""); }
    let mut r = RenderedGraph::builder().graph(g).border_style(BoxBorder::Rounded).build();
    let t0 = std::time::Instant::now();
    r.run_simulation();
    println!("simulation {:?}, {} iterations", t0.elapsed(), r.iterations());
    let grid = r.render_to_grid();
    println!("size {:?}", grid.size());
    print!("{}", grid.to_string().lines().map(|l| l.trim_end().to_string() + "\n").collect::<String>());
}
