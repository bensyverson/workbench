// A patch is the plain data the synth needs. It comes from a built record (render.js, the
// file action) or from the run's state (the views), so a view draws what the Program plays.
import { order } from "./graph.js";

export function patchOfRecord(record) {
  const ops = Object.keys(record.ops).map((name) => {
    const [shape, env] = record.ops[name];
    return { name, ...shape, heard: record.heard.includes(name), env: { ...record.envs[env] } };
  });
  return {
    name: record.name, settings: { ...record.settings }, ops,
    mods: record.mod.map(([from, to, amount]) => ({ from, to, amount })),
    phrase: record.phrase.map((n) => ({ ...n })),
  };
}

export function patchOfState(state) {
  const ops = state.ops.map((op) => {
    const { env, ...rest } = op;
    return { ...rest, env: { ...state.envs.find((e) => e.name === env) } };
  });
  return {
    name: state.name, settings: { ...state.settings }, ops,
    mods: state.mods.map((m) => ({ ...m })),
    phrase: state.phrase.map((n) => ({ ...n })),
  };
}

// Operators with modulators first; null on a cycle (the Grammar has refused one already).
export function orderedOps(patch) {
  const names = order(patch.ops.map((o) => o.name), patch.mods.map((m) => [m.from, m.to]));
  if (names === null) return null;
  return names.map((n) => patch.ops.find((o) => o.name === n));
}
