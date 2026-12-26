//! Rings in a graph whose nodes are counted from zero.

/// Every group of nodes that can all reach each other, if it has more than one. Rings that share
/// a node are one group. Each group is sorted.
///
/// This is Tarjan's algorithm without recursion, because a chain can be thousands long.
pub fn rings(count: usize, next: impl Fn(usize) -> Vec<usize>) -> Vec<Vec<usize>> {
    const UNSEEN: usize = usize::MAX;
    let mut order = vec![UNSEEN; count];
    let mut lowest = vec![0; count];
    let mut on_stack = vec![false; count];
    let mut stack = vec![];
    let mut found = vec![];
    let mut seen = 0;
    for root in 0..count {
        if order[root] != UNSEEN {
            continue;
        }
        let mut path: Vec<(usize, Vec<usize>)> = vec![];
        let mut enter = Some(root);
        loop {
            if let Some(node) = enter.take() {
                order[node] = seen;
                lowest[node] = seen;
                seen += 1;
                stack.push(node);
                on_stack[node] = true;
                path.push((node, next(node)));
            }
            let Some((node, rest)) = path.last_mut() else {
                break;
            };
            let node = *node;
            if let Some(to) = rest.pop() {
                if order[to] == UNSEEN {
                    enter = Some(to);
                } else if on_stack[to] {
                    lowest[node] = lowest[node].min(order[to]);
                }
                continue;
            }
            path.pop();
            if let Some((before, _)) = path.last() {
                lowest[*before] = lowest[*before].min(lowest[node]);
            }
            if lowest[node] == order[node] {
                let start = stack.iter().rposition(|&other| other == node).unwrap_or(0);
                let mut ring = stack.split_off(start);
                for &member in &ring {
                    on_stack[member] = false;
                }
                if ring.len() > 1 {
                    ring.sort_unstable();
                    found.push(ring);
                }
            }
        }
    }
    found.sort_unstable();
    found
}
