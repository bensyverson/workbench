// SPIKE (leaves lE1NU0 and wPQDbH, 2026-11-29): the workbench Grammar, written with the Definition API as it stands.
// Not kept code. An author never calls this builder: they call surface.js's `workbench`, which hands each part's
// Program and each typed handle to it in the only form the API takes, plain data:
//
//   what the author writes                      what this Grammar is handed
//   .part(<part>)                               .part("<part>", "<package>")
//   <part>.out.<port>, .in, .param, .frame, .view   { part: "<part>", side: "<side>", name: "<name>" }
//   page.out.<control>                          { control: "<control>" }
//   anything else where a handle goes           { not: "<what it was>" }, for G101 to say so in the author's terms
//
// A part is a name("part") and a handle holds a ref("part"), so the kit gives B002 for two parts of one name and B003
// (with its did-you-mean, resolved forward) for a handle of a part the workbench was not handed; layout nodes are a
// namespace the same way. What needs another package's declarations (does the part have that port; do the seams fit;
// is there a frame path; does the view exist) is not here: elaborate.js hands the record to kit/compose for those.
import { defineGrammar, name, ref, data, opt, oneOf, listOf, recordOf, enumOf, GENERATED_VIEWS } from "../../kit/define/index.js";
import { workbenchDialect } from "./workbench.dialect.js";

export const CLOCKS = Object.freeze(["display", "audio", "none"]);
export const PAGE = "page";

const anchorWord = enumOf(["min", "center", "max"]);
const anchorSide = oneOf(anchorWord, listOf(anchorWord));
const perAxis = oneOf("number", "number[]");
const edge = oneOf(enumOf(["fit"]), { scale: perAxis, "offset?": perAxis, "anchor?": oneOf(anchorSide, { from: anchorSide, to: anchorSide }) });
const literal = oneOf("number", "boolean", "string", "number[]", "string[]");
const wireOptions = { "rename?": recordOf("string"), "set?": recordOf(literal), "delay?": "boolean", "overflow?": enumOf(["keepLast", "keepFirst"]) };
const handle = oneOf({ part: ref("part"), side: "string", name: "string" }, { control: "string" }, { not: "string" });
const item = oneOf(enumOf([...GENERATED_VIEWS]), ref("node"), handle);

const WANT = {
  out: "an output, <part>.out.<port> or page.out.<control>",
  in: "an input or a param, <part>.in.<port> or <part>.param.<param>",
  frame: "a frame, <part>.frame.<frame>",
  view: "a view, <part>.view.<view>",
};
const SIDES = { out: ["out"], in: ["in", "param"], frame: ["frame"], view: ["view"] };

/** Holds one handle to the kind its place takes. @param {any} ctx @param {any} h @param {number} arg @param {keyof typeof WANT} want @param {string} [more] */
function takes(ctx, h, arg, want, more = "") {
  if (typeof h === "string") return;   // a node or a generated view, which the shape and ref("node") judged
  const text = "not" in h ? h.not : "control" in h ? `page.out.${h.control}` : `${h.part}.${h.side}.${h.name}`;
  const side = "not" in h ? null : "control" in h ? "out" : h.side;
  if (side === null || !SIDES[want].includes(side)) ctx.error("G101", `this place takes ${WANT[want]}${more}, not ${text}`, { arg, tip: "not" in h ? "name it by its handle on the part's Program, not by text" : `${text} is ${side === "out" ? "an output" : side === "in" ? "an input" : `a ${side}`}` });
}
/** A node's own name. @param {any} ctx @param {string} n */
function node(ctx, n) {
  if (GENERATED_VIEWS.includes(n)) ctx.error("G105", `'${n}' is a generated view's name`, { arg: 0, tip: "name the node something else" });
}
const OR_NODE = ", a node's name or a generated view";

export const base = defineGrammar(workbenchDialect, {
  root: "workbench",
  constructs: {
    workbench: {
      opens: [name()],
      slots: {
        clock: { kind: "decl", args: [data(enumOf([...CLOCKS]))], once: true },
        part: { kind: "decl", args: [name("part"), data("string")],
          check(call, ctx) { if (call.args[0] === PAGE) ctx.error("G105", `'${PAGE}' is the page's own name`, { arg: 0, tip: "name the part something else; the page needs no .part" }); } },
        edge: { kind: "decl", args: [data(handle), data(handle), data(edge)],
          check(call, ctx) { takes(ctx, call.args[0], 0, "frame"); takes(ctx, call.args[1], 1, "frame"); } },
        wire: { kind: "decl", args: [data(handle), data(handle), opt(data(wireOptions))],
          check(call, ctx) { takes(ctx, call.args[0], 0, "out"); takes(ctx, call.args[1], 1, "in"); } },
        tabs: { kind: "decl", args: [name("node"), data(listOf(item))],
          check(call, ctx) { node(ctx, call.args[0]); for (const i of call.args[1]) takes(ctx, i, 1, "view", OR_NODE); } },
        split: { kind: "decl", args: [name("node"), data(enumOf(["row", "column"])), data(listOf(data("number", { min: 0 }))), data(listOf(item))],
          check(call, ctx) {
            node(ctx, call.args[0]);
            for (const i of call.args[3]) takes(ctx, i, 3, "view", OR_NODE);
            if (call.args[2].length !== call.args[3].length) ctx.error("G106", `${call.args[2].length} fractions for ${call.args[3].length} items`, { arg: 2, tip: "one fraction per item" });
            if (call.args[2].some((/** @type {number} */ f) => f === 0)) ctx.error("G106", "a fraction is positive, not 0", { arg: 2 });   // an exclusive bound: data("number") has only min and max
          } },
        stack: { kind: "decl", args: [name("node"), data(listOf(item))],
          check(call, ctx) {
            node(ctx, call.args[0]);
            for (const i of call.args[1]) { if (typeof i === "string") ctx.error("G103", `a stack holds views (<part>.view.<view>), not '${i}'`, { arg: 1 }); else takes(ctx, i, 1, "view"); }
          } },
        show: { kind: "decl", args: [data(item)], once: true, required: true,
          check(call, ctx) { takes(ctx, call.args[0], 0, "view", OR_NODE); } },
      },
      rejected: {
        compose: { message: "a workbench Program is opened with workbench(\"<name>\")", fix: "workbench(\"<name>\")" },
        layer: { message: "a picture over a picture is a stack of two views", fix: ".stack(\"<node>\", [<part>.view.<view>, <part>.view.<view>])" },
      },
    },
  },
});
