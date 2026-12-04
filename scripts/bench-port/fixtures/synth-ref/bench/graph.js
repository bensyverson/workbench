// @ts-nocheck
// The synth reference: graph.js and patch.js's orderedOps. The original's object of in-degrees is a list beside
// `names`, and its queue is a list read by a moving head.
const at = (names, name) => {
  for (let i = 0; i < names.length; i++) if (names[i] === name) return i;
  return -1;
};

export function order(names, edges) {
  const indegree = [];
  for (let i = 0; i < names.length; i++) indegree.push(0);
  // `for…of`, not an index: a call handed `names` ends an index loop's narrowing when a caller built `names` by pushing
  for (const edge of edges) {
    const k = at(names, edge[1] ?? "");
    indegree[k] = (indegree[k] ?? 0) + 1;
  }
  const ready = [];
  for (let i = 0; i < names.length; i++) if (indegree[i] === 0) ready.push(names[i]);
  const out = [];
  let head = 0;
  while (head < ready.length) {
    const n = ready[head] ?? "";
    head += 1;
    out.push(n);
    for (const edge of edges) {
      if ((edge[0] ?? "") !== n) continue;
      const to = edge[1] ?? "";
      const k = at(names, to);
      indegree[k] = (indegree[k] ?? 0) - 1;
      if (indegree[k] === 0) ready.push(to);
    }
  }
  return { ok: out.length === names.length, names: out };
}
