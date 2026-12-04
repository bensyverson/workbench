// @ts-nocheck
// The synth reference: patch.js. patchOfRecord takes the record's objects as lists (proposals.js).
//
// Helpers take a patch's lists, not the patch: a record holding lists built at run time (what patchOfRecord makes),
// handed whole to a helper that reads one of them into a new list, is refused with "nothing pushes onto it" (a kit
// fault; the README's "What the references found"). The entries that take a patch only take it apart.
import { order } from "./graph.js";

export const orderedOps = (patch) => ordered(patch.ops, patch.mods);

export function ordered(given, mods) {
  const names = [];
  for (let i = 0; i < given.length; i++) names.push(given[i].name);
  const edges = [];
  for (let i = 0; i < mods.length; i++) {
    // a pair built by pushes: one written `[a, b]` is typed as never empty at 0 and 1, which `order`'s own
    // parameter, a list of strings, is not
    const pair = [];
    pair.push(mods[i].from);
    pair.push(mods[i].to);
    edges.push(pair);
  }
  const sorted = order(names, edges);
  const ops = [];
  const found = sorted.names;
  for (let k = 0; k < found.length; k++) {
    for (let i = 0; i < given.length; i++) {
      if (given[i].name === found[k]) { ops.push(given[i]); break; }
    }
  }
  if (!sorted.ok) while (ops.length > 0) ops.pop();
  return { ok: sorted.ok, ops };
}

function envNamed(envs, name) {
  for (let i = 0; i < envs.length; i++) {
    const e = envs[i];
    if (e.name === name) return { name: e.name, attack: e.attack, decay: e.decay, sustain: e.sustain, release: e.release };
  }
  return { name: "", attack: 0, decay: 0, sustain: 0, release: 0 };
}

const copyMods = (mods) => {
  const out = [];
  for (let i = 0; i < mods.length; i++) out.push({ from: mods[i].from, to: mods[i].to, amount: mods[i].amount });
  return out;
};

const copyPhrase = (phrase) => {
  const out = [];
  for (let i = 0; i < phrase.length; i++) out.push({ note: phrase[i].note, velocity: phrase[i].velocity, start: phrase[i].start, duration: phrase[i].duration });
  return out;
};

export function patchOfState(state) {
  const ops = [];
  const given = state.ops;
  for (let i = 0; i < given.length; i++) {
    const o = given[i];
    ops.push({ name: o.name, ratio: o.ratio, level: o.level, feedback: o.feedback, detune: o.detune, fixed: o.fixed, vel: o.vel, heard: o.heard, env: envNamed(state.envs, o.env) });
  }
  return { name: state.name, settings: state.settings, ops, mods: copyMods(state.mods), phrase: copyPhrase(state.phrase) };
}

// The record's `ops` and `envs` objects as lists, each item carrying its key.
export function patchOfRecord(name, settings, written, envs, mods, heard, phrase) {
  const ops = [];
  for (let i = 0; i < written.length; i++) {
    const o = written[i];
    const e = envNamed(envs, o.env);
    let isHeard = false;
    for (let h = 0; h < heard.length; h++) if (heard[h] === o.name) isHeard = true;
    ops.push({ name: o.name, ratio: o.ratio, level: o.level, feedback: o.feedback, detune: o.detune, fixed: o.fixed, vel: o.vel, heard: isHeard, env: { attack: e.attack, decay: e.decay, sustain: e.sustain, release: e.release } });
  }
  return { name, settings, ops, mods: copyMods(mods), phrase: copyPhrase(phrase) };
}
