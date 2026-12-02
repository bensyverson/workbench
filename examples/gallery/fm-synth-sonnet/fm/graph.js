// The operator graph: edges are [from, to], "from modulates to". Shared by the Grammar (to
// refuse a cycle) and the renderer (to compute modulators first).

// Names in an order where every modulator comes before the operators it feeds, or null
// when the graph has a cycle.
export function order(names, edges) {
  const indegree = {};
  for (const n of names) indegree[n] = 0;
  for (const [, to] of edges) indegree[to] += 1;
  const ready = names.filter((n) => indegree[n] === 0);
  const out = [];
  while (ready.length > 0) {
    const n = ready.shift();
    out.push(n);
    for (const [from, to] of edges) {
      if (from !== n) continue;
      indegree[to] -= 1;
      if (indegree[to] === 0) ready.push(to);
    }
  }
  return out.length === names.length ? out : null;
}
