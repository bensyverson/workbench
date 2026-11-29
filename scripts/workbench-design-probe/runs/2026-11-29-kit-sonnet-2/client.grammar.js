import { defineGrammar, name, data, opt, ref, oneOf, listOf, enumOf, didYouMean } from "kit/define";
import { clientDialect } from "./client.dialect.js";

// What each package declares (task.md). Adding a package means adding a row here.
const PACKAGES = {
  plot: { graph: "view", zoom: "knob", area: "value output" },
  voice: { note: "event input", signal: "value output", cutoff: "knob", depth: "knob", face: "view" },
  keys: { played: "event output", grid: "view" },
  mixer: { a: "value input", b: "value input", c: "value input", mix: "value output", level: "knob", meter: "view" },
};

const own = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
const many = (v) => (Array.isArray(v) ? v : [v]);
const membersOf = (pkg, kinds) => Object.keys(PACKAGES[pkg]).filter((m) => kinds.includes(PACKAGES[pkg][m]));

// The programs a Program declares: name -> { pkg, text?, fixed? }.
function programsOf(record) {
  const out = new Map();
  for (const [n, v] of Object.entries(record.program ?? {})) {
    const [pkg, options] = many(v);
    out.set(n, { pkg, ...(options ?? {}) });
  }
  return out;
}

// "<program>.<member>" of one of the wanted kinds. Gives { prog, pkg, member, kind } or { problem, tip }.
function resolve(address, programs, kinds) {
  const wanted = kinds.join(" or ");
  const a = (kind) => `${kind.startsWith("event") ? "an" : "a"} ${kind}`;
  const parts = String(address).split(".");
  const all = [];
  for (const [p, { pkg }] of programs) if (own(PACKAGES, pkg)) for (const m of membersOf(pkg, kinds)) all.push(`${p}.${m}`);
  const tip = all.length ? `write one of: ${all.map((a) => `"${a}"`).join(", ")}` : `no program here has a ${wanted}; add a .program of a package that has one`;
  if (parts.length !== 2) return { problem: `'${address}' is not "<program>.<name>".`, tip };
  const [prog, member] = parts;
  if (!programs.has(prog)) return { problem: `no program is called '${prog}'.${didYouMean(prog, [...programs.keys()])}`, tip };
  const { pkg } = programs.get(prog);
  if (!own(PACKAGES, pkg)) return { problem: `'${prog}' has no known package.`, tip: "fix its .program line first" };
  if (!own(PACKAGES[pkg], member))
    return { problem: `package '${pkg}' declares no '${member}'.${didYouMean(member, Object.keys(PACKAGES[pkg]))}`, tip };
  const kind = PACKAGES[pkg][member];
  if (!kinds.includes(kind)) return { problem: `'${address}' is ${a(kind)}, and this place takes ${a(wanted)}.`, tip };
  return { prog, pkg, member, kind };
}

function checkClient(record, ctx) {
  const programs = programsOf(record);
  const used = new Set();

  for (const [n, p] of programs) {
    const at = { slot: "program", name: n };
    if (!own(PACKAGES, p.pkg))
      ctx.error("E001", `there is no package '${p.pkg}'.${didYouMean(String(p.pkg), Object.keys(PACKAGES))}`, { at, tip: `write one of: ${Object.keys(PACKAGES).join(", ")}` });
    if (p.fixed && p.text === undefined)
      ctx.error("E002", `'${n}' is fixed but has no text, and nobody could ever give it one.`, { at, tip: `add text: "<its program>"` });
  }

  // Wires.
  const fed = new Set();
  const feeds = new Map(); // program -> programs it feeds
  const reaches = (from, to, seen = new Set()) =>
    from === to || (!seen.has(from) && seen.add(from) && [...(feeds.get(from) ?? [])].some((next) => reaches(next, to, seen)));
  (record.wire ?? []).forEach(([from, to], index) => {
    const at = { slot: "wire", index };
    const a = resolve(from, programs, ["value output", "event output"]);
    const b = resolve(to, programs, ["value input", "event input"]);
    for (const [r, side] of [[a, "first"], [b, "second"]])
      if (r.problem) ctx.error("E010", `the ${side} end of this wire: ${r.problem}`, { at, tip: `a wire is .wire("<program>.<output>", "<program>.<input>"); ${r.tip}` });
    if (a.problem || b.problem) return;
    used.add(a.prog).add(b.prog);
    const kind = a.kind.split(" ")[0];
    if (!b.kind.startsWith(kind))
      return ctx.error("E011", `'${from}' does not fit '${to}': ${a.kind} into ${b.kind}.`, { at, tip: "wire a value output to a value input, and an event output to an event input" });
    if (fed.has(to)) return ctx.error("E012", `'${to}' is already fed by another wire.`, { at, tip: "an input takes one wire; remove one of them" });
    fed.add(to);
    if (reaches(b.prog, a.prog))
      return ctx.error("E013", `this wire makes a loop: '${b.prog}' already feeds '${a.prog}'.`, { at, tip: "remove a wire of the loop" });
    feeds.set(a.prog, (feeds.get(a.prog) ?? new Set()).add(b.prog));
  });

  // The screen.
  const nodes = ctx.nodes("screen");
  if (nodes.length === 0) return; // the kit has already refused the screen
  const placed = new Set();
  const edited = new Set();
  const resets = [];
  const transport = new Set();
  const once = (key, what, node) => {
    if (placed.has(key)) ctx.error("E020", `${what} is placed twice.`, { at: node.at, tip: "keep one of the two" });
    placed.add(key);
  };
  const member = (address, kinds, node) => {
    const r = resolve(address, programs, kinds);
    if (r.problem) { ctx.error("E021", r.problem, { at: node.at, tip: r.tip }); return null; }
    used.add(r.prog);
    return r;
  };
  for (const node of nodes) {
    const v = node.value;
    if ((v.columns || v.rows) && v.sizes && v.sizes.length !== (v.columns ?? v.rows).length)
      ctx.error("E022", `sizes has ${v.sizes.length} numbers for ${(v.columns ?? v.rows).length} places.`, { at: node.at, tip: "give one size per place, or leave sizes out" });
    if (v.editor !== undefined) for (const p of many(v.editor)) {
      once(`editor ${p}`, `the text of '${p}'`, node);
      edited.add(p); used.add(p);
    }
    if (v.problems !== undefined) for (const p of many(v.problems)) { once(`problems ${p}`, `the problems of '${p}'`, node); used.add(p); }
    if (v.log !== undefined) {
      if (v.log !== true) ctx.error("E023", "log: false shows nothing.", { at: node.at, tip: "write { log: true }, or leave the log out" });
      once("log", "the log", node);
    }
    if (v.view !== undefined && member(v.view, ["view"], node)) once(`view ${v.view}`, `the view '${v.view}'`, node);
    if (v.readout !== undefined && member(v.readout, ["value output"], node)) once(`readout ${v.readout}`, `the readout of '${v.readout}'`, node);
    if (v.knob !== undefined) {
      let first = null;
      for (const address of many(v.knob)) {
        const r = member(address, ["knob"], node);
        if (!r) continue;
        once(`knob ${address}`, `the knob '${address}'`, node);
        first ??= r;
        if (r.pkg !== first.pkg || r.member !== first.member)
          ctx.error("E024", `one knob drives '${first.prog}.${first.member}' and '${address}', which are not the same knob of one package, so their ranges may differ.`, { at: node.at, tip: "give each its own { knob: … }" });
      }
    }
    if (v.reset !== undefined) { once(`reset ${v.reset}`, `the reset button of '${v.reset}'`, node); resets.push([v.reset, node]); used.add(v.reset); }
    if (v.transport !== undefined) for (const t of v.transport) { once(`transport ${t}`, `the '${t}' control`, node); transport.add(t); }
  }

  for (const [p, node] of resets) {
    const prog = programs.get(p);
    if (!prog) continue; // B003
    if (prog.fixed) ctx.error("E030", `'${p}' is fixed, so there is nothing to reset.`, { at: node.at, tip: "remove this reset button" });
    else if (!edited.has(p)) ctx.error("E031", `no editor shows '${p}', so its text never changes.`, { at: node.at, tip: `add { editor: "${p}" }, or remove this reset button` });
    else if (prog.text === undefined) ctx.error("E032", `'${p}' has no starting text to go back to.`, { at: node.at, tip: `add text: "<its program>" to .program("${p}", …)` });
  }

  for (const [n, p] of programs) {
    const at = { slot: "program", name: n };
    if (!used.has(n)) ctx.error("E040", `nothing shows or wires '${n}'.`, { at, tip: "put it on the screen or in a wire, or remove it" });
    if (!edited.has(n) && p.text === undefined)
      ctx.error("E041", `'${n}' has no text and no editor shows it, so it can never run.`, { at, tip: `add text: "<its program>", or { editor: "${n}" }` });
  }

  const start = record.start;
  if (start === "paused" && !transport.has("pause"))
    ctx.error("E050", "the page opens paused and has no control that resumes it.", { at: { slot: "start" }, tip: `write .start("running"), or add { transport: ["pause"] } to the screen` });
}

const one = oneOf(ref("program"), listOf(ref("program"), { min: 1 }));
const sizes = listOf(data("number", { above: 0 }));

export const client = defineGrammar(clientDialect, {
  root: "client",
  shapes: {
    node: oneOf("columns", "rows", "tabs", "editor", "problems", "log", "view", "readout", "knob", "transport", "reset", "heading"),
    columns: { columns: listOf("node", { min: 2 }), "sizes?": sizes },
    rows: { rows: listOf("node", { min: 2 }), "sizes?": sizes },
    tabs: { tabs: listOf("node", { min: 2 }) },
    editor: { editor: one },
    problems: { problems: one },
    log: { log: "boolean" },
    view: { view: "string" },
    readout: { readout: "string", "label?": "string" },
    knob: { knob: oneOf("string", listOf("string", { min: 1 })), "label?": "string", "large?": "boolean" },
    transport: { transport: listOf(enumOf(["pause", "back", "slider", "restart"]), { min: 1 }) },
    reset: { reset: ref("program"), "label?": "string" },
    heading: { heading: "string" },
  },
  constructs: {
    client: {
      opens: [name()],
      slots: {
        program: { kind: "decl", args: [name("program"), data("string"), opt(data({ "text?": "string", "fixed?": "boolean" }))] },
        wire: { kind: "decl", args: [data("string"), data("string")] },
        start: { kind: "decl", args: [data(enumOf(["running", "paused"]))], once: true, required: true },
        broken: { kind: "decl", args: [data("string")], once: true,
          check(call, ctx) { if (typeof call.args[0] === "string" && call.args[0].trim() === "") ctx.error("E051", "the line shown for a broken run is empty.", { arg: 0, tip: `write .broken("<the line to show>")` }); } },
        screen: { kind: "decl", args: [data("node")], once: true, required: true },
      },
      rejected: {
        knob: { message: "a knob is a place on the screen, not a declaration", fix: `{ knob: "<program>.<knob>" } inside .screen(…)` },
        editor: { message: "an editor is a place on the screen", fix: `{ editor: "<program>" } inside .screen(…)` },
        view: { message: "a view is a place on the screen", fix: `{ view: "<program>.<view>" } inside .screen(…)` },
      },
      check: checkClient,
    },
  },
});
