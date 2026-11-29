// What the kit does today with a Program, a handle or a member reference as an argument value (leaf hovFva, 2026-11-29).
//   node scripts/stage2-probes/today.js
// Each case prints what the kit answered; the case numbers are the rows of the draft's table. Nothing here is kept code.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineGrammar, DefinitionError, name, ref, data, run, isHandle } from "../../kit/define/index.js";
import { voice, host, hostDialect, SEEN, box } from "./grammars.js";
import { connect } from "./wrapper.js";

/** @param {string} label @param {() => unknown} fn */
const show = (label, fn) => {
  try {
    const r = fn();
    console.log(`\n[${label}]\n  ${typeof r === "string" ? r : JSON.stringify(r)}`);
  } catch (/** @type {any} */ e) {
    const ds = e instanceof DefinitionError ? e.problems ?? e.diagnostics : e?.diagnostics;
    const lines = Array.isArray(ds) ? ds.map((d) => `${d.code} ${d.message}`) : [`${e?.name}: ${String(e?.message).split("\n")[0]}`];
    console.log(`\n[${label}] refused\n  ${lines.join("\n  ")}`);
  }
};
/** A diagnostic with the file and the text of the line it points at. @param {any} d */
const placed = (d) => {
  const file = String(d.file ?? "");
  let text = "";
  try { text = readFileSync(fileURLToPath(file), "utf8").split("\n")[d.loc.start.line - 1].trim(); } catch { /* not a file */ }
  return `${d.code} ${d.message} @ ${file.split("/").pop()}:${d.loc?.start?.line} \`${text.slice(0, 60)}\``;
};
/** @param {any} b */
const diags = (b) => { const ds = b.check(); return ds.length ? ds.map(placed) : "no diagnostics"; };

// 1. A Program as an argument value.
show("1a. .part(<builder>) where the slot takes data(\"string\")", () => diags(host("x").part(voice("lead"))));
show("1b. .partObj(<builder>) where the slot takes an object shape of optional keys", () => { const b = host("x").partObj(voice("lead")); return { diagnostics: diags(b), record: b.build().partObj }; });
show("1c. data(\"program\") as a shape", () => { defineGrammar(hostDialect, { root: "w", constructs: { w: { opens: [name()], slots: { s: { kind: "decl", args: [data("program")] } } } } }); return "accepted"; });
show("1d. two Programs opened in one run()", () => run(() => { voice("lead").tone(1); return host("x").named("lead", "voice"); }).diagnostics.map((/** @type {any} */ d) => `${d.code} ${d.message}`));
show("1e. the same file's function called without run(): each Program checks alone, and nothing joins them", () => {
  const lead = voice("lead").tone(-1);
  const h = host("x").named("lead", "voice");
  return { host: diags(h), part: diags(lead) };
});

// 2. A handle as an argument value.
const lead = voice("lead");
show("2a. a handle where the slot takes data(\"string\")", () => diags(host("x").wire(lead.out.level, lead.in.gain)));
show("2b. what a handle holds", () => { const h = lead.out.level; return { isHandle: isHandle(h), part: h.part, dialect: h.dialect, side: h.side, name: h.name, known: h.known, seam: h.seam }; });
show("2c. a handle of a port the Dialect lacks: read, then the part checked", () => ({ known: lead.out.levle.known, part: diags(lead) }));
show("2d. a handle turned into data by hand, { part: ref, side, name }: a wrong port, and an input where an output goes", () => diags(
  host("x").named("lead", "voice")
    .link({ part: "lead", side: "out", name: "levle" }, { part: "lead", side: "in", name: "gain" })
    .link({ part: "lead", side: "in", name: "gain" }, { part: "lead", side: "out", name: "level" })));
show("2e. the same, with the part misspelled (the kit's own ref)", () => diags(
  host("x").named("lead", "voice").link({ part: "laed", side: "out", name: "level" }, { part: "lead", side: "in", name: "gain" })));

// 3. What a check is handed.
show("3. a slot check's and the root check's arguments", () => { host("x").named("lead", "voice").wire("a", "b").check(); return SEEN; });

// 4. A reference to a member of a declared thing, in a language with no Programs.
show("4a. { table: ref(\"table\"), column: \"string\" } with a misspelled column", () => diags(
  host("x").table("sales", { columns: ["region", "total"] }).sort({ table: "sales", column: "totl" })));
show("4b. the same, checked by hand in the root check with `at`", () => diags(
  host("x")
    .table("sales", { columns: ["region", "total"] })
    .sortChecked({ table: "sales", column: "totl" })));
const tables = defineGrammar(hostDialect, { root: "w", constructs: { w: { opens: [name()],
  names: { column: (/** @type {any} */ r) => Object.values(r.table ?? {}).flatMap((/** @type {any} */ t) => t.columns) },
  slots: {
    table: { kind: "decl", args: [name("table"), data({ columns: "string[]" })] },
    sort: { kind: "decl", args: [data({ table: ref("table"), column: ref("column") })] },
  } } } });
/** @param {any} b */
const lowered = (b) => { const ds = [...b.check(), ...tables.lower(b.build()).diagnostics]; return ds.length ? ds.map(placed) : "no diagnostics"; };
show("4c. a namespace computed from the record (a stateless construct's `names`): a misspelled column, at .check() and at lower()", () => {
  const b = tables("x").table("sales", { columns: ["region", "total"] }).table("staff", { columns: ["person"] })
    .sort({ table: "sales", column: "totl" });
  return { check: diags(b), lower: lowered(b) };
});
show("4d. the same namespace: another table's column", () => lowered(
  tables("x").table("sales", { columns: ["region", "total"] }).table("staff", { columns: ["person"] }).sort({ table: "sales", column: "person" })));

// 5. A call's site when something stands between the author and the builder.
show("5a. a wrapper in another file makes the builder call", () => diags(
  connect(host("x"), "lead", "voice")));
const mine = (/** @type {any} */ b) =>
  b.named("lead", 7);
show("5b. the author's own helper in the Program's file makes it", () => diags(
  mine(host("x"))));

// 6. A package's views.
show("6. <part>.view: its keys, and a view nobody declared", () => ({ keys: Object.keys(lead.view), known: lead.view.nonsense.known, part: diags(lead) }));

// 7. A nested value written as calls.
show("7a. a hand-written call whose first argument may be options: a first child that is an object", () => ({
  "box({ gap: 2 }, \"a\")": box({ gap: 2 }, "a"),
  "box(box(\"a\"), \"b\")": box(box("a"), "b"),
}));
show("7b. a handle as a leaf of a nested literal", () => diags(host("x").tree({ items: ["a", { items: [lead.out.level] }] })));
