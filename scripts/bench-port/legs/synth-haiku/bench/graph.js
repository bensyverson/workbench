// The operator graph (original/graph.js): names in an order where every modulator comes before what it feeds,
// or null on a cycle. Kahn's queue, with the queue as a list and a head index (the original's shift()).

// The index of `name` in `names`, or -1.
function indexOfName(names, name) {
  for (let i = 0; i < names.length; i++) {
    if (names[i] === name) return i;
  }
  return -1;
}

// The order as a growable list (null on a cycle is decided by the caller, from the length).
export function orderList(names, edges) {
  const indeg = [];
  for (let i = 0; i < names.length; i++) indeg.push(0);
  for (const e of edges) {
    const to = indexOfName(names, e[1]);
    indeg[to] = (indeg[to] ?? 0) + 1;
  }
  const ready = [];
  for (let i = 0; i < names.length; i++) {
    if ((indeg[i] ?? 0) === 0) ready.push(i);
  }
  const out = [];
  let head = 0;
  while (head < ready.length) {
    const n = ready[head] ?? 0;
    head += 1;
    out.push(names[n] ?? "");
    for (const e of edges) {
      if (e[0] !== (names[n] ?? "")) continue;
      const to = indexOfName(names, e[1]);
      indeg[to] = (indeg[to] ?? 0) - 1;
      if (indeg[to] === 0) ready.push(to);
    }
  }
  return out;
}

// The result as a flag and the names: the kit will not return a built list as an optional list (see proposals.js).
export function order(names, edges) {
  const out = orderList(names, edges);
  return { ok: out.length === names.length, names: out };
}
