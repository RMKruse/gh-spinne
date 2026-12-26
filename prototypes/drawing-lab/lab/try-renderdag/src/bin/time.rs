use common::*; use renderdag::{Ancestor, pipeline::GraphTextRenderer};
fn main(){ let d=load(); let links=flow_links(&d); let mut v:Vec<u32>=links.iter().flat_map(|e|[e.0,e.1]).collect(); v.sort_by_key(|n|(d.tickets[n].level,*n)); v.dedup();
 let t=std::time::Instant::now(); let mut r=GraphTextRenderer::<u32>::default().configure(|o|o.min_row_height=1); let mut k=0;
 for n in &v { k+=r.next_text(*n, links.iter().filter(|e|e.0==*n).map(|e|Ancestor::Parent(e.1)).collect(), "o", "x").lines().count(); }
 println!("{} tickets, {k} rows, {:?}", v.len(), t.elapsed()); }
