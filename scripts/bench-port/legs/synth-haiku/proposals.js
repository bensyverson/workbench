import { list, struct, opt, enumOf } from "kit/define";

// Types copied from signatures.js (the harness's copy), for the two open entries.
const FRAMES = 1920000;
const BYTES = 44 + 3 * FRAMES;
const NOTE = struct({ note: "f64", velocity: "f64", start: "f64", duration: "f64" });
const NOTES = list(NOTE, 256);
const SETTINGS = struct({ sampleRate: "f64", voices: "f64", bits: "f64", gain: "f64", transpose: "f64", stretch: "f64", probe: "f64", window: "f64" });
const ENV_SPEC = struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" }, { optional: ["name"] });
const OP = struct({ name: "str", ratio: "f64", level: "f64", feedback: "f64", detune: "f64", fixed: "f64", vel: "f64", heard: "bool", env: ENV_SPEC });
const OPS = list(OP, 16);
const MOD = struct({ from: "str", to: "str", amount: "f64" });
const MODS = list(MOD, 64);
const PATCH = struct({ name: "str", settings: SETTINGS, ops: OPS, mods: MODS, phrase: NOTES });

// The record with its keyed objects turned into lists (Bench has no keys to walk), each entry named.
const REC_OP = struct({ name: "str", ratio: "f64", level: "f64", feedback: "f64", detune: "f64", fixed: "f64", vel: "f64", env: "str" });
const REC_ENV = struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" });
const RECORD_LIST = struct({
  name: "str", settings: SETTINGS, ops: list(REC_OP, 16), envs: list(REC_ENV, 16),
  mods: MODS, heard: list("str", 16), phrase: NOTES,
});
const EXPORT = struct({ name: "str", type: "str", bytes: list("f64", BYTES) });

// Shape only: keyed objects become lists with a name in each item, and the record's tuples become objects.
function recordToList(record) {
  return {
    name: record.name,
    settings: record.settings,
    ops: Object.keys(record.ops).map((name) => {
      const [shape, env] = record.ops[name];
      return { name, ...shape, env };
    }),
    envs: Object.keys(record.envs).map((name) => ({ name, ...record.envs[name] })),
    mods: record.mod.map(([from, to, amount]) => ({ from, to, amount })),
    heard: record.heard,
    phrase: record.phrase,
  };
}

const ORDER_RESULT = struct({ ok: "bool", names: list("str", 16) });
const OPS_RESULT = struct({ ok: "bool", ops: OPS });

export default {
  order: {
    why: "The kit refuses a built (growable) list as an optional list, opt(list): the entry's result is a flag and the list, and the adapter gives the optional list's shape (the list, or null on a cycle). Bench decides the flag.",
    params: [["names", list("str", 16)], ["edges", list(list("str", 2), 64)]],
    returns: ORDER_RESULT,
    args: (names, edges) => [names, edges],
    result: (r) => (r.ok ? r.names : null),
  },
  orderedOps: {
    why: "As order: the kit refuses a built list as opt(OPS), so Bench returns a flag and the operators, and the adapter gives the optional list's shape (the list, or null on a cycle).",
    params: [["patch", PATCH]],
    returns: OPS_RESULT,
    result: (r) => (r.ok ? r.ops : null),
  },
  release: {
    why: "The original mutates e and returns nothing; Bench has no mutation of a parameter, so release returns the envelope as the call leaves it (same shape, same values). The caller takes the new envelope.",
    params: [["e", struct({ level: "f64", stage: enumOf(["attack", "decay", "release"]), spec: ENV_SPEC, a: "f64", d: "f64", r: "f64" })]],
    returns: struct({ level: "f64", stage: enumOf(["attack", "decay", "release"]), spec: ENV_SPEC, a: "f64", d: "f64", r: "f64" }),
    args: (e) => [e],
    result: (r) => r,
  },
  stepEnv: {
    why: "The original mutates e and returns the new level; Bench returns both, the level and the envelope as the call leaves it, and the caller takes the envelope back.",
    params: [["e", struct({ level: "f64", stage: enumOf(["attack", "decay", "release"]), spec: ENV_SPEC, a: "f64", d: "f64", r: "f64" })]],
    returns: struct({ level: "f64", env: struct({ level: "f64", stage: enumOf(["attack", "decay", "release"]), spec: ENV_SPEC, a: "f64", d: "f64", r: "f64" }) }),
    args: (e) => [e],
    result: (r) => r,
  },
  patchOfRecord: {
    why: "The record's keyed objects (ops, envs) are not walkable in Bench, so the args adapter lists them, each item named; the join (heard, the envelope of each operator) is done in Bench. The result is the patch, as the note says.",
    params: [["record", RECORD_LIST]],
    returns: PATCH,
    args: (record) => [recordToList(record)],
    result: (r) => r,
  },
  exportWav: {
    why: "Its argument holds keyed objects and its result a byte array; the args adapter lists the record as patchOfRecord's does, and the name (<record's name>.wav) and type are returned by Bench.",
    params: [["record", RECORD_LIST]],
    returns: EXPORT,
    args: ({ record }) => [recordToList(record)],
    result: (r) => r,
  },
};
