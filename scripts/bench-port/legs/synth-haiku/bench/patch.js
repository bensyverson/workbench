// Patch helpers (original/patch.js): the operators with modulators first.
import { orderList } from "./graph.js";

// The operators in order, as a growable list; empty when the graph has a cycle (the caller checks the length).
export function orderedOpsList(patch) {
  const names = [];
  for (const o of patch.ops) names.push(o.name);
  const edges = [];
  for (const m of patch.mods) edges.push([m.from, m.to]);
  const ordered = orderList(names, edges);
  const out = [];
  if (ordered.length !== names.length) return out;
  for (let i = 0; i < ordered.length; i++) {
    const want = ordered[i] ?? "";
    for (const o of patch.ops) {
      if (o.name === want) {
        out.push(o);
        break;
      }
    }
  }
  return out;
}

export function cyclicPatch(patch) {
  const names = [];
  for (const o of patch.ops) names.push(o.name);
  const edges = [];
  for (const m of patch.mods) edges.push([m.from, m.to]);
  return orderList(names, edges).length !== names.length;
}

// The patch's operators, modulators first; with ok false on a cycle (see proposals.js).
export function orderedOps(patch) {
  return { ok: !cyclicPatch(patch), ops: orderedOpsList(patch) };
}

const ZERO_SPEC = { attack: 0, decay: 0, sustain: 0, release: 0 };

function copySettings(s) {
  return {
    sampleRate: s.sampleRate, voices: s.voices, bits: s.bits, gain: s.gain,
    transpose: s.transpose, stretch: s.stretch, probe: s.probe, window: s.window,
  };
}

// The named envelope as a patch's spec, copied with its name (the first with that name, as find() gives).
function envNamed(envs, name) {
  for (const e of envs) {
    if (e.name === name) return { name: e.name, attack: e.attack, decay: e.decay, sustain: e.sustain, release: e.release };
  }
  return { name: name, attack: ZERO_SPEC.attack, decay: ZERO_SPEC.decay, sustain: ZERO_SPEC.sustain, release: ZERO_SPEC.release };
}

export function patchOfState(state) {
  const ops = [];
  for (const op of state.ops) {
    ops.push({
      name: op.name, ratio: op.ratio, level: op.level, feedback: op.feedback, detune: op.detune,
      fixed: op.fixed, vel: op.vel, heard: op.heard, env: envNamed(state.envs, op.env),
    });
  }
  const mods = [];
  for (const m of state.mods) mods.push({ from: m.from, to: m.to, amount: m.amount });
  const phrase = [];
  for (const n of state.phrase) phrase.push({ note: n.note, velocity: n.velocity, start: n.start, duration: n.duration });
  return { name: state.name, settings: copySettings(state.settings), ops: ops, mods: mods, phrase: phrase };
}

// The record reshaped by the args adapter (proposals.js): a list of operators, each with its envelope's name and
// `heard` as the list of heard names; the envelopes with their names.
export function patchOfRecord(record) {
  const ops = [];
  for (const op of record.ops) {
    let heard = false;
    for (const h of record.heard) {
      if (h === op.name) heard = true;
    }
    let env = ZERO_SPEC;
    for (const e of record.envs) {
      if (e.name === op.env) {
        env = { attack: e.attack, decay: e.decay, sustain: e.sustain, release: e.release };
        break;
      }
    }
    ops.push({
      name: op.name, ratio: op.ratio, level: op.level, feedback: op.feedback, detune: op.detune,
      fixed: op.fixed, vel: op.vel, heard: heard, env: env,
    });
  }
  const mods = [];
  for (const m of record.mods) mods.push({ from: m.from, to: m.to, amount: m.amount });
  const phrase = [];
  for (const n of record.phrase) phrase.push({ note: n.note, velocity: n.velocity, start: n.start, duration: n.duration });
  return { name: record.name, settings: copySettings(record.settings), ops: ops, mods: mods, phrase: phrase };
}
