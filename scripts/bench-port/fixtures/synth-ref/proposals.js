// @ts-nocheck
import { list, struct, opt, enumOf } from "kit/define";

const SPEC = struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" }, { optional: ["name"] });
const ENV = struct({ level: "f64", stage: enumOf(["attack", "decay", "release"]), spec: SPEC, a: "f64", d: "f64", r: "f64" });
const OP = struct({ name: "str", ratio: "f64", level: "f64", feedback: "f64", detune: "f64", fixed: "f64", vel: "f64", heard: "bool", env: SPEC });
const SETTINGS = struct({ sampleRate: "f64", voices: "f64", bits: "f64", gain: "f64", transpose: "f64", stretch: "f64", probe: "f64", window: "f64" });
const MOD = struct({ from: "str", to: "str", amount: "f64" });
const NOTE = struct({ note: "f64", velocity: "f64", start: "f64", duration: "f64" });
const PATCH = struct({ name: "str", settings: SETTINGS, ops: list(OP, 16), mods: list(MOD, 64), phrase: list(NOTE, 256) });

// A record's objects keyed by name, as lists that carry the key.
const RECORD = [
  ["name", "str"], ["settings", SETTINGS],
  ["ops", list(struct({ name: "str", ratio: "f64", level: "f64", feedback: "f64", detune: "f64", fixed: "f64", vel: "f64", env: "str" }), 16)],
  ["envs", list(struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" }), 16)],
  ["mods", list(MOD, 64)], ["heard", list("str", 16)], ["phrase", list(NOTE, 256)],
];
const listed = (r) => [
  r.name, r.settings,
  Object.entries(r.ops).map(([name, [shaped, env]]) => ({ name, ...shaped, env })),
  Object.entries(r.envs).map(([name, e]) => ({ name, ...e })),
  r.mod.map(([from, to, amount]) => ({ from, to, amount })),
  r.heard, r.phrase,
];

export default {
  release: { why: "a record's fields cannot be assigned, so release gives the envelope as the original leaves it", params: [["e", ENV]], returns: ENV },
  stepEnv: {
    why: "a record's fields cannot be assigned, so stepEnv gives the next envelope, whose level is what the original returns",
    params: [["e", ENV]], returns: ENV,
    result: (next) => ({ level: next.level, env: next }),
  },
  order: {
    why: "a list built at run time cannot cross a result inside opt, so the null is a flag beside the list",
    params: [["names", list("str", 16)], ["edges", list(list("str", 2), 64)]],
    returns: struct({ ok: "bool", names: list("str", 16) }),
    result: (r) => (r.ok ? r.names : null),
  },
  orderedOps: {
    why: "a list built at run time cannot cross a result inside opt, so the null is a flag beside the list",
    params: [["patch", PATCH]],
    returns: struct({ ok: "bool", ops: list(OP, 16) }),
    result: (r) => (r.ok ? r.ops : null),
  },
  patchOfRecord: { why: "kit types have no object keyed by names and no pair of unlike values, so each is a list of records", params: RECORD, returns: PATCH, args: listed },
  exportWav: {
    why: "kit types have no object keyed by names and no pair of unlike values, so each is a list of records; bytes are numbers",
    params: RECORD, returns: struct({ name: "str", type: "str", bytes: list("f64", 5760044) }),
    args: ({ record }) => listed(record),
  },
};
