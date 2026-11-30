// What the kit does today with a tree as an argument value (leaf DhdhAm, 2026-11-29; section 5 added by leaf jA3o7s,
// which built the named shape).
//   node scripts/shape-probes/today.js
// Each case prints what the kit answered. Nothing here is kept code.
import { defineGrammar, DefinitionError, name, ref, data, oneOf, listOf, run, siteOf } from "../../kit/define/index.js";
import { writeBack } from "../../kit/page/index.js";
import { dialect, HERE } from "./grammars.js";

/** @param {string} label @param {() => unknown} fn */
const show = (label, fn) => {
  try {
    const r = fn();
    console.log(`\n[${label}]\n  ${typeof r === "string" ? r : JSON.stringify(r)}`);
  } catch (/** @type {any} */ e) {
    const ds = e instanceof DefinitionError ? /** @type {any} */ (e).problems ?? /** @type {any} */ (e).diagnostics : e?.diagnostics;
    const lines = Array.isArray(ds) ? ds.map((d) => `${d.code} ${d.message}`) : [`${e?.name}: ${String(e?.message).split("\n")[0]}`];
    console.log(`\n[${label}] refused\n  ${lines.join("\n  ")}`);
  }
};
/** @param {any[]} ds */
const lines = (ds) => ds.map((d) => `${d.code} ${d.message} (line ${d.loc?.start?.line})`);

// 1. The definition side.
show("1a. a shape object that holds itself", () => {
  /** @type {any} */ const node = { size: "number" };
  node.items = listOf(node);
  defineGrammar(dialect, { root: "w", constructs: { w: { opens: [name()], slots: { tree: { kind: "decl", args: [data(node)], once: true } } } } });
  return "accepted";
});
show("1b. a shape that holds itself through oneOf, with a leaf to stop on", () => {
  /** @type {any} */ const branch = {};
  branch.items = listOf(oneOf("string", branch));
  defineGrammar(dialect, { root: "w", constructs: { w: { opens: [name()], slots: { tree: { kind: "decl", args: [data(branch)], once: true } } } } });
  return "accepted";
});
show("1c. a construct that is its own parent", () => {
  defineGrammar(dialect, { root: "w", constructs: { w: { opens: [name()], slots: {} }, box: { parent: "box", opens: [data("string")], slots: {} } } });
  return "accepted";
});
show("1d. a shape named by a string, as the draft proposed (built by leaf jA3o7s)", () => {
  defineGrammar(dialect, { root: "w", shapes: { node: { items: listOf("node") } }, constructs: { w: { opens: [name()], slots: { tree: { kind: "decl", args: [data("node")], once: true } } } } });
  return "accepted";
});

// 2. The Program side, with the tree unrolled by hand to three levels (grammars.js): everything below already works
// on a nested value, so a recursive shape has only to tie the knot.
const HEAD = `import { g, row, column, box } from "${HERE}";\n`;
const urlOf = (/** @type {string} */ text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`;
/** The file a probe's text is, for write-back. @param {string} text */
const textFile = (text) => ({ name: "probe.js", urls: new Set([urlOf(text)]) });
/** @param {string} body */
const programOf = async (body) => ({ text: HEAD + body, fn: (await import(urlOf(HEAD + body))).default });

const LITERAL = `export default ($) => g("d")
  .style("plain", { ink: "black" })
  .tree({ dir: "column", items: [
    { style: "plain", size: 10 },
    { dir: "row", size: 60, items: [
      { style: "plain", size: 30 },
      { dir: "column", items: [
        { style: "plain", size: 5 },
        { style: "plain", size: 7 },
      ] },
    ] },
  ] });
`;
const lit = await programOf(LITERAL);
const built = run(lit.fn);
show("2a. the record of a nested literal", () => JSON.stringify(built.record?.tree));
const DEEP = "arg.d.tree:0.items[1].items[1].items[0].size";
show(`2b. siteOf(${DEEP})`, () => { const s = siteOf(/** @type {any} */ (built.record), DEEP); return s && { line: s.loc.start.line, path: s.path, value: s.value, min: s.min, max: s.max }; });
show("2c. an override four levels down, as run({ args }) builds it", () => run(lit.fn, { args: { [DEEP.slice(4)]: 9 } }).record?.tree.items[1].items[1].items[0]);
show("2d. an override out of the leaf's bounds is refused as the text would be", () => lines(run(lit.fn, { args: { [DEEP.slice(4)]: 900 } }).diagnostics));
show("2e. write-back four levels down", () => { const w = writeBack(lit.text, /** @type {any} */ (built.record), DEEP, 9, textFile(lit.text)); return w.ok ? w.text.split("\n").filter((l) => l.includes("size: 9")).join("") .trim() : `${w.code} ${w.message}`; });

const BAD = await programOf(LITERAL.replace('style: "plain", size: 7', 'style: "plian", size: 7').replace("size: 5 }", 'size: "5" }'));
show("2f. a misspelled ref and a wrong type, each four levels down", () => lines(run(BAD.fn).diagnostics));
const FWD = await programOf(LITERAL.replace('  .style("plain", { ink: "black" })\n', "").replace("] });\n", '] })\n  .style("plain", { ink: "black" });\n'));
show("2g. a ref inside the tree to a name declared after it", () => lines(run(FWD.fn).diagnostics).join("; ") || "no diagnostics");
const DEEPER = await programOf(LITERAL.replace('{ style: "plain", size: 5 }', '{ dir: "row", items: [{ style: "plain", size: 5 }] }'));
show("2h. one level deeper than the hand-unrolled shape allows", () => lines(run(DEEPER.fn).diagnostics));

// 3. The same tree written as nested calls of plain helpers that return the literal.
const CALLS = `export default ($) => g("d")
  .style("plain", { ink: "black" })
  .tree(column(
    box("plain", 10),
    row(
      box("plain", 30),
      column(box("plain", 5), box("plain", 7)),
    ),
  ));
`;
const calls = await programOf(CALLS);
const builtCalls = run(calls.fn);
show("3a. nested helper calls build the same record, less the optional size", () => JSON.stringify(builtCalls.record?.tree));
show("3b. an override four levels down still goes in", () => run(calls.fn, { args: { [DEEP.slice(4)]: 9 } }).record?.tree.items[1].items[1].items[0]);
show("3c. write-back four levels down", () => { const w = writeBack(calls.text, /** @type {any} */ (builtCalls.record), DEEP, 9, textFile(calls.text)); return w.ok ? "written" : `${w.code} ${w.message}`; });
const BADCALLS = await programOf(CALLS.replace('box("plain", 7)', 'box("plian", 7)'));
show("3d. a misspelled ref inside a nested call: where the diagnostic points", () => lines(run(BADCALLS.fn).diagnostics));

// 4. The existing alternative: named nodes that refer to each other with ref(). The kit resolves each name; that the
// names form a tree (no node inside itself, none placed twice, none left out) is the language author's to check.
const flat = defineGrammar(dialect, { root: "w", constructs: { w: { opens: [name()], slots: {
  leaf: { kind: "decl", args: [name("node"), data("number")] },
  group: { kind: "decl", args: [name("node"), data(listOf(ref("node")))] },
  page: { kind: "decl", args: [ref("node")], once: true },
} } } });
show("4a. a group inside itself, a leaf placed twice and a leaf placed nowhere", () => lines(flat("x").leaf("a", 1).leaf("orphan", 2).group("g", ["a", "h", "a"]).group("h", ["g"]).page("g").check()).join("; ") || "no diagnostics");
show("4b. a misspelled node name", () => lines(flat("x").leaf("a", 1).group("g", ["aa"]).page("g").check()));

// 5. The same tree under a named shape (`shapes: { node: … }`, grammars.js's gn and gd): section 2's cases again, on
// the shape that says "and so on".
const NAMED_HEAD = `import { gn as g, gd } from "${HERE}";\n`;
/** @param {string} body */
const namedOf = async (body) => ({ text: NAMED_HEAD + body, fn: (await import(`data:text/javascript;base64,${Buffer.from(NAMED_HEAD + body).toString("base64")}`)).default });
const nlit = await namedOf(LITERAL);
const nbuilt = run(nlit.fn);
show("5a. the record of a nested literal under a named shape", () => JSON.stringify(nbuilt.record?.tree));
show(`5b. siteOf(${DEEP}) under a named shape`, () => { const s = siteOf(/** @type {any} */ (nbuilt.record), DEEP); return s && { line: s.loc.start.line, path: s.path, value: s.value, min: s.min, max: s.max }; });
show("5c. an override four levels down", () => run(nlit.fn, { args: { [DEEP.slice(4)]: 9 } }).record?.tree.items[1].items[1].items[0]);
show("5d. an override out of the leaf's bounds", () => lines(run(nlit.fn, { args: { [DEEP.slice(4)]: 900 } }).diagnostics));
show("5e. write-back four levels down", () => { const w = writeBack(nlit.text, /** @type {any} */ (nbuilt.record), DEEP, 9, textFile(nlit.text)); return w.ok ? w.text.split("\n").filter((l) => l.includes("size: 9")).join("").trim() : `${w.code} ${w.message}`; });
const NBAD = await namedOf(LITERAL.replace('style: "plain", size: 7', 'style: "plian", size: 7').replace("size: 5 }", 'size: "5" }'));
show("5f. a misspelled ref and a wrong type, each four levels down", () => lines(run(NBAD.fn).diagnostics));
const NFWD = await namedOf(LITERAL.replace('  .style("plain", { ink: "black" })\n', "").replace("] });\n", '] })\n  .style("plain", { ink: "black" });\n'));
show("5g. a ref inside the tree to a name declared after it", () => lines(run(NFWD.fn).diagnostics).join("; ") || "no diagnostics");
const DEEPER_BODY = LITERAL.replace('{ style: "plain", size: 5 }', '{ dir: "row", items: [{ style: "plain", size: 5 }] }');
const NDEEPER = await namedOf(DEEPER_BODY);
show("5h. one level deeper than section 2's shape allowed", () => lines(run(NDEEPER.fn).diagnostics).join("; ") || "no diagnostics");
const NDEPTH = await namedOf(DEEPER_BODY.replace('g("d")', 'gd("d")'));
show("5i. the same value where the shape says depth: 3", () => lines(run(NDEPTH.fn).diagnostics));
const NSELF = await namedOf(`const a = { dir: "row", items: [] };\na.items.push(a);\nexport default ($) => g("d").tree(a);\n`);
show("5j. a JavaScript value that holds itself", () => lines(run(NSELF.fn).diagnostics));
