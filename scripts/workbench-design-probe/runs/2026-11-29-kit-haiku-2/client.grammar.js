import { defineGrammar, name, ref, data, listOf, oneOf, enumOf } from "kit/define";
import { clientLang, PACKAGES } from "./client.dialect.js";

const PACKAGE_NAMES = Object.keys(PACKAGES);
const kindOf = (pkg, port) => PACKAGES[pkg].outputs[port] ?? PACKAGES[pkg].inputs[port];
const isOutput = (pkg, port) => port in PACKAGES[pkg].outputs;
const isInput = (pkg, port) => port in PACKAGES[pkg].inputs;

export const page = defineGrammar(clientLang, {
  root: "page",
  shapes: {
    // A page is rows, columns and tabs of placed things. Each panel and knob is placed once.
    cell: oneOf(
      { row: listOf("cell") },
      { column: listOf("cell") },
      { tabs: listOf("cell") },
      { panel: ref("panel", { use: "once" }) },
      { knob: ref("knob", { use: "once" }) },
    ),
    // What a panel shows. A program's view is declared at most once.
    place: oneOf(
      { editor: listOf(ref("program")) },
      { view: ref("program", { use: "atMostOnce" }) },
      { readout: { program: ref("program"), output: "string" } },
      { problems: listOf(ref("program")) },
      { log: enumOf(["run"]) },
      { time: enumOf(["run"]) },
    ),
  },
  constructs: {
    page: {
      opens: [name()],
      slots: {
        knob: { kind: "decl", args: [name("knob"), data({ label: "string", "size?": enumOf(["normal", "large"]) })] },
        panel: { kind: "decl", args: [name("panel"), data("place")] },
        wire: { kind: "decl", args: [ref("program"), data("string"), ref("program"), data("string")] },
        layout: { kind: "decl", args: [data("cell")], once: true, required: true },
        start: { kind: "decl", args: [data(enumOf(["on open", "paused"]))], once: true, required: true },
        broken: { kind: "decl", args: [data("string")], once: true },
      },
      check(record, ctx) {
        const programs = Object.fromEntries((record.program ?? []).map((p) => [p.program, p]));

        // A wire runs from an output to an input of the same kind; each value input takes one wire.
        const fed = new Set();
        (record.wire ?? []).forEach((w, i) => {
          const [from, fport, to, tport] = w;
          const f = programs[from];
          const t = programs[to];
          if (!f || !t) return; // a missing name is already B003
          if (fport === undefined || tport === undefined) return; // a missing port is already B004
          const at = { slot: "wire", index: i };
          if (!isOutput(f.package, fport)) {
            const why = isInput(f.package, fport)
              ? `'${fport}' is an input of ${f.package}, and a wire starts at an output`
              : `${f.package} declares no output '${fport}'`;
            return ctx.error("A002", `wire from '${from}': ${why}`, {
              at,
              tip: `start the wire at one of ${f.package}'s outputs: ${Object.keys(PACKAGES[f.package].outputs).join(", ") || "(none)"}`,
            });
          }
          if (!isInput(t.package, tport)) {
            const why = isOutput(t.package, tport)
              ? `'${tport}' is an output of ${t.package}, and a wire ends at an input`
              : `${t.package} declares no input '${tport}'`;
            return ctx.error("A002", `wire into '${to}': ${why}`, {
              at,
              tip: `end the wire at one of ${t.package}'s inputs: ${Object.keys(PACKAGES[t.package].inputs).join(", ") || "(none)"}`,
            });
          }
          const ok = kindOf(f.package, fport);
          const want = kindOf(t.package, tport);
          if (ok !== want)
            return ctx.error("A003", `wire ${from}.${fport} (${ok}) into ${to}.${tport} (${want}): the kinds differ`, {
              at,
              tip: "a value output feeds a value input, and an event output an event input",
            });
          if (want === "value") {
            const key = `${to}.${tport}`;
            if (fed.has(key))
              return ctx.error("A005", `value input ${key} is fed by two wires`, {
                at,
                tip: `keep one wire into ${key}; a value input takes one source`,
              });
            fed.add(key);
          }
        });

        // A readout shows a value output, and only one.
        for (const [pname, place] of Object.entries(record.panel ?? {})) {
          const r = place.readout;
          if (!r) continue;
          const p = programs[r.program];
          if (!p) continue;
          if (PACKAGES[p.package].outputs[r.output] !== "value")
            ctx.error("A004", `readout '${pname}': ${p.package} has no value output '${r.output}'`, {
              at: { slot: "panel", name: pname },
              tip: `read a value output of ${p.package}: ${Object.entries(PACKAGES[p.package].outputs)
                .filter(([, k]) => k === "value")
                .map(([n]) => n)
                .join(", ") || "(none)"}`,
            });
        }

        // A page knob must drive at least one package knob.
        const bound = new Set((record.program ?? []).flatMap((p) => (p.bind ?? []).map((b) => b[1])));
        for (const k of Object.keys(record.knob ?? {}))
          if (!bound.has(k))
            ctx.error("A006", `knob '${k}' drives no package knob`, {
              at: { slot: "knob", name: k },
              tip: `bind it in a program: .bind("<package knob>", "${k}")`,
            });

        // A program's text sits in at most one editor.
        const inEditor = {};
        for (const place of Object.values(record.panel ?? {})) {
          for (const p of place.editor ?? []) inEditor[p] = (inEditor[p] ?? 0) + 1;
        }
        for (const [p, n] of Object.entries(inEditor))
          if (n > 1) ctx.error("A008", `the text of '${p}' is in ${n} editors`, {
            tip: "keep it in one editor panel; list it there only",
          });

        // A text a person can edit must be in an editor.
        for (const p of record.program ?? [])
          if (p.editable && !inEditor[p.program])
            ctx.error("A009", `program '${p.program}' is editable but no editor shows its text`, {
              tip: `add it to an editor panel, or write .editable(false) in '${p.program}'`,
            });
      },
    },

    program: {
      parent: "page",
      required: true,
      opens: [name("program"), data(enumOf(PACKAGE_NAMES), { as: "package" })],
      slots: {
        text: { kind: "decl", args: [data("string")], once: true, required: true },
        editable: { kind: "decl", args: [data("boolean")], once: true, required: true },
        bind: { kind: "decl", args: [data("string"), ref("knob")] },
        reset: { kind: "decl", args: [data("boolean")], once: true },
      },
      check(record, ctx) {
        const pkg = PACKAGES[record.package];
        (record.bind ?? []).forEach((b, i) => {
          if (!pkg.knobs.includes(b[0]))
            ctx.error("A001", `${record.package} declares no knob '${b[0]}'`, {
              at: { slot: "bind", index: i },
              tip: `bind one of ${record.package}'s knobs: ${pkg.knobs.join(", ") || "(none)"}`,
            });
        });
        if (record.reset && !record.editable)
          ctx.error("A007", `program '${record.program}' has a reset button but its text is not editable`, {
            tip: "reset returns an edited text to its start; write .editable(true), or drop .reset",
          });
      },
    },
  },
});
