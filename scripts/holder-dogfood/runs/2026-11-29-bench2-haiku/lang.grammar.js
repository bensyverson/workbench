import { defineGrammar, name, program, handle, data, opt } from "kit/define";
import { screenDialect } from "./lang.dialect.js";

// .part(<Program>)                  a part the screen holds
// .wire(<out>, <in>, { delay })     one delivery; delay: true makes it one step late
// .wireEach(<family>, { delay })    every member of a `to` family, to the input it names,
//                                   except members that have their own .wire or .leave
// .leave(<out member>)              this member is sent nowhere, on purpose
export const screen = defineGrammar(screenDialect, {
  root: "screen",
  constructs: {
    screen: {
      opens: [name()],
      slots: {
        part: { kind: "decl", args: [program("part")] },
        wire: {
          kind: "decl",
          args: [handle("out", { of: "part" }), handle("in", { of: "part" }), opt(data({ "delay?": "boolean" }))],
        },
        wireEach: {
          kind: "decl",
          args: [handle("out", { of: "part", family: true }), opt(data({ "delay?": "boolean" }))],
        },
        leave: { kind: "decl", args: [handle("out", { of: "part" })] },
      },
      check(record, ctx) {
        // Record shapes (record.md): a decl slot with no name() is a list of its calls,
        // each call's arguments in order. A handle is { part, side, name, member? }.
        const wires = record.wire ?? [];
        const eaches = record.wireEach ?? [];
        const lefts = record.leave ?? [];
        // A handle as written: part.port or part.port.member
        const show = (h) => [h.part, h.name, h.member].filter((s) => s !== undefined).join(".");
        const wired = new Set(wires.filter(([from]) => from.member !== undefined).map(([from]) => show(from)));
        const left = new Set(lefts.map(([h]) => show(h)));
        const eachIndex = new Map(eaches.map(([h], i) => [show(h), i]));

        // X001 / X004: what .leave may name, and no member both wired and left
        lefts.forEach(([h], i) => {
          if (h.member === undefined)
            ctx.error("X004", `.leave(${show(h)}) names a port, not one thing it sends`, {
              at: { slot: "leave", index: i },
              tip: "name one member of the family, as .leave(<part>.out.<port>.<member>)",
            });
          if (wired.has(show(h)))
            ctx.error("X001", `${show(h)} is both wired and left`, {
              at: { slot: "leave", index: i },
              tip: `delete either the .leave(${show(h)}) or its .wire`,
            });
        });

        // Every delivery into an input, as the workbench will make it
        const targets = wires.map(([from, to], i) => ({
          key: show(to),
          at: { slot: "wire", index: i },
          what: `${show(from)} -> ${show(to)}`,
        }));

        // X002: every member of every `to` family of a held part is delivered or left
        for (const p of Object.keys(record.part ?? {})) {
          for (const n of Object.keys(ctx.programs[p].out)) {
            const port = ctx.programs[p].out[n];
            if (port.family !== "to") continue;
            for (const m of Object.keys(port.members)) {
              const h = { part: p, name: n, member: m };
              const dest = port.members[m].to;
              if (left.has(show(h)) || wired.has(show(h))) continue;
              if (eachIndex.has(`${p}.${n}`)) {
                targets.push({
                  key: show(dest),
                  at: { slot: "wireEach", index: eachIndex.get(`${p}.${n}`) },
                  what: `${show(h)} (by .wireEach)`,
                });
              } else {
                ctx.error("X002", `${show(h)} is sent by ${p}, and no line delivers it`, {
                  tip: `write .wire(${show(h)}, ${show(dest)}), or .leave(${show(h)}) if it should go nowhere`,
                });
              }
            }
          }
        }

        // X003: one input, one delivery
        const seen = new Map();
        for (const t of targets) {
          const first = seen.get(t.key);
          if (first)
            ctx.error("X003", `${t.key} is fed by two deliveries: ${first.what}, and ${t.what}`, {
              at: t.at,
              tip: `keep one; send the other to a different input, or leave its member with .leave`,
            });
          else seen.set(t.key, t);
        }
      },
    },
  },
});
