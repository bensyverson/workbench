// SPIKE (leaf lE1NU0, 2026-11-29): the glue as a Grammar, written with the Definition API as it stands. Not kept code.
//
//   workbench("<name>")
//     .clock("<display | audio | none>")
//     .part("<part>", { package: "<package>", program: "<path of the part's Program file>" })
//     .edge("<part>.<frame>", "<part>.<frame>", "fit" | { scale, offset?, anchor? })
//     .wire("<part>.out.<port>", "<part>.in.<port>" | "<part>.param.<param>", { rename?, set?, delay?, overflow? })
//     .tabs("<node>", ["<item>", …])
//     .split("<node>", "<row | column>", [<fraction>, …], ["<item>", …])
//     .stack("<node>", ["<part>.view.<view>", …])
//     .show("<item>")
//
// An <item> is a node's name, a view "<part>.view.<view>", or a generated view's name. The page is the part named
// `page`, never declared: "page.out.<control>".
//
// What this file can check is what a Program's own text holds: shapes, bounds, names, and that an address names a
// part declared above it. Everything that needs another package's declarations (does the part have that port; do the
// seams fit; is there a frame path; does the view exist) is NOT here, because a Grammar's checks see only this
// Program's record: elaborate.js hands the record to kit/compose for those.
import { defineGrammar, name, data, opt, oneOf, listOf, recordOf, enumOf, didYouMean, GENERATED_VIEWS } from "../../kit/define/index.js";
import { workbenchDialect } from "./workbench.dialect.js";

export const CLOCKS = Object.freeze(["display", "audio", "none"]);
export const PAGE = "page";
const SIDES = { wireFrom: ["out"], wireTo: ["in", "param"] };

const anchorWord = enumOf(["min", "center", "max"]);
const anchorSide = oneOf(anchorWord, listOf(anchorWord));
const perAxis = oneOf("number", "number[]");
const edge = oneOf(enumOf(["fit"]), { scale: perAxis, "offset?": perAxis, "anchor?": oneOf(anchorSide, { from: anchorSide, to: anchorSide }) });
const literal = oneOf("number", "boolean", "string", "number[]", "string[]");
const wireOptions = { "rename?": recordOf("string"), "set?": recordOf(literal), "delay?": "boolean", "overflow?": enumOf(["keepLast", "keepFirst"]) };

/** The parts a record declares so far, and the page. @param {any} program */
const partsOf = (program) => [...(program.part ?? []).map((/** @type {any[]} */ p) => p[0]), PAGE];
/** The layout nodes a record declares so far. @param {any} program */
const nodesOf = (program) => [...Object.keys(program.tabs ?? {}), ...Object.keys(program.split ?? {}), ...Object.keys(program.stack ?? {})];

/**
 * A dotted address "<part>.<side>.<name>" (or "<part>.<frame>" when `sides` is null) checked as far as this Program's
 * text allows: its shape, and that the part is declared above. The API has no compound ref, so this redoes by hand
 * what ref("part") gives a whole argument (B003 and its did-you-mean).
 * @param {any} ctx @param {string} text @param {number} arg @param {string[] | null} sides
 */
function address(ctx, text, arg, sides) {
  const bits = text.split(".");
  const want = sides ? `"<part>.<${sides.join(" | ")}>.<name>"` : `"<part>.<frame>"`;
  if (bits.length !== (sides ? 3 : 2) || bits.some((b) => b === "")) return ctx.error("G101", `'${text}' is not an address: write ${want}`, { arg });
  if (sides && !sides.includes(bits[1])) return ctx.error("G101", `'${text}' names the side '${bits[1]}'; this argument takes ${sides.join(" or ")}`, { arg });
  const parts = partsOf(ctx.program).filter((p) => sides || p !== PAGE);
  if (!parts.includes(bits[0])) {
    const near = didYouMean(bits[0], parts);
    ctx.error("G102", `there is no part '${bits[0]}' above this call.${near}`, { arg, tip: `declare it first with .part("${bits[0]}", { package: …, program: … }); the parts so far: ${parts.join(", ") || "none"}` });
  }
}

/** A layout item: a node declared above, a view address, or a generated view. @param {any} ctx @param {string} item @param {number} arg @param {boolean} viewsOnly */
function item(ctx, item, arg, viewsOnly) {
  if (item.includes(".")) {
    const bits = item.split(".");
    if (bits.length !== 3 || bits[1] !== "view" || bits.some((b) => b === "")) return ctx.error("G101", `'${item}' is not a view: write "<part>.view.<view>"`, { arg });
    return address(ctx, item, arg, ["view"]);
  }
  if (viewsOnly) return ctx.error("G103", `a stack holds views ("<part>.view.<view>"), not '${item}'`, { arg });
  // a part's name alone stands for a nested workbench's own layout (part 2); whether that part IS a workbench, only elaborate.js knows
  if (GENERATED_VIEWS.includes(item) || nodesOf(ctx.program).includes(item) || partsOf(ctx.program).includes(item)) return;
  const near = didYouMean(item, [...nodesOf(ctx.program), ...GENERATED_VIEWS]);
  ctx.error("G104", `'${item}' is no layout node above this call and no generated view.${near}`, { arg, tip: `generated views: ${GENERATED_VIEWS.join(", ")}` });
}

export const workbench = defineGrammar(workbenchDialect, {
  root: "workbench",
  constructs: {
    workbench: {
      opens: [name()],
      slots: {
        clock: { kind: "decl", args: [data(enumOf([...CLOCKS]))], once: true },
        // name("part") would give B002 and a namespace for free, but a name() is a JavaScript identifier and a part's
        // name is its Program's own (any string with no dot: the reference lens is "double-gauss"). So the name is a
        // string, and uniqueness is redone here.
        part: { kind: "decl", args: [data("string"), data({ package: "string", program: "string" })],
          check(call, ctx) {
            const n = call.args[0];
            if (n === PAGE) ctx.error("G105", `'${PAGE}' is the page's own name`, { arg: 0, tip: "name the part something else; the page needs no .part" });
            if (n === "" || n.includes(".")) ctx.error("G105", `a part's name has no dot and is not empty, unlike '${n}'`, { arg: 0 });
            if (ctx.program.part.slice(0, -1).some((/** @type {any[]} */ p) => p[0] === n)) ctx.error("G107", `two parts named '${n}'`, { arg: 0 });
          } },
        edge: { kind: "decl", args: [data("string"), data("string"), data(edge)],
          check(call, ctx) { address(ctx, call.args[0], 0, null); address(ctx, call.args[1], 1, null); } },
        wire: { kind: "decl", args: [data("string"), data("string"), opt(data(wireOptions))],
          check(call, ctx) { address(ctx, call.args[0], 0, SIDES.wireFrom); address(ctx, call.args[1], 1, SIDES.wireTo); } },
        tabs: { kind: "decl", args: [name("node"), data("string[]")],
          check(call, ctx) { for (const i of call.args[1]) item(ctx, i, 1, false); } },
        split: { kind: "decl", args: [name("node"), data(enumOf(["row", "column"])), data(listOf(data("number", { min: 0 }))), data("string[]")],
          check(call, ctx) {
            for (const i of call.args[3]) item(ctx, i, 3, false);
            if (call.args[2].length !== call.args[3].length) ctx.error("G106", `${call.args[2].length} fractions for ${call.args[3].length} items`, { arg: 2, tip: "one fraction per item" });
            if (call.args[2].some((/** @type {number} */ f) => f === 0)) ctx.error("G106", "a fraction is positive, not 0", { arg: 2 });   // an exclusive bound: data("number") has only min and max
          } },
        stack: { kind: "decl", args: [name("node"), data("string[]")],
          check(call, ctx) { for (const i of call.args[1]) item(ctx, i, 1, true); } },
        // What a workbench that is a part of another offers and accepts (part 2, nesting). The glue's words would be
        // `out` and `in`, which no slot may be named (D031).
        offer: { kind: "decl", args: [data("string"), data("string")], check(call, ctx) { address(ctx, call.args[1], 1, ["out"]); } },
        accept: { kind: "decl", args: [data("string"), data("string")], check(call, ctx) { address(ctx, call.args[1], 1, ["in"]); } },
        show: { kind: "decl", args: [data("string")], once: true, required: true,
          check(call, ctx) { item(ctx, call.args[0], 0, false); } },
      },
      rejected: {
        compose: { message: "a workbench Program is opened with workbench(\"<name>\")", fix: "workbench(\"<name>\")" },
        layer: { message: "a picture over a picture is a stack of two views", fix: ".stack(\"<node>\", [\"<part>.view.<view>\", \"<part>.view.<view>\"])" },
      },
    },
  },
});
