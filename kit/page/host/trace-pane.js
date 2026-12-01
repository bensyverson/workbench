// The generated Traces pane: what a part's traces draw, and nothing for a pane that is closed (its history is kept
// by the session whether or not it is drawn).

/**
 * @param {boolean} open  whether the pane is open
 * @param {string} part
 * @param {{ path: string, value: number }[]} traces
 * @param {(key: string) => { T: number, y: number }[]} history  a key's points to draw
 * @returns {{ path: string, value: number, pts: { x: number, y: number }[] }[] | null}  null for a closed pane
 */
export function traceRows(open, part, traces, history) {
  if (!open) return null;
  return traces.map((t) => ({ path: t.path, value: t.value, pts: history(`${part}/${t.path}`).map((q) => ({ x: q.T, y: q.y })) }));
}
