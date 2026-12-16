//! Layered layout: each node's layer is its longest path from a source
//! (cycles are broken by ignoring back edges found during DFS).

/// Layer and position-within-layer for each node.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub layer: Vec<usize>,
    pub order: Vec<usize>,
    pub layers: usize,
    pub widest: usize,
}

pub fn layout(n: usize, edges: &[(usize, usize)]) -> Layout {
    // Find back edges with an iterative DFS so cycles do not loop forever.
    let mut adj = vec![Vec::new(); n];
    for &(a, b) in edges {
        if a != b {
            adj[a].push(b);
        }
    }
    let mut state = vec![0u8; n]; // 0 new, 1 on stack, 2 done
    let mut forward = vec![Vec::new(); n];
    for root in 0..n {
        if state[root] != 0 {
            continue;
        }
        let mut stack = vec![(root, 0usize)];
        state[root] = 1;
        while let Some((v, i)) = stack.pop() {
            if i < adj[v].len() {
                stack.push((v, i + 1));
                let w = adj[v][i];
                match state[w] {
                    0 => {
                        forward[v].push(w);
                        state[w] = 1;
                        stack.push((w, 0));
                    }
                    2 => forward[v].push(w),
                    _ => {} // back edge: skip
                }
            } else {
                state[v] = 2;
            }
        }
    }
    // Longest-path layering over the DAG (relax repeatedly; n is small).
    let mut layer = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for v in 0..n {
            for &w in &forward[v] {
                if layer[w] < layer[v] + 1 {
                    layer[w] = layer[v] + 1;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let layers = layer.iter().max().map_or(0, |m| m + 1);
    let mut counts = vec![0usize; layers.max(1)];
    let mut order = vec![0usize; n];
    for v in 0..n {
        order[v] = counts[layer[v]];
        counts[layer[v]] += 1;
    }
    Layout {
        layer,
        order,
        layers,
        widest: counts.into_iter().max().unwrap_or(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_chain_branch_and_cycle() {
        let l = layout(4, &[(0, 1), (1, 2), (0, 3)]);
        assert_eq!(l.layer, vec![0, 1, 2, 1]);
        assert_eq!(l.widest, 2);
        let c = layout(3, &[(0, 1), (1, 2), (2, 0)]);
        assert_eq!(c.layer, vec![0, 1, 2]);
        assert_eq!(layout(2, &[]).layers, 1);
    }
}
