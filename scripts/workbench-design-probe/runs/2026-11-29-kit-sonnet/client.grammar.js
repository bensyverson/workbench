import { defineGrammar, name, ref, data, rest, opt, enumOf } from "kit/define";
import { clientDialect } from "./client.dialect.js";

// What each package declares. A stand-in, copied by hand from the task: the kit gives a Grammar
// no way to read another package's declarations (REPORT.md, Gaps).
const PACKAGES = {
  plot:  { knob: ["zoom"], view: ["graph"], valueOut: ["area"] },
  voice: { eventIn: ["note"], valueOut: ["signal"], knob: ["cutoff", "depth"], view: ["face"] },
  keys:  { eventOut: ["played"], view: ["grid"] },
  mixer: { valueIn: ["a", "b", "c"], valueOut: ["mix"], knob: ["level"], view: ["meter"] },
};
const KINDS = {
  knob: "a knob", view: "a view", eventIn: "an event input", eventOut: "an event output",
  valueIn: "a value input", valueOut: "a value output",
};
const CONTAINERS = ["row", "column", "tabs"];

const list = (v) => (v === undefined ? [] : [v].flat());
const own = (o, k) => o !== undefined && Object.prototype.hasOwnProperty.call(o, k);
const programsOf = (record) => record.program ?? {};

// Every "program.member" of the given kinds that the Program has declared so far.
function endpoints(record, kinds) {
  const out = [];
  for (const [p, [pkg]] of Object.entries(programsOf(record))) {
    for (const kind of kinds) for (const m of PACKAGES[pkg]?.[kind] ?? []) out.push(`${p}.${m}`);
  }
  return out;
}

// Resolves "program.member" and holds it to the wanted kinds; reports and returns null otherwise.
function endpoint(ctx, text, arg, wanted, what) {
  if (typeof text !== "string") return null;
  const good = endpoints(ctx.program, wanted);
  const choices = good.length ? `write one of: ${good.map((e) => `"${e}"`).join(", ")}` : `declare a .program(…) above whose package has ${wanted.map((k) => KINDS[k]).join(" or ")}`;
  const parts = text.split(".");
  if (parts.length !== 2) {
    ctx.error("E002", `'${text}' is not "program.name"`, { arg, tip: choices });
    return null;
  }
  const [p, member] = parts;
  if (!own(programsOf(ctx.program), p)) {
    ctx.error("E002", `no program '${p}' is declared above this line.`, { arg, suggest: good, tip: choices });
    return null;
  }
  const pkg = programsOf(ctx.program)[p][0];
  if (!own(PACKAGES, pkg)) return null; // already refused at .program
  const kind = Object.keys(PACKAGES[pkg]).find((k) => PACKAGES[pkg][k].includes(member));
  if (!kind) {
    ctx.error("E003", `package '${pkg}' (program '${p}') declares nothing named '${member}'.`, { arg, suggest: good, tip: choices });
    return null;
  }
  if (!wanted.includes(kind)) {
    ctx.error("E004", `'${text}' is ${KINDS[kind]}, but ${what}`, { arg, tip: choices });
    return null;
  }
  return { program: p, member, kind };
}

// Refuses a second use of a thing, counted over the whole record (this call included).
const count = (items, x) => items.filter((i) => i === x).length;
const entries = (record, slot) => Object.values(record[slot] ?? {});

// A list argument after the part's name: at least `min` items, none twice in this call.
function items(ctx, call, min, tip) {
  const got = call.args.slice(1).flat();
  if (got.length < min) ctx.error("E005", `'${call.args[0]}' needs at least ${min} after its name, not ${got.length}`, { tip });
  got.forEach((x, i) => {
    if (got.indexOf(x) !== i) ctx.error("E006", `'${x}' is written twice in '${call.args[0]}'`, { arg: i + 1, tip: "write it once" });
  });
  return got;
}

const container = (kind) => ({
  kind: "decl",
  args: [name("part"), rest(ref("part"))],
  check(call, ctx) {
    const got = items(ctx, call, 2, `write .${kind}("<name>", "<part>", "<part>", …); a single part needs no ${kind}`);
    const placed = CONTAINERS.flatMap((c) => entries(ctx.program, c).flatMap(list));
    new Set(got).forEach((x) => {
      if (count(placed, x) > count(got, x)) ctx.error("E007", `part '${x}' is already placed in another row, column or tabs`, { arg: got.indexOf(x) + 1, tip: "a part sits in one place; declare a second part of its own, or remove one of the two uses" });
    });
  },
});

// A widget that lists programs: each program in one such widget.
const programList = (slot, why) => ({
  kind: "decl",
  args: [name("part"), rest(ref("program"))],
  check(call, ctx) {
    const got = items(ctx, call, 1, `write .${slot}("<name>", "<program>", …)`);
    const all = entries(ctx.program, slot).flatMap(list);
    new Set(got).forEach((x) => {
      if (count(all, x) > count(got, x)) ctx.error("E008", `program '${x}' ${why}`, { arg: got.indexOf(x) + 1, tip: `keep it in one .${slot}` });
    });
  },
});

const TRANSPORT = ["pause", "back", "time", "restart"];

export const client = defineGrammar(clientDialect, {
  root: "client",
  constructs: {
    client: {
      opens: [name()],
      slots: {
        program: {
          kind: "decl",
          required: true,
          args: [name("program"), data("string"), data("string"), opt(data(enumOf(["locked"])))],
          check(call, ctx) {
            const pkg = call.args[1];
            if (!own(PACKAGES, pkg)) ctx.error("E001", `there is no package '${pkg}'.`, { arg: 1, suggest: Object.keys(PACKAGES), tip: `write one of: ${Object.keys(PACKAGES).join(", ")}` });
          },
        },
        wire: {
          kind: "decl",
          args: [data("string"), data("string")],
          check(call, ctx) {
            const from = endpoint(ctx, call.args[0], 0, ["eventOut", "valueOut"], "a wire starts at an output: write .wire(\"<program>.<output>\", \"<program>.<input>\")");
            const to = endpoint(ctx, call.args[1], 1, ["eventIn", "valueIn"], "a wire ends at an input (a knob is driven by .knob)");
            if (!from || !to) return;
            if ((from.kind === "eventOut") !== (to.kind === "eventIn")) {
              const match = endpoints(ctx.program, [from.kind === "eventOut" ? "eventIn" : "valueIn"]);
              ctx.error("E009", `'${call.args[0]}' is ${KINDS[from.kind]} and '${call.args[1]}' is ${KINDS[to.kind]}`, { arg: 1, tip: match.length ? `wire it to one of: ${match.join(", ")}` : "no declared program has an input of that sort; remove this wire" });
            }
            if (count((ctx.program.wire ?? []).map((w) => w[1]), call.args[1]) > 1) ctx.error("E010", `input '${call.args[1]}' is already fed by another wire`, { arg: 1, tip: "an input takes one wire; use another input or remove one wire" });
          },
        },

        editor: programList("editor", "already has an editor"),
        problems: programList("problems", "is already in a problems list"),
        view: {
          kind: "decl",
          args: [name("part"), data("string")],
          check(call, ctx) {
            if (!endpoint(ctx, call.args[1], 1, ["view"], ".view shows a view")) return;
            if (count(entries(ctx.program, "view").flatMap(list), call.args[1]) > 1) ctx.error("E011", `view '${call.args[1]}' is already shown by another .view`, { arg: 1, tip: "show each view once" });
          },
        },
        knob: {
          kind: "decl",
          args: [name("part"), rest(data("string"))],
          check(call, ctx) {
            const got = items(ctx, call, 1, "write .knob(\"<name>\", \"<program>.<knob>\", …)");
            const all = entries(ctx.program, "knob").flatMap(list);
            got.forEach((x, i) => {
              if (!endpoint(ctx, x, i + 1, ["knob"], ".knob drives knobs")) return;
              if (count(all, x) > count(got, x)) ctx.error("E011", `knob '${x}' is already driven by another .knob`, { arg: i + 1, tip: "one control per knob; list several knobs in one .knob to move them together" });
            });
          },
        },
        readout: {
          kind: "decl",
          args: [name("part"), data("string")],
          check(call, ctx) { endpoint(ctx, call.args[1], 1, ["valueOut"], ".readout shows a value output's latest value"); },
        },
        trigger: {
          kind: "decl",
          args: [name("part"), data("string")],
          check(call, ctx) {
            if (!endpoint(ctx, call.args[1], 1, ["eventIn"], ".trigger sends into an event input")) return;
            if (count(entries(ctx.program, "trigger").flatMap(list), call.args[1]) > 1) ctx.error("E011", `input '${call.args[1]}' already has a .trigger`, { arg: 1, tip: "one button per input" });
          },
        },
        log: { kind: "decl", args: [name("part")] },
        transport: {
          kind: "decl",
          args: [name("part"), rest(data(enumOf(TRANSPORT)))],
          check(call, ctx) {
            const got = items(ctx, call, 1, `write .transport("<name>", …) with any of: ${TRANSPORT.join(", ")}`);
            const all = entries(ctx.program, "transport").flatMap(list);
            new Set(got).forEach((x) => {
              if (count(all, x) > count(got, x)) ctx.error("E011", `'${x}' is already in another .transport`, { arg: got.indexOf(x) + 1, tip: "put each control on the page once" });
            });
          },
        },
        revert: {
          kind: "decl",
          args: [name("part"), ref("program")],
          check(call, ctx) {
            if (count(entries(ctx.program, "revert").flatMap(list), call.args[1]) > 1) ctx.error("E011", `program '${call.args[1]}' already has a .revert`, { arg: 1, tip: "one button per program" });
            if (programsOf(ctx.program)[call.args[1]]?.[2] === "locked") ctx.error("E012", `program '${call.args[1]}' is locked, so its text never changes and there is nothing to revert`, { arg: 1, tip: "name a program that is not locked, or remove this button" });
          },
        },

        row: container("row"),
        column: container("column"),
        tabs: container("tabs"),

        title: {
          kind: "decl",
          args: [ref("part"), data("string")],
          check(call, ctx) {
            if (count((ctx.program.title ?? []).map((t) => t[0]), call.args[0]) > 1) ctx.error("E013", `part '${call.args[0]}' already has a title`, { arg: 0, tip: "give it one title" });
          },
        },
        large: {
          kind: "decl",
          args: [ref("part")],
          check(call, ctx) {
            if (count((ctx.program.large ?? []).flatMap(list), call.args[0]) > 1) ctx.error("E013", `part '${call.args[0]}' is already large`, { arg: 0, tip: "write .large once" });
          },
        },
        page: { kind: "decl", args: [ref("part")], once: true, required: true },
        opens: { kind: "decl", args: [data(enumOf(["running", "paused"]))], once: true, required: true },
        whenBroken: { kind: "decl", args: [data("string")], once: true },
      },
      rejected: {
        split: { message: "there is no split", fix: ".row(\"<name>\", …) for side by side, .column(\"<name>\", …) for one over another" },
        stack: { message: "there is no stack", fix: ".column(\"<name>\", …)" },
        slider: { message: "there is no slider part", fix: ".knob(\"<name>\", \"<program>.<knob>\") or .transport(\"<name>\", \"time\")" },
        button: { message: "there is no general button", fix: ".trigger, .revert or .transport" },
        connect: { message: "outputs are joined to inputs by wire", fix: ".wire(\"<program>.<output>\", \"<program>.<input>\")" },
        text: { message: "a program's text is shown by an editor", fix: ".editor(\"<name>\", \"<program>\")" },
      },
      check(record, ctx) {
        const parts = new Map();
        for (const slot of ["editor", "problems", "view", "knob", "readout", "trigger", "log", "transport", "revert", ...CONTAINERS]) {
          for (const [n, v] of Object.entries(record[slot] ?? {})) parts.set(n, CONTAINERS.includes(slot) ? list(v) : []);
        }
        if (typeof record.page !== "string" || !parts.has(record.page)) return; // the kit reports it
        const shown = new Set();
        const walk = (n) => {
          if (shown.has(n)) return;
          shown.add(n);
          (parts.get(n) ?? []).forEach(walk);
        };
        walk(record.page);
        for (const [n, children] of parts) {
          if (children.includes(record.page)) ctx.error("E014", `'${record.page}' is the page, so '${n}' cannot hold it`, { tip: "name the outermost part in .page" });
          if (!shown.has(n)) ctx.error("E015", `part '${n}' is declared but is not on the page`, { tip: `put '${n}' in a row, column or tabs that leads to .page("${record.page}"), or delete it` });
        }
        const controls = entries(record, "transport").flatMap(list);
        if (record.opens === "paused" && !controls.includes("pause")) ctx.error("E016", "the page opens paused and has no control that resumes it", { tip: "add .transport(\"<name>\", \"pause\") and place it, or write .opens(\"running\")" });
      },
    },
  },
});
