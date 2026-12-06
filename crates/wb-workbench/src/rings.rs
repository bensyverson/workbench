//! Loops among parts: S115 (port wires with no delay) and S117 (param wires alone).

use std::collections::VecDeque;

struct T<'a> {
    index: Vec<Option<usize>>,
    low: Vec<usize>,
    on: Vec<bool>,
    stack: Vec<usize>,
    count: usize,
    comps: Vec<Vec<usize>>,
    next: &'a dyn Fn(usize) -> Vec<usize>,
}

fn visit(t: &mut T, v: usize) {
    t.index[v] = Some(t.count);
    t.low[v] = t.count;
    t.count += 1;
    t.stack.push(v);
    t.on[v] = true;
    for w in (t.next)(v) {
        match t.index[w] {
            None => {
                visit(t, w);
                t.low[v] = t.low[v].min(t.low[w]);
            }
            Some(i) if t.on[w] => t.low[v] = t.low[v].min(i),
            _ => {}
        }
    }
    if Some(t.low[v]) == t.index[v] {
        let mut comp = Vec::new();
        while let Some(w) = t.stack.pop() {
            t.on[w] = false;
            comp.push(w);
            if w == v {
                break;
            }
        }
        if comp.len() > 1 {
            t.comps.push(comp);
        }
    }
}

/// The loops among `n` parts joined by `edges` (producer, consumer): each strongly connected set of
/// two or more parts as the shortest way round from its earliest part, `[a, b, ..., a]`. The same
/// wiring gives the same loop whatever order the wires are written in.
pub fn rings(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let next = |a: usize| -> Vec<usize> {
        let mut v: Vec<usize> = edges.iter().filter(|e| e.0 == a).map(|e| e.1).collect();
        v.sort_unstable();
        v
    };
    let mut t = T {
        index: vec![None; n],
        low: vec![0; n],
        on: vec![false; n],
        stack: Vec::new(),
        count: 0,
        comps: Vec::new(),
        next: &next,
    };
    for v in 0..n {
        if t.index[v].is_none() {
            visit(&mut t, v);
        }
    }
    let mut out = Vec::new();
    for mut comp in std::mem::take(&mut t.comps) {
        comp.sort_unstable();
        let start = comp[0];
        let mut came: Vec<Option<usize>> = vec![None; n];
        let mut seen = vec![false; n];
        seen[start] = true;
        let mut queue = VecDeque::from([start]);
        let mut found: Option<Vec<usize>> = None;
        'search: while let Some(at) = queue.pop_front() {
            for to in next(at) {
                if !comp.contains(&to) {
                    continue;
                }
                if to == start {
                    let mut path = vec![at];
                    let mut p = at;
                    while p != start {
                        p = came[p].unwrap_or(start);
                        path.push(p);
                    }
                    path.reverse();
                    path.push(start);
                    found = Some(path);
                    break 'search;
                }
                if !seen[to] {
                    seen[to] = true;
                    came[to] = Some(at);
                    queue.push_back(to);
                }
            }
        }
        out.push(found.unwrap_or_else(|| vec![start, start]));
    }
    out
}
