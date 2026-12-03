// The workbench language: the kit's own Grammar over a data-only Dialect. A workbench file holds parts, each a Program
// of its own package, and states what crosses between them; the root check (check.js) is the analysis. README.md is
// the reference.

import { defineDialect } from "../define/dialect.js";
import { defineKitGrammar } from "../define/grammar.js";
import { name, program, handle, data, opt, ref, oneOf, listOf, recordOf, enumOf } from "../define/tags.js";
import { matchShape, found, envOf, refusals } from "../define/shapes.js";
import { GENERATED_VIEWS, DIRECTIONS } from "../define/ui/layout.js";
import { VIEW_HITS } from "../define/ui/elements.js";
import { ANCHORS, EXTENT_EDGES } from "./edges.js";
import { CLOCKS, DESIGNED } from "./clock.js";
import { checkWorkbench } from "./check.js";

/** The workbench language's Dialect: data only, so it has no lambdas and nothing runs. A Program of it is a workbench. */
export const WORKBENCH = defineDialect({ name: "workbench" });

const numbers = () => oneOf("number", "number[]");

const SHAPES = {
  anchorWord: enumOf([...ANCHORS]),
  anchorAxes: oneOf("anchorWord", listOf("anchorWord")),
  anchor: oneOf("anchorAxes", { from: "anchorAxes", to: "anchorAxes" }),
  edge: { scale: numbers(), "offset?": numbers(), "anchor?": "anchor" },
  anyEdge: oneOf(enumOf([...EXTENT_EDGES]), "edge"),
  literal: oneOf("number", "boolean", "string", listOf("literal")),
  wireOptions: { "rename?": recordOf("string"), "set?": recordOf("literal"), "delay?": "boolean", "overflow?": enumOf(["keepLast", "keepFirst"]) },
  // the page tree: a view, a part (its own layout), a generated view, a tool's view, or a split, tabs or a stack of cells
  cell: oneOf("split", "tabs", "stack", "toolView", handle("view", { of: "part" }), ref("part"), enumOf([...GENERATED_VIEWS])),
  // a tool's view as `<tool>.view.<view>` gives it (kit/define's defineTool); `has` marks a name that is no view
  toolView: { tool: "string", view: "string", "panel?": "string", "label?": "string", "has?": listOf("string") },
  split: { dir: enumOf([...DIRECTIONS]), items: listOf({ share: data("number", { above: 0 }), cell: "cell" }, { min: 2 }) },
  tabs: { tabs: listOf("cell", { min: 1 }) },
  stack: { stack: listOf(oneOf(handle("view", { of: "part" }), "layer", "toolView"), { min: 2 }) },
  layer: { view: handle("view", { of: "part" }), "hits?": enumOf([...VIEW_HITS]) },
};

/** Whether a recorded value fits one of the shapes: the check reads only what its call accepted. @param {string} shape @param {unknown} value */
function shaped(shape, value) {
  const out = found();
  matchShape(shape, value, [], out, undefined, envOf(SHAPES));
  return refusals(out).length === 0;
}

const sources = Object.values(CLOCKS).map((s) => `"${s}"`).join(" or ");

/**
 * `workbench("<name>")`: `.part(<part>)`, `.wire(<out>, <in or param>, <options>?)`, `.wireEach(<family>, <options>?)`,
 * `.leave(<member>)`, `.hide(<input>)`, `.edge(<frame>, <frame>, <edge>)`, `.clock(<source>)` and `.show(<cell>)`.
 */
export const workbench = defineKitGrammar(WORKBENCH, {
  root: "workbench",
  shapes: SHAPES,
  constructs: {
    workbench: {
      opens: [name()],
      slots: {
        part: { kind: "decl", args: [program("part")] },
        edge: { kind: "decl", args: [handle("frame", { of: "part" }), handle("frame", { of: "part" }), data("anyEdge")] },
        wire: { kind: "decl", args: [data(oneOf(handle("out", { of: "part" }), { control: "string" })), handle(["in", "param"], { of: "part" }), opt(data("wireOptions"))] },
        wireEach: { kind: "decl", args: [handle("out", { of: "part", family: true }), opt(data("wireOptions"))] },
        leave: { kind: "decl", args: [handle("out", { of: "part" })] },
        hide: { kind: "decl", args: [handle("in", { of: "part" })] },
        clock: {
          kind: "decl",
          once: true,
          args: [data(enumOf([...Object.values(CLOCKS), ...DESIGNED]))],
          check({ args }, ctx) {
            const source = /** @type {string} */ (args[0]);
            if (DESIGNED.includes(source)) ctx.error("S122", `.clock(${JSON.stringify(source)}): the ${source} clock is designed and not built (the view contract's "Clocks"), so no run can be driven by it yet; a run's clock is ${sources}: "display" steps the run on display frames, "none" only when an input arrives`, { tip: 'declare .clock("display"), which a workbench with no .clock call has, or .clock("none") when no part has anything to animate' });
          },
        },
        show: { kind: "decl", once: true, required: true, args: [data("cell")] },
      },
      check(record, ctx) { checkWorkbench(/** @type {Record<string, any>} */ (record), ctx, shaped); },
    },
  },
});
