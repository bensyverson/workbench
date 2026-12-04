// The operator graph: edges are [from, to], "from modulates to".

export function indexOfName(names, name) {
  for (let i = 0; i < names.length; i++) {
    if (names[i] === name) return i;
  }
  return -1;
}

// As many names as can be put in an order where every modulator comes before the operators it
// feeds: all of them, unless there is a cycle.
export function sortedNames(names, edges) {
  const indegree = [];
  for (let i = 0; i < names.length; i++) indegree.push(0);
  for (const edge of edges) {
    const to = indexOfName(names, edge[1] ?? "");
    if (to >= 0) indegree[to] = (indegree[to] ?? 0) + 1;
  }
  // `out` is also the queue: what is at or past `head` is ready and not yet followed.
  const out = [];
  for (const n of names) {
    if ((indegree[indexOfName(names, n)] ?? 0) === 0) out.push(n);
  }
  let head = 0;
  while (head < out.length) {
    const n = out[head] ?? "";
    head += 1;
    for (const edge of edges) {
      if ((edge[0] ?? "") !== n) continue;
      const target = edge[1] ?? "";
      const to = indexOfName(names, target);
      if (to < 0) continue;
      const left = (indegree[to] ?? 0) - 1;
      indegree[to] = left;
      if (left === 0) out.push(target);
    }
  }
  return out;
}

// The sorted names, or null on a cycle.
export function order(names, edges) {
  const out = sortedNames(names, edges);
  return out.length === names.length ? out : null;
}

// order's answer as a record: the kit will not give a list made at run time as an optional result.
export function orderResult(names, edges) {
  const out = sortedNames(names, edges);
  return { cyclic: out.length !== names.length, names: out };
}
