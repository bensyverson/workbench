// Probe 1: what the Definition API does with the things a glue passes today.
//   node scripts/workbench-dialect-spike/probes/api-limits.js
// Each case prints what the kit answered. Nothing here is kept code: it records the API's edges on 2026-11-29.
import { defineDialect, defineGrammar, DefinitionError, exact, name, ref, data, oneOf, listOf, recordOf, enumOf, opt, rest } from "../../../kit/define/index.js";

const show = (label, fn) => {
  try {
    const r = fn();
    console.log(`\n[${label}]\n  ${typeof r === "string" ? r : JSON.stringify(r)}`);
  } catch (e) {
    const ds = e instanceof DefinitionError ? e.problems ?? e.diagnostics : e?.diagnostics;
    const lines = Array.isArray(ds) ? ds.map((d) => `${d.code} ${d.message}${d.loc ? ` (line ${d.loc.start?.line ?? d.loc.line})` : ""}`) : [`${e?.name}: ${String(e?.message).split("\n")[0]}`];
    console.log(`\n[${label}] refused\n  ${lines.join("\n  ")}`);
  }
};
const diags = (b) => b.check().map((d) => `${d.code} ${d.message} (line ${d.loc?.start?.line ?? d.loc?.line})`);

// A Dialect with no lambdas at all: which keys does defineDialect still demand?
show("a Dialect of only a name", () => { defineDialect({ name: "w0" }); return "accepted"; });
const minimal = { name: "w1", numberType: "f64", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, text: () => "" };
for (const k of ["numberType", "spaces", "targets", "slots", "text"]) {
  show(`a lambda-free Dialect without '${k}'`, () => { const d = { ...minimal, name: `w-${k}` }; delete d[k]; defineDialect(d); return "accepted"; });
}
const d = defineDialect(minimal);

// A tiny other language, to have a builder and handles to pass.
const otherDialect = defineDialect({ ...minimal, name: "other", state: { n: "f64" }, ports: { out: { n: { seam: "f64", from: "n", note: "n" } }, in: {} } });
const other = defineGrammar(otherDialect, { root: "other", constructs: { other: { opens: [name()], slots: {} } } });

// 1. A part whose value is another Dialect's builder.
const g1 = defineGrammar(d, { root: "w", constructs: { w: { opens: [name()], slots: {
  part: { kind: "decl", args: [data("string")] },
  partObj: { kind: "decl", args: [data({ name: "string" })] },
  wire: { kind: "decl", args: [data("string"), data("string")] },
} } } });
show("1a. .part(<builder>) where the slot takes data(\"string\")", () => diags(g1("x").part(other("p"))));
show("1b. .part(<builder>) where the slot takes data({ name })", () => diags(g1("x").partObj(other("p"))));
// 2. A handle as an argument.
show("2a. .wire(<part>.out.<port>, …) where the slot takes strings", () => diags(g1("x").wire(other("p").out.n, "q.in.n")));
show("2b. a handle read as a string to make the address", () => { const h = other("p").out.n; return `${h.part}.${h.side}.${h.name}`; });

// 3. Is there an argument spec for a Program or a handle? Try the obvious spellings as shapes.
for (const shape of ["program", "builder", "handle", "object", "any"]) {
  show(`3. data("${shape}") as a shape`, () => { defineGrammar(d, { root: "w", constructs: { w: { opens: [name()], slots: { s: { kind: "decl", args: [data(shape)] } } } } }); return "accepted"; });
}

// 4. A recursive shape (a layout tree: tabs of splits of stacks of views).
show("4a. a self-referencing shape object", () => {
  /** @type {any} */ const node = { kind: "string" };
  const tree = oneOf("string", { tabs: listOf("string") });
  node.items = listOf(node);
  defineGrammar(d, { root: "w", constructs: { w: { opens: [name()], slots: { show: { kind: "decl", args: [data(oneOf("string", node))], once: true }, t: { kind: "decl", args: [data(tree)] } } } } });
  return "accepted";
});
show("4b. a construct that is its own parent (nested layout as constructs)", () => {
  defineGrammar(d, { root: "w", constructs: { w: { opens: [name()], slots: {} }, split: { parent: "split", opens: [data("string")], slots: {} } } });
  return "accepted";
});
show("4c. a construct with two parents (a split under the root or under a split)", () => {
  defineGrammar(d, { root: "w", constructs: { w: { opens: [name()], slots: {} }, split: { parent: ["w", "split"], opens: [data("string")], slots: {} } } });
  return "accepted";
});

// 5. Where does a check's diagnostic land: a slot's check (at the call) and the root's check (at build)?
const g5 = defineGrammar(d, { root: "w", constructs: { w: { opens: [name()], slots: {
  part: { kind: "decl", args: [name("part"), data("string")] },
  wire: { kind: "decl", args: [data("string"), data("string")],
    check(call, ctx) { if (!(call.args[0].split(".")[0] in (ctx.program.part ?? {}))) ctx.error("G111", `no part '${call.args[0].split(".")[0]}' yet (slot check; the record so far has: ${Object.keys(ctx.program.part ?? {}).join(", ") || "none"})`, { arg: 0 }); } },
  use: { kind: "decl", args: [ref("part")] },
},
  check(record, ctx) { for (const [i, w] of (record.wire ?? []).entries()) if (!(w[0].split(".")[0] in (record.part ?? {}))) ctx.error("G112", `wire ${i} names no part (root check)`); },
} } });
show("5a. a slot check on a forward reference (the part is declared after the wire)", () => diags(
  g5("x")
    .wire("late.out.n", "late.in.n")
    .part("late", "pkg")));
show("5b. a root check with no forward-reference problem, and where it points", () => diags(
  g5("x")
    .part("a", "pkg")
    .wire("nope.out.n", "a.in.n")));
show("5c. the kit's own ref() resolves forward and suggests", () => diags(g5("x").use("lat").part("late", "pkg")));

// 6. rest() of a shape and opt() of options, as a wire with options would need.
show("6. a slot of (string, string, opt(options))", () => {
  const g = defineGrammar(d, { root: "w", constructs: { w: { opens: [name()], slots: { wire: { kind: "decl", args: [data("string"), data("string"), opt(data({ "rename?": recordOf("string"), "delay?": "boolean", "overflow?": enumOf(["keepLast", "keepFirst"]) }))] }, many: { kind: "decl", args: [rest(data("string"))] } } } } });
  return [...diags(g("x").wire("a.out.x", "b.in.y").wire("a.out.x", "b.in.z", { delay: true, overflow: "sometimes" }).many("a", "b")), JSON.stringify(g("x").wire("a.out.x", "b.in.y", { rename: { p: "q" } }).build())];
});

// 7 to 9 (2026-11-29, the one-file form): what a part's Program as a value in the same file meets.
import { run } from "../../../kit/define/index.js";
// 7. A ref() inside a data shape: a handle as one argument, { part: ref("part"), … }, and a list of refs.
const g7 = defineGrammar(d, { root: "w", constructs: { w: { opens: [name()], slots: {
  part: { kind: "decl", args: [name("part"), data("string")] },
  wire: { kind: "decl", args: [data({ part: ref("part"), name: "string" }), data(oneOf({ part: ref("part"), name: "string" }, { control: "string" }))] },
  tabs: { kind: "decl", args: [name("node"), data(listOf(oneOf(enumOf(["controls"]), ref("node"), { part: ref("part"), name: "string" })))] },
} } } });
show("7a. a ref inside a shape resolves forward and suggests", () => diags(
  g7("x")
    .wire({ part: "lat", name: "n" }, { control: "poke" })
    .part("late", "pkg")));
show("7b. a list of generated views, node refs and view handles", () => diags(
  g7("x")
    .tabs("a", ["controls", "bee", { part: "late", name: "v" }])
    .tabs("b", ["a"])
    .part("late", "pkg")));
show("7c. a part named with a hyphen, and an opening name with one", () => diags(g7("hy-phen").part("double-gauss", "pkg")));
show("7d. a slot call returns the builder it was called on", () => { const b = g7("x"); return String(b.part("p", "pkg") === b); });
// 8. Two Programs opened in one run: a part's Program built in the workbench Program's own file.
show("8. run(($) => { const p = other(\"p\"); return w(\"x\")… })", () => run(() => { other("p"); return g7("x").part("p", "other"); }).diagnostics.map((x) => `${x.code} ${x.message}`));
