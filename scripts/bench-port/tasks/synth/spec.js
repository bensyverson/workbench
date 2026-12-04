// The synth task's oracle and inputs. Each entry's `oracle` calls the original JavaScript (examples/gallery/fm-synth)
// and gives its answer as data (a typed array as a plain list; for a call that changes its argument, what it leaves).
// `cases` makes the arguments, seeded, from the package's presets and made-up patches, small enough to run in the
// interpreter. `timing` is the larger input the two sides are timed on, and `limit` an input of the size a player
// really renders, run once. Nothing here is given to a leg.
import { readFileSync, readdirSync } from "node:fs";

/** @import { Random } from "../../checker/random.js" */

const FM = new URL("../../../../examples/gallery/fm-synth/fm/", import.meta.url);
// Loaded by URL, so the type check does not take the untyped originals in.
const load = (/** @type {string} */ file) => /** @type {Promise<any>} */ (import(new URL(file, FM).href));
const { noteHz, noteName, opHz } = await load("pitch.js");
const { makeEnv, release, stepEnv, shape } = await load("env.js");
const { order } = await load("graph.js");
const { patchOfRecord, patchOfState, orderedOps } = await load("patch.js");
const { schedule, lengthOf, renderPatch } = await load("synth.js");
const { renderAll } = await load("render.js");
const { containerBits, encodeWav, base64, exportWav } = await load("wav.js");

/** A preset's record, as the Grammar builds it, read by running its file against a builder that only records it. */
function record(/** @type {string} */ file) {
  const text = readFileSync(new URL(`examples/${file}`, FM), "utf8").replace(/^import .*$/gm, "").replace("export default", "return");
  const out = /** @type {any} */ ({ name: "", settings: {}, envs: {}, ops: {}, mod: [], heard: [], phrase: [] });
  const chain = {
    settings: (/** @type {any} */ s) => { out.settings = s; return chain; },
    env: (/** @type {string} */ n, /** @type {any} */ e) => { out.envs[n] = e; return chain; },
    op: (/** @type {string} */ n, /** @type {any} */ s, /** @type {string} */ e) => { out.ops[n] = [s, e]; return chain; },
    mod: (/** @type {string} */ f, /** @type {string} */ t, /** @type {number} */ a) => { out.mod.push([f, t, a]); return chain; },
    heard: (/** @type {string} */ n) => { out.heard.push(n); return chain; },
    phrase: (/** @type {any} */ p) => { out.phrase = p; return chain; },
  };
  new Function("fm", text)((/** @type {string} */ n) => { out.name = n; return chain; })();
  return out;
}
const PRESETS = readdirSync(new URL("examples/", FM)).filter((f) => f.endsWith(".js")).sort().map(record);
const preset = (/** @type {string} */ name) => structuredClone(PRESETS.find((p) => p.name === name));

const NAMES = ["a", "b", "c", "d", "m", "n", "x", "y"];

/** @template T @param {Random} r @param {T[]} xs @returns {T[]} a shuffled copy */
function shuffled(r, xs) {
  const out = [...xs];
  for (let i = out.length - 1; i > 0; i--) { const j = r.int(0, i); [out[i], out[j]] = [out[j], out[i]]; }
  return out;
}

/** @param {Random} r @param {boolean} short  a release that dies away within a short render */
function times(r, short) {
  const time = (/** @type {number} */ hi) => (r.chance(0.15) ? 0 : r.between(0.0005, hi));
  return { attack: time(short ? 0.03 : 1), decay: time(short ? 0.1 : 2), sustain: r.chance(0.2) ? 0 : r.between(0, 1), release: time(short ? 0.04 : 2) };
}

/** @param {Random} r @param {boolean} short */
const envSpec = (r, short) => (r.chance(0.5) ? { name: r.pick(["body", "tine"]), ...times(r, short) } : times(r, short));

/**
 * Operator names and a graph over them with no cycle (the order of the names is not the order of the graph).
 * @param {Random} r @param {number} [count]
 */
function graph(r, count = r.int(1, 6)) {
  const names = shuffled(r, NAMES).slice(0, count);
  const flow = shuffled(r, names);
  const edges = /** @type {string[][]} */ ([]);
  for (let i = 0; i < flow.length; i++) for (let j = i + 1; j < flow.length; j++) if (r.chance(0.35)) edges.push([flow[i], flow[j]]);
  return { names, edges: shuffled(r, edges), flow };
}

/** @param {Random} r @param {{ span: number, most?: number }} o */
function notes(r, o) {
  const out = /** @type {any[]} */ ([]);
  const count = r.chance(0.06) ? 0 : r.int(1, o.most ?? 8);
  for (let i = 0; i < count; i++) {
    out.push({
      note: r.chance(0.05) ? r.pick([0, 127]) : r.int(36, 96),
      velocity: r.between(0, 1),
      start: out.length && r.chance(0.25) ? r.pick(out).start : r.between(0, o.span),
      duration: r.chance(0.1) ? 0 : r.between(0, o.span),
    });
  }
  return out;
}

/**
 * A made-up patch.
 * @param {Random} r @param {{ short: boolean, span: number, cycle?: number }} o  `cycle`: how often its cables make one
 */
function patch(r, o) {
  const g = graph(r);
  const mods = g.edges.map(([from, to]) => ({ from, to, amount: r.chance(0.15) ? 0 : r.between(0.05, 3) }));
  if (g.names.length > 1 && r.chance(o.cycle ?? 0)) mods.push({ from: g.flow[g.flow.length - 1], to: g.flow[0], amount: 1 }, { from: g.flow[0], to: g.flow[g.flow.length - 1], amount: 1 });
  const ops = g.names.map((name) => ({
    name, ratio: r.chance(0.5) ? r.int(1, 14) : r.between(0.25, 8), level: r.between(0, 2.5), feedback: r.chance(0.3) ? r.between(0.05, 1.5) : 0,
    detune: r.chance(0.5) ? 0 : r.between(-100, 100), fixed: r.chance(0.12) ? r.between(20, 3000) : 0, vel: r.between(0, 1), heard: r.chance(0.55), env: envSpec(r, o.short),
  }));
  if (!ops.some((x) => x.heard)) r.pick(ops).heard = true;
  const settings = { sampleRate: 8000, voices: r.int(1, 4), bits: r.chance(0.5) ? 24 : r.int(4, 23), gain: r.between(0.1, 1), transpose: r.int(-12, 12), stretch: r.between(0.5, 1.5), probe: 0.05, window: 20 };
  return { name: "made", settings, ops, mods, phrase: notes(r, o) };
}

/** A preset as the renderer takes it, at 8,000 samples a second with its times shortened. @param {number} i */
function small(i) {
  const p = patchOfRecord(structuredClone(PRESETS[i]));
  p.settings.sampleRate = 8000;
  p.settings.stretch = 0.1;
  for (const o of p.ops) o.env.release = Math.min(o.env.release, 0.04);
  return p;
}

/** @param {any} p a patch @returns {any} the record it would come from */
function recordOf(p) {
  const envs = /** @type {Record<string, any>} */ ({}), ops = /** @type {Record<string, any>} */ ({});
  for (const o of p.ops) {
    const { name, heard: _heard, env, ...shaped } = o;
    const { name: _env, ...spec } = env;
    envs[`${name}Env`] = spec;
    ops[name] = [shaped, `${name}Env`];
  }
  return { name: p.name, settings: p.settings, envs, ops, mod: p.mods.map((/** @type {any} */ m) => [m.from, m.to, m.amount]), heard: p.ops.filter((/** @type {any} */ o) => o.heard).map((/** @type {any} */ o) => o.name), phrase: p.phrase };
}

/** @param {Random} r @param {number} i */
function someRecord(r, i) {
  if (i < PRESETS.length) return structuredClone(PRESETS[i]);
  return recordOf(patch(r, { short: false, span: 2, cycle: 0.1 }));
}

/** A record whose whole phrase renders quickly. @param {Random} r @param {number} i */
function shortRecord(r, i) {
  if (i % 3 === 0) {
    const p = structuredClone(PRESETS[(i / 3) % PRESETS.length]);
    p.settings = { ...p.settings, sampleRate: 8000, stretch: 0.25 };
    p.phrase = p.phrase.slice(0, 3).map((/** @type {any} */ n) => ({ ...n, start: n.start * 0.3, duration: n.duration * 0.3 }));
    for (const e of Object.values(/** @type {Record<string, any>} */ (p.envs))) e.release = Math.min(e.release, 0.05);
    return p;
  }
  const p = patch(r, { short: true, span: 0.15 });
  p.settings.bits = r.pick([8, 12, 16, 24, r.int(4, 24)]);
  return recordOf(p);
}

/** The run's state of a patch, with a voice or two held. @param {Random} r @param {any} p */
function stateOf(r, p) {
  const envs = p.ops.map((/** @type {any} */ o) => { const { name: _n, ...spec } = o.env; return { name: `${o.name}Env`, ...spec }; });
  const ops = p.ops.map((/** @type {any} */ o) => ({ ...o, env: `${o.name}Env` }));
  const voices = Array.from({ length: r.int(0, 3) }, (_, i) => ({ note: r.int(40, 80), velocity: r.between(0, 1), held: r.chance(0.5), age: i }));
  return { name: p.name, settings: p.settings, count: voices.length, voices, ops, envs: shuffled(r, envs), mods: p.mods, phrase: p.phrase };
}

/** An envelope part way through a note. @param {Random} r */
function envelope(r) {
  const e = makeEnv(envSpec(r, false), r.between(20, 48000));
  e.stage = r.pick(["attack", "attack", "decay", "release"]);
  e.level = r.chance(0.3) ? r.between(0.9, 1) : r.between(0, 1);
  return e;
}

/** @param {Random} r @param {number} length */
const audio = (r, length) => Array.from({ length }, () => (r.chance(0.1) ? r.pick([-1, 0, 1]) : r.between(-1, 1)));

/** @param {number} frames  a 440 Hz tone */
const tone = (frames) => Array.from({ length: frames }, (_, i) => 0.8 * Math.sin((i * 440 * 6.283185307179586) / 44100));

/** A preset's patch and its phrase as it sounds. @param {string} name */
function sounding(name) {
  const p = patchOfRecord(preset(name));
  return { patch: p, notes: schedule(p, p.phrase) };
}

/** @param {string} name @returns {any[]} renderPatch's arguments for a preset's whole phrase, as renderAll calls it */
function render(name) {
  const s = sounding(name);
  return [s.patch, s.notes, Math.ceil(lengthOf(s.patch, s.notes) * s.patch.settings.sampleRate)];
}

/** The whole phrase of a preset, as the player renders it. */
function whole(/** @type {string} */ name) {
  const p = patchOfRecord(preset(name));
  return [p, p.phrase];
}

const data = (/** @type {{ samples: Float64Array }} */ r) => ({ ...r, samples: Array.from(r.samples) });
const asBytes = (/** @type {{ bytes: Uint8Array }} */ f) => ({ ...f, bytes: Array.from(f.bytes) });

const TIMED = "the epiano preset's whole phrase at its own 44,100 Hz, 3.5 s of sound";
const PLAYED = "the pad preset's whole phrase at its own 44,100 Hz, as the player renders it";

/** @type {import("../../checker/spec.js").TaskSpec} */
export const spec = {
  noteHz: { n: 100, cases: (r) => [r.chance(0.5) ? r.int(0, 127) : r.between(0, 127)], oracle: noteHz },
  opHz: { n: 100, cases: (r) => [r.pick(patch(r, { short: false, span: 1 }).ops), r.between(8, 13000)], oracle: opHz },
  makeEnv: { n: 100, cases: (r) => [envSpec(r, false), r.between(10, 96000)], oracle: makeEnv },
  release: { n: 60, cases: (r) => [envelope(r)], oracle: (e) => { release(e); return e; }, timing: { original: release, fresh: true } },
  stepEnv: { n: 200, cases: (r) => [envelope(r)], oracle: (e) => ({ level: stepEnv(e), env: e }), timing: { original: stepEnv, fresh: true } },
  shape: {
    n: 60, interp: 20,
    cases: (r) => [envSpec(r, false), r.between(0, 2), r.between(0.01, 2), r.int(1, 240)],
    oracle: shape,
    timing: { label: "100,000 points of a 10 s envelope", cases: () => [[{ attack: 0.7, decay: 0.5, sustain: 0.8, release: 1.4 }, 4, 6, 100000]] },
  },
  order: {
    n: 150,
    cases: (r) => {
      const g = graph(r, r.int(1, 8));
      if (g.names.length > 1 && r.chance(0.2)) g.edges.push([g.flow[g.flow.length - 1], g.flow[0]], [g.flow[0], g.flow[g.flow.length - 1]]);
      if (g.edges.length && r.chance(0.1)) g.edges.push([...r.pick(g.edges)]);
      return [g.names, g.edges];
    },
    oracle: order,
  },
  orderedOps: { n: 100, cases: (r, i) => [i < PRESETS.length ? patchOfRecord(structuredClone(PRESETS[i])) : patch(r, { short: false, span: 1, cycle: 0.15 })], oracle: orderedOps },
  schedule: { n: 80, cases: (r) => { const p = patch(r, { short: false, span: 3 }); p.settings.transpose = r.int(-24, 24); p.settings.stretch = r.between(0.25, 4); return [p, notes(r, { span: 30, most: 24 })]; }, oracle: schedule },
  lengthOf: { n: 80, cases: (r) => [patch(r, { short: false, span: 3 }), notes(r, { span: r.pick([0.5, 3, 30]), most: 24 })], oracle: lengthOf },
  renderPatch: {
    n: 60, interp: 12,
    cases: (r, i) => {
      const p = i < PRESETS.length ? small(i) : patch(r, { short: true, span: 0.2, cycle: 0.08 });
      if (i >= PRESETS.length && r.chance(0.3)) p.settings.voices = 1;
      return [p, schedule(p, p.phrase), r.int(1, 3000)];
    },
    oracle: (p, n, frames) => data(renderPatch(p, n, frames)),
    timing: { label: TIMED, cases: () => [render("epiano")], original: renderPatch },
    limit: { label: PLAYED, args: () => render("pad") },
  },
  noteName: { n: 100, cases: (r) => [r.chance(0.7) ? r.int(0, 127) : r.between(-30, 150)], oracle: noteName },
  renderAll: {
    n: 12, interp: 3,
    cases: (r, i) => {
      const p = i % 4 === 0 ? small(i) : patch(r, { short: true, span: 0.2, cycle: 0.08 });
      p.settings.stretch = Math.min(p.settings.stretch, 1);
      const n = i % 4 === 0 ? p.phrase.slice(0, 3) : p.phrase;
      return [p, n.map((/** @type {any} */ x) => ({ ...x, start: Math.min(x.start, 1.5), duration: Math.min(x.duration, 1.5) }))];
    },
    oracle: (p, n) => data(renderAll(p, n)),
    timing: { label: TIMED, cases: () => [whole("epiano")], original: renderAll },
    limit: { label: PLAYED, args: () => whole("pad") },
  },
  patchOfState: { n: 60, cases: (r, i) => [stateOf(r, i < PRESETS.length ? patchOfRecord(structuredClone(PRESETS[i])) : patch(r, { short: false, span: 2 }))], oracle: patchOfState },
  patchOfRecord: { n: 60, cases: (r, i) => [someRecord(r, i)], oracle: patchOfRecord },
  containerBits: { n: 40, cases: (r, i) => [i < 21 ? i + 4 : r.int(4, 24)], oracle: containerBits },
  encodeWav: {
    n: 60, interp: 30,
    cases: (r) => [audio(r, r.int(0, 300)), r.pick([8000, 22050, 44100, 96000]), r.pick([4, 8, 9, 16, 17, 24, r.int(4, 24)])],
    oracle: (s, rate, bits) => Array.from(encodeWav(s, rate, bits)),
    timing: { label: "3 s of a tone at 44,100 Hz, 16 bits", cases: () => [[tone(132300), 44100, 16]], original: encodeWav },
    limit: { label: "the longest: 20 s at 96,000 Hz, 24 bits", args: () => [tone(1920000), 96000, 24] },
  },
  base64: {
    n: 80,
    cases: (r) => [Array.from({ length: r.int(0, 200) }, () => r.int(0, 255))],
    oracle: base64,
    timing: { label: "the .wav of 3 s at 44,100 Hz, 16 bits", cases: () => [[Array.from(encodeWav(tone(132300), 44100, 16))]] },
    limit: { label: "the .wav of 20 s at 44,100 Hz, 16 bits", args: () => [Array.from(encodeWav(tone(882000), 44100, 16))] },
  },
  exportWav: {
    n: 9, interp: 3,
    cases: (r, i) => [{ record: shortRecord(r, i) }],
    oracle: (a) => asBytes(exportWav(a)),
    timing: { label: TIMED, cases: () => [[{ record: preset("epiano") }]], original: exportWav },
    limit: { label: "the pad preset as it is exported, at 44,100 Hz", args: () => [{ record: preset("pad") }] },
  },
};
