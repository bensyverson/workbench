// @ts-nocheck: a fixture for the host's tests (it holds no test of its own; it lives here because a real package's
// files import "kit/define" bare, which kit/ refuses outside test/).
// The lens bench on the older picture path, held in memory: a Draw output shown on a canvas stage that takes the
// pointer, as examples/lens was until it moved onto a view (leaf daJRkn). Only the canvas stage's own tests load it
// (session-stage.test.js): the Grips the host draws over a canvas, zoom and pan, a renderer profile, a shown layer, a
// custom element stage's events. It goes with them, at the cut that deletes the canvas stage.
import { hashText } from "../../../package/index.js";

const FILES = {
  "lens.dialect.js": `import { defineDialect, exact, list, struct, pointerSeam } from "kit/define";
export const lensDialect = defineDialect({
  name: "lens",
  numberType: "f64",
  text: (s) => s.lenses.map((l, i) => "lens " + i + ": r " + l.r + " at (" + l.x + ", " + l.y + ")").join("\\n"),
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: {
    seen: "f64",
    lenses: list(struct({ x: "f64", y: "f64", r: "f64", radius: "str", at: "str" }), 8),
  },
  frames: { px: { dims: 2, note: "bench units", extent: () => ({ min: [0, 0], max: [100, 100] }) } },
  ports: {
    in: { pointer: { seam: pointerSeam("px"), note: "the pointer on the bench" } },
    out: {
      view: {
        seam: "Draw<16>@px",
        note: "the bench and its lenses",
        pen: (s, pen) => {
          pen.rect({ at: [0, 0], size: [100, 100], fill: "#101820", id: "bench" });
          let i = 0;
          for (const l of s.lenses) {
            pen.ellipse({ at: [l.x, l.y], r: [l.r, l.r], stroke: "#7fd3ff", fill: "#1d3a4a", id: "lens" + i });
            i = i + 1;
          }
        },
      },
    },
  },
});
`,
  "lens.grammar.js": `import { defineGrammar, name, data, listOf } from "kit/define";
import { lensDialect } from "./lens.dialect.js";
export const lens = defineGrammar(lensDialect, {
  root: "lens",
  params: { slot: "param" },
  constructs: {
    lens: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        lens: { kind: "decl", args: [data({ radius: data("number", { min: 1, max: 40 }), at: data(listOf(data("number", { min: 0, max: 100 }))) })] },
      },
    },
  },
});
`,
  "lens.runtime.js": `import { defineRuntime } from "kit/define";
import { lens } from "./lens.grammar.js";
export const lensRuntime = defineRuntime(lens, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { pointer: 16 } },
  init: (record) => ({
    seen: 0,
    lenses: (record.lens ?? []).map((l, i) => ({ x: l.at[0], y: l.at[1], r: l.radius, radius: "arg." + record.name + ".lens#" + i + ":0.radius", at: "arg." + record.name + ".lens#" + i + ":0.at" })),
  }),
  step: (s, { inputs }) => ({ ...s, seen: s.seen + inputs.pointer.length }),
});
`,
  "lens.ui.js": `import { defineUI } from "kit/define";
import { lens } from "./lens.grammar.js";
export const lensUI = defineUI(lens, {
  stage: { draw: "view", pointer: "pointer" },
  grips: {
    radius: { each: "lenses", kind: "length", at: (l) => [l.x + l.r, l.y], axis: () => [1, 0], to: (l) => l.radius, label: "radius" },
    move: { each: "lenses", kind: "translate", at: (l) => [l.x, l.y], to: (l) => l.at, label: "position" },
  },
  tiles: { bench: { title: "Bench", place: { splitBelow: "stage" }, body: [{ kind: "stat", label: "pointer events", value: "seen" }] } },
});
`,
  "examples/bench.js": `import { lens } from "../lens.grammar.js";

// Two lenses: drag a rim to change a radius, a center to move one.
export default ($) => lens("bench")
  .param("focus", { value: 5, min: 0, max: 10 })
  .lens({ radius: 12, at: [30, 40] })
  .lens({ radius: 20, at: [65, 60] });
`,
};

/** The Draw-stage lens package, as the { path: text } map a host holds, its manifest hashed. Its example is `examples/bench.js`, a part named `bench`. */
export async function drawLensPackage() {
  const files = {};
  for (const [p, t] of Object.entries(FILES)) files[p] = await hashText(t);
  const manifest = { name: "lens", version: "0.1.0", kit: "0.5", description: "Lenses on a bench, drawn on a canvas stage: the canvas stage's fixture.", entry: { dialect: "lens.dialect.js", grammar: "lens.grammar.js", ui: "lens.ui.js", runtime: "lens.runtime.js" }, examples: ["examples/bench.js"], files };
  return { ...FILES, "wb-package.json": JSON.stringify(manifest, null, 2) + "\n" };
}

/** A glue that shows two benches as one picture, `back` under `front` (a shown layer), each a Draw output in its own frame. */
export const layeredGlue = `import { compose } from "kit/compose";
import { lens } from "lens";
export default () => {
  const back = lens("back").lens({ radius: 12, at: [30, 40] });
  const front = lens("front").lens({ radius: 20, at: [65, 60] });
  return compose("two-benches").part(back).part(front)
    .frame(front.frame.px, back.frame.px, { scale: 1, offset: [0, 0] })
    .show(back.out.view, front.out.view);
};
`;
