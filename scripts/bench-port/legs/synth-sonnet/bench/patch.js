import { order, sortedNames } from "./graph.js";

// An operator graph's edges, one [from, to] for each cable.
function edgesOf(mods) {
  const edges = [];
  for (const m of mods) {
    // Grown, not written [m.from, m.to]: order's reads of a pair must be possibly empty, as under its own signature.
    const pair = [m.from];
    pair.push(m.to);
    edges.push(pair);
  }
  return edges;
}

function opNamesOf(ops) {
  const names = [];
  for (const o of ops) names.push(o.name);
  return names;
}

// The operators the sorted names name, in their order.
function opsNamed(ops, names) {
  const out = [];
  for (const n of names) {
    for (const o of ops) {
      if (o.name === n) {
        out.push(o);
        break;
      }
    }
  }
  return out;
}

// Operators with modulators first; null on a cycle.
export function orderedOps(patch) {
  const names = order(opNamesOf(patch.ops), edgesOf(patch.mods));
  if (names == null) return null;
  return opsNamed(patch.ops, names);
}

// orderedOps' answer as a record, for the same reason as orderResult.
export function orderedOpsResult(patch) {
  const names = sortedNames(opNamesOf(patch.ops), edgesOf(patch.mods));
  return { cyclic: names.length !== patch.ops.length, ops: opsNamed(patch.ops, names) };
}

export function patchOfState(state) {
  const ops = [];
  for (const op of state.ops) {
    // The state's operator names one of state.envs.
    for (const env of state.envs) {
      if (env.name === op.env) {
        ops.push({ name: op.name, ratio: op.ratio, level: op.level, feedback: op.feedback, detune: op.detune, fixed: op.fixed, vel: op.vel, heard: op.heard, env: { name: env.name, attack: env.attack, decay: env.decay, sustain: env.sustain, release: env.release } });
        break;
      }
    }
  }
  return { name: state.name, settings: state.settings, ops: ops, mods: state.mods, phrase: state.phrase };
}

function isHeard(heard, name) {
  for (const h of heard) {
    if (h === name) return true;
  }
  return false;
}

export function patchOfRecord(name, settings, recordOps, envs, mods, heard, phrase) {
  const ops = [];
  for (const op of recordOps) {
    // The record's operator names one of its envelopes.
    for (const env of envs) {
      if (env.name === op.env) {
        const s = op.shape;
        ops.push({ name: op.name, ratio: s.ratio, level: s.level, feedback: s.feedback, detune: s.detune, fixed: s.fixed, vel: s.vel, heard: isHeard(heard, op.name), env: { attack: env.attack, decay: env.decay, sustain: env.sustain, release: env.release } });
        break;
      }
    }
  }
  return { name: name, settings: settings, ops: ops, mods: mods, phrase: phrase };
}
