import { defineGrammar, name, ref, data, rest, enumOf, recordOf } from "kit/define";
import { clientDialect } from "./client.dialect.js";

// ---- reading the record so far (docs/record.md) ----

const LEAVES = ["editor", "view", "problems", "log", "knob", "readout", "transport", "reset", "status", "message"];
const CONTAINERS = ["row", "column", "tabs"];
const KINDS = ["views", "knobs", "inputs", "outputs"];
const KIND_WORD = { views: "view", knobs: "knob", inputs: "input", outputs: "output" };
const A_KIND = { views: "a view", knobs: "a knob", inputs: "an input", outputs: "an output" };

const asList = (v) => (Array.isArray(v) ? v : v === undefined ? [] : [v]);
const membersOf = (pkg, kind) => {
  const m = pkg?.[kind];
  if (Array.isArray(m)) return m;
  return m && typeof m === "object" ? Object.keys(m) : [];
};

// "lead.cutoff" -> what it names, or an error reported on the call.
function resolve(address, want, call, ctx, arg) {
  const programs = ctx.program.programs ?? {};
  const packages = ctx.program.packages ?? {};
  const parts = typeof address === "string" ? address.split(".") : [];
  if (parts.length !== 2 || parts[0] === "" || parts[1] === "") {
    ctx.error("E001", `"${address}" is not an address: an address is a program's name, a dot, and the name of one ${KIND_WORD[want]} its package declares`,
      { arg, tip: `write "<program>.<${KIND_WORD[want]}>", for example "${Object.keys(programs)[0] ?? "curve"}.${KIND_WORD[want]}Name"` });
    return null;
  }
  const [prog, member] = parts;
  if (!(prog in programs)) {
    ctx.error("E002", `"${address}": no program named "${prog}" is declared above this line`,
      { arg, suggest: Object.keys(programs).map((p) => `${p}.${member}`), tip: `declare it first with .program("${prog}", "<package>", { text: "<its text>" }), above every line that names it` });
    return null;
  }
  const pkgName = asList(programs[prog])[0];
  const pkg = packages[pkgName];
  if (!membersOf(pkg, want).includes(member)) {
    const other = KINDS.find((k) => k !== want && membersOf(pkg, k).includes(member));
    const have = membersOf(pkg, want);
    if (other) {
      ctx.error("E004", `"${address}" is ${A_KIND[other]} of package "${pkgName}", and this place takes ${A_KIND[want]}`,
        { arg, tip: have.length ? `the ${want} of "${pkgName}" are: ${have.join(", ")}` : `package "${pkgName}" declares no ${want}` });
    } else {
      ctx.error("E003", `"${address}": package "${pkgName}" (the package of program "${prog}") declares no ${KIND_WORD[want]} named "${member}"`,
        { arg, suggest: have.map((m) => `${prog}.${m}`), tip: have.length ? `the ${want} of "${pkgName}" are: ${have.join(", ")}` : `package "${pkgName}" declares no ${want}; list it in .uses("${pkgName}", { ${want}: … }) if the package has it` });
    }
    return null;
  }
  const flow = want === "inputs" || want === "outputs" ? pkg[want][member] : undefined;
  return { prog, member, pkgName, flow };
}

// every earlier call of a slot whose first argument is a name: [[name, value], …] without the call being made
const earlier = (ctx, slot, self) => Object.entries(ctx.program[slot] ?? {}).filter(([n]) => n !== self);

const placedIn = (ctx, self) => {
  const where = {};
  for (const kind of CONTAINERS)
    for (const [n, items] of earlier(ctx, kind, self))
      for (const item of asList(items)) where[item] = n;
  return where;
};

function containerCheck(call, ctx) {
  const [self, ...items] = call.args;
  const kind = call.slot;
  if (items.length === 0) {
    ctx.error("E020", `${kind} "${self}" holds no pane`, { tip: `name the panes it holds, in order: .${kind}("${self}", "<pane>", "<pane>")` });
    return;
  }
  const where = placedIn(ctx, self);
  const seen = new Set();
  items.forEach((item, i) => {
    if (item === self) ctx.error("E021", `${kind} "${self}" holds itself`, { arg: i + 1, tip: "a container holds other panes; take its own name out of its list" });
    else if (seen.has(item)) ctx.error("E022", `pane "${item}" is placed twice in ${kind} "${self}"`, { arg: i + 1, tip: `a pane has one place; to show the same thing twice, declare a second pane for it under another name` });
    else if (item in where) ctx.error("E022", `pane "${item}" is already placed in "${where[item]}"`, { arg: i + 1, tip: `a pane has one place; take "${item}" out of "${where[item]}" or out of "${self}", or declare a second pane under another name` });
    seen.add(item);
  });
  // a loop: self holds x, x holds … holds self
  const holds = {};
  for (const k of CONTAINERS) for (const [n, its] of Object.entries(ctx.program[k] ?? {})) holds[n] = asList(its);
  const stack = [...items], visited = new Set();
  while (stack.length) {
    const p = stack.pop();
    if (p === self && !items.includes(self)) {
      ctx.error("E021", `${kind} "${self}" ends up inside itself`, { tip: `one of the panes it holds holds "${self}" in turn; a pane sits in one container only, and containers nest downward` });
      break;
    }
    if (visited.has(p)) continue;
    visited.add(p);
    for (const q of holds[p] ?? []) stack.push(q);
  }
}

const container = { kind: "decl", args: [name("pane"), rest(ref("pane"))], check: containerCheck };

export const client = defineGrammar(clientDialect, {
  root: "client",
  constructs: {
    client: {
      opens: [name()],
      slots: {
        // ---- what the page runs ----
        uses: {
          kind: "decl", as: "packages",
          args: [name("package"), data({
            "views?": "string[]",
            "knobs?": "string[]",
            "inputs?": recordOf(enumOf(["value", "event"])),
            "outputs?": recordOf(enumOf(["value", "event"])),
          })],
          check(call, ctx) {
            const decl = call.args[1] ?? {};
            for (const kind of KINDS) {
              const seen = new Set();
              for (const m of membersOf(decl, kind)) {
                if (m.includes(".") || m === "") ctx.error("E005", `"${m}" cannot be the name of ${A_KIND[kind]}: a name holds no dot and is not empty`, { arg: 1, tip: "write the name exactly as the package declares it" });
                else if (seen.has(m)) ctx.error("E006", `package "${call.args[0]}" lists the ${KIND_WORD[kind]} "${m}" twice`, { arg: 1, tip: `list each ${KIND_WORD[kind]} once` });
                seen.add(m);
              }
            }
          },
        },
        program: {
          kind: "decl", as: "programs",
          args: [name("program"), ref("package"), data({ text: "string", "locked?": "boolean" })],
        },
        wire: {
          kind: "decl", args: [data("string"), data("string")],
          check(call, ctx) {
            const from = resolve(call.args[0], "outputs", call, ctx, 0);
            const to = resolve(call.args[1], "inputs", call, ctx, 1);
            if (!from || !to) return;
            if (from.flow !== to.flow)
              ctx.error("E010", `"${call.args[0]}" is ${from.flow === "event" ? "a stream of events" : "a value"} and "${call.args[1]}" takes ${to.flow === "event" ? "a stream of events" : "a value"}`,
                { arg: 1, tip: "wire a value output to a value input, and an event output to an event input" });
            const wires = asList(ctx.program.wire).slice(0, -1);
            const before = wires.find((w) => w[1] === call.args[1]);
            if (before) ctx.error("E011", `input "${call.args[1]}" is already fed by "${before[0]}"`, { arg: 1, tip: "an input takes one wire; an output may feed many inputs" });
          },
        },
        start: { kind: "decl", args: [data(enumOf(["running", "paused"]))], once: true },

        // ---- panes: one thing on the page, each with a name ----
        editor: { kind: "decl", args: [name("pane"), rest(ref("program"))],
          check(call, ctx) {
            if (call.args.length < 2) ctx.error("E030", `editor "${call.args[0]}" names no program`, { tip: `name the programs whose text it shows: .editor("${call.args[0]}", "<program>"); with several, it switches among them` });
          } },
        view: { kind: "decl", args: [name("pane"), data("string")],
          check(call, ctx) { resolve(call.args[1], "views", call, ctx, 1); } },
        problems: { kind: "decl", args: [name("pane"), rest(ref("program"))],
          check(call, ctx) {
            if (call.args.length < 2) ctx.error("E030", `problems list "${call.args[0]}" names no program`, { tip: `name the programs whose problems it lists: .problems("${call.args[0]}", "<program>")` });
          } },
        log: { kind: "decl", args: [name("pane")] },
        knob: { kind: "decl", args: [name("pane"), rest(data("string"))],
          check(call, ctx) {
            const [self, ...targets] = call.args;
            if (targets.length === 0) { ctx.error("E030", `knob "${self}" drives nothing`, { tip: `name the knob it drives: .knob("${self}", "<program>.<knob>")` }); return; }
            const driven = {};
            for (const [n, ts] of earlier(ctx, "knob", self)) for (const t of asList(ts)) driven[t] = n;
            let first = null;
            targets.forEach((t, i) => {
              const r = resolve(t, "knobs", call, ctx, i + 1);
              if (!r) return;
              if (targets.indexOf(t) < i) ctx.error("E031", `knob "${self}" names "${t}" twice`, { arg: i + 1, tip: "name each knob it drives once" });
              else if (t in driven) ctx.error("E031", `"${t}" is already driven by knob "${driven[t]}"`, { arg: i + 1, tip: `one control drives a knob; add "${t}" to knob "${driven[t]}" or take it out of there` });
              if (!first) first = r;
              else if (r.pkgName !== first.pkgName || r.member !== first.member)
                ctx.error("E032", `knob "${self}" drives "${first.pkgName}"'s "${first.member}" and "${r.pkgName}"'s "${r.member}", which need not have the same range`,
                  { arg: i + 1, tip: `one control drives the same knob of several programs of one package; give "${t}" a .knob of its own` });
            });
          } },
        readout: { kind: "decl", args: [name("pane"), data("string")],
          check(call, ctx) {
            const r = resolve(call.args[1], "outputs", call, ctx, 1);
            if (r && r.flow !== "value") ctx.error("E033", `"${call.args[1]}" is a stream of events, and a readout shows a value's latest`, { arg: 1, tip: "a readout takes a value output; events are shown by the log" });
          } },
        transport: { kind: "decl", args: [name("pane"), rest(data(enumOf(["pause", "back", "slider", "restart"])))],
          check(call, ctx) {
            const [self, ...parts] = call.args;
            if (parts.length === 0) ctx.error("E030", `transport "${self}" has no part`, { tip: `name its parts, in order: .transport("${self}", "pause", "back"); the parts are pause, back, slider, restart` });
            parts.forEach((p, i) => { if (parts.indexOf(p) < i) ctx.error("E034", `transport "${self}" has "${p}" twice`, { arg: i + 1, tip: "name each part once" }); });
          } },
        reset: { kind: "decl", args: [name("pane"), ref("program")],
          check(call, ctx) {
            const p = asList((ctx.program.programs ?? {})[call.args[1]]);
            if (p[1]?.locked) ctx.error("E035", `program "${call.args[1]}" is locked, so its text never leaves how it started`, { arg: 1, tip: "a reset button is for a program a person can edit; drop this line or drop locked: true" });
          } },
        status: { kind: "decl", args: [name("pane")] },
        message: { kind: "decl", args: [name("pane"), data("string")] },

        // ---- containers: where panes go ----
        row: container,
        column: container,
        tabs: container,
        weight: { kind: "decl", args: [ref("pane"), data("number", { min: 0.1, max: 100 })],
          check(call, ctx) {
            const before = asList(ctx.program.weight).slice(0, -1).find((w) => w[0] === call.args[0]);
            if (before) ctx.error("E023", `pane "${call.args[0]}" is given a weight twice`, { arg: 0, tip: "keep one .weight line per pane" });
          } },
        page: { kind: "decl", args: [ref("pane")], once: true, required: true },
        whenBroken: { kind: "decl", args: [ref("pane")], once: true },
      },
      rejected: {
        layout: { message: "there is no layout tree: a page is built from named panes", fix: '.row("<name>", "<pane>", "<pane>"), .column(…) or .tabs(…), then .page("<name>")' },
        split: { message: "there is no split: a page is built from named panes", fix: '.row("<name>", "<pane>", "<pane>") or .column("<name>", "<pane>", "<pane>")' },
        stack: { message: "there is no stack; panes side by side are a row, one over the other a column", fix: '.column("<name>", "<pane>", "<pane>")' },
        package: { message: "a package is named with .uses", fix: '.uses("<package>", { views: ["<view>"], knobs: ["<knob>"], inputs: { <input>: "value" }, outputs: { <output>: "event" } })' },
        param: { message: "a client has no params of its own; a knob on the page drives a package's knob", fix: '.knob("<name>", "<program>.<knob>")' },
        slider: { message: "a package's knob is shown with .knob; the time slider is a part of .transport", fix: '.knob("<name>", "<program>.<knob>") or .transport("<name>", "slider")' },
        button: { message: "the buttons a client has are the transport's parts and .reset", fix: '.transport("<name>", "pause", "back", "restart") or .reset("<name>", "<program>")' },
        text: { message: "a program's text is shown by an editor; a fixed line is a message", fix: '.editor("<name>", "<program>") or .message("<name>", "<the line>")' },
        show: { message: "the page's top pane is named with .page", fix: '.page("<pane>")' },
      },
      check(record, ctx) {
        const panes = [];
        for (const kind of [...LEAVES, ...CONTAINERS]) for (const n of Object.keys(record[kind] ?? {})) panes.push(n);
        const where = {};
        for (const kind of CONTAINERS) for (const [n, items] of Object.entries(record[kind] ?? {})) for (const item of asList(items)) where[item] = n;
        const tops = [["page", record.page], ["whenBroken", record.whenBroken]].filter(([, p]) => typeof p === "string");
        for (const [slot, p] of tops)
          if (p in where) ctx.error("E024", `.${slot}("${p}"): pane "${p}" already sits in "${where[p]}"`, { tip: `.${slot} names a pane no container holds; name "${where[p]}" or a pane of its own` });
        if (typeof record.page === "string" && record.page === record.whenBroken)
          ctx.error("E024", `.page and .whenBroken both name "${record.page}"`, { tip: "whenBroken names a different pane, shown in the page's place when the run breaks; drop the line to keep the page" });
        const topNames = tops.map(([, p]) => p);
        for (const p of panes)
          if (!(p in where) && !topNames.includes(p))
            ctx.error("E025", `pane "${p}" is declared and placed nowhere`, { tip: `name "${p}" in a .row, .column or .tabs, or drop its line` });
        const weights = asList(record.weight);
        for (const w of weights)
          if (Array.isArray(w) && !(w[0] in where))
            ctx.error("E026", `.weight("${w[0]}", …): pane "${w[0]}" sits in no row, column or tabs, so it has nothing to share`, { tip: "a weight is a pane's share of its container; drop this line" });
      },
    },
  },
});
