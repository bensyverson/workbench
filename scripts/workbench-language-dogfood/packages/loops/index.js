// scripts/holder-dogfood/built/packages/loops with a frame and a view added, so that something can be drawn over it.
import { defineDialect, defineGrammar, defineRuntime, defineUI, exact, name, ref, data, program, handle, recordOf, oneOf } from "kit/define";

export const dialect = defineDialect({
  name: "loops",
  numberType: "f64",
  text: (s) => `beat ${s.beat} played ${s.played}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { beat: "f64", played: "f64" },
  frames: { roll: { dims: 2, note: "x in beats from the first beat, y in rows, one row per mark, the first mark's row at the top", extent: (record) => ({ min: [0, 0], max: [Math.max(1, ...Object.values(record.ring ?? {}).map((r) => r.beats)), Math.max(1, (record.mark ?? []).length)] }) } },
  ports: { out: { sends: { to: "instrument", note: "what the marks play on that input" } } },
});

export const grammar = defineGrammar(dialect, {
  root: "loops",
  constructs: { loops: { opens: [name()], slots: {
    plays: { kind: "decl", args: [program("instrument")] },
    ring: { kind: "decl", args: [name("ring"), data({ beats: "number" })] },
    mark: { kind: "decl", args: [ref("ring"), handle("in", { of: "instrument", kind: "event" }), data(recordOf(oneOf("number", "string", "boolean")))] },
  } } },
});

export const runtime = defineRuntime(grammar, {
  clock: () => ({ tick: 1 / 4 }),
  events: { out: { sends: 8 } },
  init: () => ({ beat: 0, played: 0 }),
  step: (s) => ({ beat: s.beat + 1, played: s.played }),
});

export const ui = defineUI(grammar, { views: { marks: { render: "./marks.render.js", frame: "roll", label: "Marks" } } });
