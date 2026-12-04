// The synth task's entry signatures: what each Bench function takes and gives, as near as kit/define's types (API.md,
// "Types") can say what the original takes and returns. A list needs a maximum: these are generous for the real data.
// An entry with `open` has no declared signature, because the types cannot say the original's shape; its note gives
// that shape, and a leg proposes one in proposals.js. The harness owns this file; a leg reads a copy.
import { list, struct, opt, enumOf } from "../../../../kit/define/index.js";

/** The longest render: 20 seconds at 96,000 samples a second. */
const FRAMES = 1920000;
/** The longest .wav: its 44-byte header and 24 bits a sample. */
const BYTES = 44 + 3 * FRAMES;

const NOTE = struct({ note: "f64", velocity: "f64", start: "f64", duration: "f64" });
const NOTES = list(NOTE, 256);
const SETTINGS = struct({ sampleRate: "f64", voices: "f64", bits: "f64", gain: "f64", transpose: "f64", stretch: "f64", probe: "f64", window: "f64" });
/** An envelope's times. `name` is there when the patch came from a run's state. */
const ENV_SPEC = struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" }, { optional: ["name"] });
const OP = struct({ name: "str", ratio: "f64", level: "f64", feedback: "f64", detune: "f64", fixed: "f64", vel: "f64", heard: "bool", env: ENV_SPEC });
const OPS = list(OP, 16);
const MOD = struct({ from: "str", to: "str", amount: "f64" });
const MODS = list(MOD, 64);
const PATCH = struct({ name: "str", settings: SETTINGS, ops: OPS, mods: MODS, phrase: NOTES });
/** One envelope as it runs. */
const ENV = struct({ level: "f64", stage: enumOf(["attack", "decay", "release"]), spec: ENV_SPEC, a: "f64", d: "f64", r: "f64" });
const SAMPLES = list("f64", FRAMES);

/** The run's state (fm.dialect.js). */
const STATE = struct({
  name: "str", settings: SETTINGS, count: "f64",
  voices: list(struct({ note: "f64", velocity: "f64", held: "bool", age: "f64" }), 16),
  ops: list(struct({ name: "str", ratio: "f64", level: "f64", feedback: "f64", detune: "f64", fixed: "f64", vel: "f64", heard: "bool", env: "str" }), 16),
  envs: list(struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" }), 16),
  mods: MODS, phrase: NOTES,
});

const RECORD_SHAPE = "{ name: string, settings: { sampleRate, voices, bits, gain, transpose, stretch, probe, window }, ops: { <opName>: [{ ratio, level, feedback, detune, fixed, vel }, <envName>] }, envs: { <envName>: { attack, decay, sustain, release } }, mod: [[<from>, <to>, <amount>]], heard: [<opName>], phrase: [{ note, velocity, start, duration }] } (every unnamed value a number; `ops` and `envs` are objects keyed by name, and the order of their keys is the patch's order)";

/** @typedef {import("../../checker/spec.js").Signature | import("../../checker/spec.js").OpenSignature} Entry */

/** @type {Record<string, Entry>} */
export const entries = {
  noteHz: { group: "first", from: "pitch.js", params: [["note", "f64"]], returns: "f64", note: "noteHz(note)." },
  opHz: { group: "first", from: "pitch.js", params: [["op", OP], ["hz", "f64"]], returns: "f64", note: "opHz(op, hz), of a patch's operator." },
  makeEnv: { group: "first", from: "env.js", params: [["spec", ENV_SPEC], ["rate", "f64"]], returns: ENV, note: "makeEnv(spec, rate)." },
  release: {
    group: "first", from: "env.js",
    open: "it changes the envelope it is handed and returns nothing",
    note: "release(e): `e` is an envelope as makeEnv returns it, { level, stage, spec, a, d, r }; the call sets e.stage to \"release\" and returns undefined. The checker compares the envelope as the call leaves it: your result adapter, handed (<your result>, <e as it was passed>), gives that envelope.",
  },
  stepEnv: {
    group: "first", from: "env.js",
    open: "it changes the envelope it is handed and also returns a number",
    note: "stepEnv(e): `e` is an envelope as makeEnv returns it, { level, stage, spec, a, d, r }; the call advances e.level (and sometimes e.stage) by one sample and returns the new level. The checker compares both: your result adapter, handed (<your result>, <e as it was passed>), gives { level: <what the call returns>, env: <the envelope as the call leaves it> }.",
  },
  shape: { group: "first", from: "env.js", params: [["spec", ENV_SPEC], ["hold", "f64"], ["tail", "f64"], ["points", "f64"]], returns: list("f64", FRAMES), note: "shape(spec, hold, tail, points): `points` levels." },
  order: { group: "first", from: "graph.js", params: [["names", list("str", 16)], ["edges", list(list("str", 2), 64)]], returns: opt(list("str", 16)), note: "order(names, edges): each edge is a pair [from, to]; null when the edges make a cycle. Every edge names two of `names`." },
  orderedOps: { group: "first", from: "patch.js", params: [["patch", PATCH]], returns: opt(OPS), note: "orderedOps(patch): the patch's operators, modulators first; null on a cycle." },
  schedule: { group: "first", from: "synth.js", params: [["patch", PATCH], ["notes", NOTES]], returns: NOTES, note: "schedule(patch, notes)." },
  lengthOf: { group: "first", from: "synth.js", params: [["patch", PATCH], ["notes", NOTES]], returns: "f64", note: "lengthOf(patch, notes)." },
  renderPatch: { group: "first", from: "synth.js", params: [["patch", PATCH], ["notes", NOTES], ["frames", "f64"]], returns: struct({ samples: SAMPLES, peak: "f64", clipped: "f64" }), note: "renderPatch(patch, notes, frames): `samples` is the original's Float64Array of `frames` samples." },
  noteName: { group: "further", from: "pitch.js", params: [["note", "f64"]], returns: "str", note: "noteName(note)." },
  renderAll: { group: "further", from: "render.js", params: [["patch", PATCH], ["notes", NOTES]], returns: struct({ samples: SAMPLES, peak: "f64", clipped: "f64", rate: "f64", seconds: "f64", notes: NOTES }), note: "renderAll(patch, notes)." },
  patchOfState: { group: "further", from: "patch.js", params: [["state", STATE]], returns: PATCH, note: "patchOfState(state). Each operator's `env` names one of `state.envs`." },
  patchOfRecord: {
    group: "further", from: "patch.js",
    open: "its argument holds objects keyed by the Program's own names, and pairs and triples of unlike values",
    note: `patchOfRecord(record): \`record\` is ${RECORD_SHAPE}. The result is a patch: { name, settings, ops: [{ name, ratio, level, feedback, detune, fixed, vel, heard, env: { attack, decay, sustain, release } }], mods: [{ from, to, amount }], phrase }. Your args adapter reshapes the record into your parameters, and your result adapter, handed (<your result>, <record>), gives that patch.`,
  },
  containerBits: { group: "further", from: "wav.js", params: [["bits", "f64"]], returns: "f64", note: "containerBits(bits)." },
  encodeWav: { group: "further", from: "wav.js", params: [["samples", SAMPLES], ["rate", "f64"], ["bits", "f64"]], returns: list("f64", BYTES), note: "encodeWav(samples, rate, bits): the original returns a Uint8Array; here each byte is a number from 0 to 255. Samples are from -1 to 1." },
  base64: { group: "further", from: "wav.js", params: [["bytes", list("f64", BYTES)]], returns: "str", note: "base64(bytes): each byte a whole number from 0 to 255." },
  exportWav: {
    group: "further", from: "wav.js",
    open: "its argument holds a record with objects keyed by the Program's own names, and pairs and triples of unlike values, and its result holds a byte array",
    note: `exportWav({ record }): \`record\` is ${RECORD_SHAPE}. The result is { name: "<record's name>.wav", type: "audio/wav", bytes: <a Uint8Array, as encodeWav returns> }. Your args adapter is handed { record } and reshapes it into your parameters; your result adapter, handed (<your result>, { record }), gives { name, type, bytes: <the bytes as a plain array of numbers> }.`,
  },
};
