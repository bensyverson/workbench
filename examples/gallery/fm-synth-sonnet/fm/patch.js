// A patch is the plain data the synth needs. It comes from a built record (render.js) or
// from the run's state (the views), so a view draws exactly what the Program would play.
import { order } from "./graph.js";

export function patchOfRecord(record) {
  const names = Object.keys(record.ops);
  const ops = names.map((name) => {
    const [shape, env] = record.ops[name];
    return { name, ratio: shape.ratio, level: shape.level, feedback: shape.feedback, heard: record.heard.includes(name), env: { ...record.envs[env] } };
  });
  return {
    sampleRate: record.params.sampleRate.value,
    voices: record.params.voices.value,
    ops,
    mods: record.mod.map(([from, to]) => [from, to]),
  };
}

export function patchOfState(state, params) {
  const ops = state.ops.map((op) => ({
    name: op.name, ratio: op.ratio, level: op.level, feedback: op.feedback, heard: op.heard,
    env: { ...state.envs.find((e) => e.name === op.env) },
  }));
  return {
    sampleRate: params.sampleRate,
    voices: params.voices,
    ops,
    mods: state.mods.map((m) => [m.from, m.to]),
  };
}

// Operators with modulators first; null on a cycle (the Grammar has refused one already).
export function orderedOps(patch) {
  const names = order(patch.ops.map((o) => o.name), patch.mods);
  if (names === null) return null;
  return names.map((n) => patch.ops.find((o) => o.name === n));
}
