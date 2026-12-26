use common::*;
use renderdag::{Ancestor, pipeline::{GraphTextRenderer, coloring}};
use std::collections::{BTreeMap, BTreeSet};

/// Orders so that every blocker comes before what it frees.
/// `dfs`: continue with what the last ticket just freed, so rails stay short. `level`: by level.
fn order(d: &Data, links: &[(u32, u32)], mode: &str) -> Vec<u32> {
    let used: BTreeSet<u32> = links.iter().flat_map(|e| [e.0, e.1]).collect();
    if mode == "level" { let mut v: Vec<u32> = used.into_iter().collect(); v.sort_by_key(|n| (d.tickets[n].level, *n)); return v; }
    let mut open: BTreeMap<u32, usize> = used.iter().map(|n| (*n, links.iter().filter(|e| e.1 == *n).count())).collect();
    let (mut out, mut stack) = (vec![], vec![]);
    // start with the ready ticket that has the longest way to go, keep short ones for last
    let mut roots: Vec<u32> = used.iter().filter(|n| open[n] == 0).copied().collect();
    let mut by: Vec<u32> = used.iter().copied().collect(); by.sort_by_key(|n| std::cmp::Reverse(d.tickets[n].level));
    let mut far: BTreeMap<u32, usize> = BTreeMap::new();
    for n in by { let v = links.iter().filter(|e| e.0 == n).map(|e| 1 + far[&e.1]).max().unwrap_or(0); far.insert(n, v); }
    roots.sort_by_key(|n| far[n]);
    stack.extend(roots);
    while let Some(n) = stack.pop() {
        out.push(n);
        let mut freed: Vec<u32> = links.iter().filter(|e| e.0 == n).filter_map(|e| { let c = open.get_mut(&e.1).unwrap(); *c -= 1; (*c == 0).then_some(e.1) }).collect();
        freed.sort_by_key(|n| far[n]);
        stack.extend(freed);
    }
    out
}

fn main() {
    let d = load();
    let links = flow_links(&d);
    let mode = if has("level") { "level" } else { "dfs" };
    let sel = arg("sel", 0) as u32;
    let w = arg("title", 60);
    let mut r = GraphTextRenderer::<u32>::default().configure(|o| { o.min_row_height = 1; o.graph_row_shape_style.column_spacing = arg("space", 1); })
        .with_line_id_allocator(None);
    let _ = coloring::COLOR_RULE_PRESETS;
    let (mut rows, mut width) = (0, 0);
    let (mut all, mut boxes) = (String::new(), vec![]);
    for n in order(&d, &links, mode) {
        // "parents" of a row are the tickets it frees: they come further down
        let mut to: Vec<u32> = links.iter().filter(|e| e.0 == n).map(|e| e.1).collect(); to.sort();
        let dashed = |t: u32| sel != 0 && (n == sel || t == sel);
        let p = to.iter().map(|t| if dashed(*t) { Ancestor::Ancestor(*t) } else { Ancestor::Parent(*t) }).collect();
        let t = &d.tickets[&n];
        let s = r.next_text(n, p, &mark(&t.state).to_string(), &format!("#{} {}", n, clip(&t.title, w)));
        for l in s.lines() {
            if let Some(p) = l.find(&format!("#{n} ")) { // rails only, so that titles do not confuse the reader check
                let m = mark(&t.state); let g = l.chars().position(|c| c == m).unwrap();
                boxes.push((n, g as i32, rows, 1, 1)); all.push_str(&l[..p]);
            } else { all.push_str(l); }
            all.push('\n'); rows += 1; width = width.max(l.chars().count());
        }
        print!("{s}");
    }
    let name = format!("renderdag-{mode}-tb{}", if has("all") { "-all" } else { "" });
    if sel == 0 && !has("whole") { dump(&name, &all, &boxes); }
    println!("{mode}: {rows} rows, {width} columns");
}
