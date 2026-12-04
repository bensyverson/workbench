import { list, struct, opt, enumOf } from "kit/define";

const ENV_SPEC = struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" }, { optional: ["name"] });
const ENV = struct({ level: "f64", stage: enumOf(["attack", "decay", "release"]), spec: ENV_SPEC, a: "f64", d: "f64", r: "f64" });

const SETTINGS = struct({ sampleRate: "f64", voices: "f64", bits: "f64", gain: "f64", transpose: "f64", stretch: "f64", probe: "f64", window: "f64" });
const SHAPE = struct({ ratio: "f64", level: "f64", feedback: "f64", detune: "f64", fixed: "f64", vel: "f64" });
const RECORD_OPS = list(struct({ name: "str", shape: SHAPE, env: "str" }), 16);
const ENVS = list(struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" }), 16);
const MODS = list(struct({ from: "str", to: "str", amount: "f64" }), 64);
const NOTES = list(struct({ note: "f64", velocity: "f64", start: "f64", duration: "f64" }), 256);
const OP = struct({ name: "str", ratio: "f64", level: "f64", feedback: "f64", detune: "f64", fixed: "f64", vel: "f64", heard: "bool", env: ENV_SPEC });
const PATCH = struct({ name: "str", settings: SETTINGS, ops: list(OP, 16), mods: MODS, phrase: NOTES });
const RECORD_PARAMS = [["name", "str"], ["settings", SETTINGS], ["ops", RECORD_OPS], ["envs", ENVS], ["mods", MODS], ["heard", list("str", 16)], ["phrase", NOTES]];

const recordArgs = (record) => [
  record.name,
  record.settings,
  Object.keys(record.ops).map((name) => ({ name, shape: record.ops[name][0], env: record.ops[name][1] })),
  Object.keys(record.envs).map((name) => ({ name, ...record.envs[name] })),
  record.mod.map(([from, to, amount]) => ({ from, to, amount })),
  record.heard,
  record.phrase,
];

export default {
  order: {
    why: "the declared opt(list) result cannot be met: a list grown in the CPU tier is refused as an optional result (L003), though accepted as a plain or record-field result",
    params: [["names", list("str", 16)], ["edges", list(list("str", 2), 64)]],
    returns: struct({ cyclic: "bool", names: list("str", 16) }),
    calls: "orderResult",
    result: (r) => (r.cyclic ? null : r.names),
  },
  orderedOps: {
    why: "as order",
    params: [["patch", PATCH]],
    returns: struct({ cyclic: "bool", ops: list(OP, 16) }),
    calls: "orderedOpsResult",
    result: (r) => (r.cyclic ? null : r.ops),
  },
  patchOfRecord: {
    why: "a record's keyed objects become lists of named records, and its pairs and triples become structs",
    params: RECORD_PARAMS,
    returns: PATCH,
    args: (record) => recordArgs(record),
    result: (r) => r,
  },
  exportWav: {
    why: "as patchOfRecord; the bytes are a list of numbers",
    params: RECORD_PARAMS,
    returns: struct({ name: "str", type: "str", bytes: list("f64", 44 + 3 * 1920000) }),
    args: ({ record }) => recordArgs(record),
    result: (r) => r,
  },
  release: {
    why: "Bench values are not changed by a callee, so release returns the changed envelope",
    params: [["e", ENV]],
    returns: ENV,
    result: (r) => r,
  },
  stepEnv: {
    why: "the original changes its argument and returns a number; ours returns both",
    params: [["e", ENV]],
    returns: struct({ level: "f64", env: ENV }),
  },
};
