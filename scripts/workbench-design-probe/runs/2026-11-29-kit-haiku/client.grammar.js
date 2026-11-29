import { defineGrammar, name, ref, data, enumOf } from "kit/define";
import { clientDialect, PACKAGES, GENERATED } from "./client.dialect.js";

const SIDES = ["left", "right", "top", "bottom", "fill"];
const ARRANGE = ["column", "row", "tabs"];

// "prog.member" -> [prog, member]
const split = (text) => {
  const dot = text.indexOf(".");
  return dot < 0 ? [text, ""] : [text.slice(0, dot), text.slice(dot + 1)];
};

export const client = defineGrammar(clientDialect, {
  root: "client",
  constructs: {
    client: {
      opens: [name()],
      slots: {
        start: { kind: "decl", args: [data(enumOf(["running", "paused"]))], once: true },
        transport: { kind: "decl", args: [data(enumOf(["pause-and-scrub"]))], once: true },
        failure: { kind: "decl", args: [data({ message: "string", alone: "boolean" })], once: true },
        knob: {
          kind: "decl",
          args: [name("knob"), data({ min: "number", max: "number", value: "number", "size?": enumOf(["normal", "large"]) })],
        },
        drive: { kind: "decl", args: [ref("knob"), data("string[]")] },
        feed: { kind: "decl", args: [data("string"), data("string")] },
        pane: {
          kind: "decl",
          args: [name("pane"), data({ side: enumOf(SIDES), arrange: enumOf(ARRANGE), show: "string[]" })],
        },
      },
      check(record, ctx) {
        const knobs = record.knob ?? {};
        const panes = record.pane ?? {};
        const progs = new Map(record.program.map((p) => [p.name, p]));
        const progNames = [...progs.keys()];

        // A "prog.member" text -> its program, package and member, or null after reporting.
        const programOf = (text) => {
          const [pn, m] = split(text);
          const prog = progs.get(pn);
          if (!prog) {
            ctx.error("X001", `"${text}": no program named "${pn}"`, {
              tip: `declare it with .program("${pn}", "<package>") first`,
              suggest: progNames,
            });
            return null;
          }
          return { prog, pkg: PACKAGES[prog.package], m };
        };

        // Does a program's package (or the client) have this member as a view, knob, output or generated view?
        const memberKind = (r) => {
          const { prog, pkg, m } = r;
          if (GENERATED.includes(m)) return m === "reset" && !prog.editable ? "not-editable" : "generated";
          if (pkg.views.includes(m)) return "view";
          if (m in pkg.knobs) return "knob";
          if (m in pkg.outputs) return "output";
          if (m in pkg.inputs) return "input";
          return null;
        };
        const declaredMembers = (pkg) =>
          [...pkg.views, ...Object.keys(pkg.knobs), ...Object.keys(pkg.outputs), ...GENERATED];

        // Wires
        const fed = new Set();
        for (const [from, to] of record.feed ?? []) {
          const a = programOf(from);
          const b = programOf(to);
          if (!a || !b) continue;
          const out = a.pkg.outputs[a.m];
          const inp = b.pkg.inputs[b.m];
          if (out === undefined) {
            ctx.error("X003", `"${from}" is not an output, so it cannot start a wire`, {
              tip: `outputs of ${a.prog.package}: ${Object.keys(a.pkg.outputs).join(", ") || "none"}`,
            });
            continue;
          }
          if (inp === undefined) {
            ctx.error("X003", `"${to}" is not an input; a wire ends at an input, not an output or a view`, {
              tip: `inputs of ${b.prog.package}: ${Object.keys(b.pkg.inputs).join(", ") || "none"}`,
            });
            continue;
          }
          if (out !== inp) {
            const art = (kind) => (kind === "event" ? "an" : "a");
            ctx.error("X003", `"${from}" is ${art(out)} ${out} output and "${to}" ${art(inp)} ${inp} input; they cannot be wired`, {
              tip: "an event output feeds an event input; a value output feeds a value input",
            });
            continue;
          }
          if (fed.has(to)) {
            ctx.error("X004", `"${to}" is fed by two wires; an input takes one`, {
              tip: "remove one .feed, or give the second source its own input",
            });
          }
          fed.add(to);
        }

        // Page knobs: each is shown somewhere, is a sane range, and drives only program knobs inside the package range.
        const driven = new Set();
        for (const [kn, k] of Object.entries(knobs)) {
          if (!(k.min < k.max)) {
            ctx.error("X011", `knob "${kn}": min must be below max`, { tip: "write { min, max } with min < max" });
          }
          if (k.value < k.min || k.value > k.max) {
            ctx.error("X010", `knob "${kn}": value ${k.value} is outside ${k.min} to ${k.max}`, {
              tip: "set value inside min and max",
            });
          }
        }
        for (const [knobName, targets] of record.drive ?? []) {
          const k = knobs[knobName];
          for (const t of targets) {
            const r = programOf(t);
            if (!r) continue;
            const decl = r.pkg.knobs[r.m];
            if (!decl) {
              ctx.error("X002", `"${t}" is not a knob of package ${r.prog.package}`, {
                tip: `knobs of ${r.prog.package}: ${Object.keys(r.pkg.knobs).join(", ") || "none"}`,
              });
              continue;
            }
            if (k.min < decl.min || k.max > decl.max) {
              ctx.error("X006", `knob "${knobName}" (${k.min} to ${k.max}) reaches past "${t}" (${decl.min} to ${decl.max})`, {
                tip: `narrow the knob's range to ${decl.min} to ${decl.max}`,
              });
            }
            if (driven.has(t)) {
              ctx.error("X009", `"${t}" is driven by two page knobs`, { tip: "one page knob per program knob" });
            }
            driven.add(t);
          }
        }

        // Panes: sides, members placed, and page-level items.
        const sides = new Set();
        const placed = new Set();
        const shownKnobs = new Set();
        for (const [pn, p] of Object.entries(panes)) {
          if (p.show.length === 0) {
            ctx.error("X013", `pane "${pn}" shows nothing`, { tip: "list at least one view in show" });
          }
          if (sides.has(p.side)) {
            ctx.error("X007", `side "${p.side}" is used by two panes`, { tip: "each side holds one pane" });
          }
          sides.add(p.side);
          for (const s of p.show) {
            if (placed.has(s)) {
              ctx.error("X005", `"${s}" is placed twice`, { tip: "show each view or control once" });
            }
            placed.add(s);
            if (!s.includes(".")) {
              // A bare name: a page knob, or the transport.
              if (s === "transport") {
                if (!record.transport) ctx.error("X002", `"transport" is shown but the client has none`, { tip: `write .transport("pause-and-scrub")` });
              } else if (knobs[s]) {
                shownKnobs.add(s);
              } else {
                ctx.error("X002", `"${s}" is neither a page knob nor "transport"`, {
                  tip: `declare .knob("${s}", {...}) or write "<program>.<member>"`,
                  suggest: [...Object.keys(knobs), "transport"],
                });
              }
              continue;
            }
            const r = programOf(s);
            if (!r) continue;
            const kind = memberKind(r);
            if (kind === null) {
              ctx.error("X002", `"${s}": ${r.m || "(nothing)"} is not a member of package ${r.prog.package}`, {
                tip: `${r.prog.package} offers: ${declaredMembers(r.pkg).join(", ")}`,
                suggest: declaredMembers(r.pkg),
              });
            } else if (kind === "not-editable") {
              ctx.error("X008", `"${s}": a program that is not editable has no reset`, {
                tip: "set .editable(true) on the program, or drop the reset",
              });
            } else if (kind === "output" && r.pkg.outputs[r.m] === "event") {
              ctx.error("X012", `"${s}" is an event output; it has no latest value to read`, {
                tip: "show a value output, or a view that draws the events",
              });
            }
          }
        }
        if (sides.has("fill") && sides.size > 1) {
          ctx.error("X007", `a "fill" pane takes the whole page; no other pane may be placed`, {
            tip: "drop the other panes, or use a side",
          });
        }
        for (const kn of Object.keys(knobs)) {
          if (!shownKnobs.has(kn)) {
            ctx.error("X014", `page knob "${kn}" is never shown`, { tip: `list "${kn}" in a pane's show` });
          }
        }
      },
    },

    use: {
      parent: "client",
      opens: [name("package")],
      check(record, ctx) {
        if (!(record.package in PACKAGES)) {
          ctx.error("X001", `no package named "${record.package}"`, {
            tip: `packages this kit knows: ${Object.keys(PACKAGES).join(", ")}`,
            suggest: Object.keys(PACKAGES),
          });
        }
      },
    },

    program: {
      parent: "client",
      opens: [name(), ref("package", { as: "package" })],
      slots: {
        text: { kind: "decl", args: [data("string")], once: true, required: true },
        editable: { kind: "decl", args: [data("boolean")], once: true, required: true },
      },
    },
  },
});
