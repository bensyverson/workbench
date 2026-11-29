import { defineGrammar, name, ref, data, listOf, oneOf, opt, program, handle } from "kit/define";
import { screenDialect } from "./lang.dialect.js";

// How much of the room a thing takes beside its neighbours. Left out, it counts as 1.
const share = data("number", { above: 0 });
const ARRANGEMENTS = ["row", "column", "tabs"];

const isEvent = (port) => port.seam.startsWith("Event<");

// An event output cannot feed a knob; events and values do not mix on an input either.
const checkWire = ([from, to], index, ctx) => {
  const source = ctx.programs[from.part]?.out?.[from.name];
  const target = ctx.programs[to.part]?.[to.side]?.[to.name];
  if (!source || !target) return;   // the kit has already refused the handle
  const place = { at: { slot: "wire", index }, arg: 1 };
  const fromText = `${from.part}.out.${from.name}`;
  const toText = `${to.part}.${to.side}.${to.name}`;
  const eventInputs = Object.entries(ctx.programs[to.part].in)
    .filter(([, port]) => isEvent(port))
    .map(([n]) => `${to.part}.in.${n}`);
  const valueOutputs = Object.entries(ctx.programs[from.part].out)
    .filter(([, port]) => !isEvent(port))
    .map(([n]) => `${from.part}.out.${n}`);
  if (to.side === "param" && isEvent(source)) {
    ctx.error("R001", `'${fromText}' sends events, and '${toText}' is a knob, which takes a value.`, {
      ...place,
      tip: `write a value output on the left (${valueOutputs.join(", ") || "this part has none"}), `
        + `or an event input on the right (${eventInputs.join(", ") || "that part has none"})`,
    });
  } else if (to.side === "in" && isEvent(source) !== isEvent(target)) {
    const kind = (port) => (isEvent(port) ? "events" : "a value");
    ctx.error("R002", `'${fromText}' gives ${kind(source)}, and '${toText}' takes ${kind(target)}.`, {
      ...place,
      tip: "connect an event output to an event input, and a value output to a value input or a knob",
    });
  }
};

// One walk over the screen: no empty arrangement, nothing placed twice.
const checkCell = (node, path, seen, ctx) => {
  if (node === null || typeof node !== "object") return;
  const place = { at: { slot: "layout" }, arg: path };
  const arrangement = ARRANGEMENTS.find((k) => k in node);
  if (arrangement) {
    const things = node[arrangement];
    if (!Array.isArray(things)) return;
    if (things.length === 0) {
      ctx.error("R003", `this ${arrangement}() holds nothing.`, {
        ...place,
        tip: `put at least one thing in it, such as show(<part>.view.<view>) or text(<part>), or remove the ${arrangement}()`,
      });
    }
    things.forEach((thing, i) => checkCell(thing, [...path, arrangement, i], seen, ctx));
    return;
  }
  let written;
  if (node.show) written = `show(${node.show.part}.view.${node.show.name})`;
  else if (node.text) written = `text(${node.text})`;
  else if (node.problems) written = `problems(${node.problems})`;
  else return;
  if (seen.has(written)) {
    ctx.error("R004", `${written} is placed twice.`, {
      ...place,
      tip: "keep one of the two; to have it share a place with other things, move it into a tabs()",
    });
  }
  seen.add(written);
};

export const screen = defineGrammar(screenDialect, {
  root: "screen",
  shapes: {
    cell: oneOf("row", "column", "tabs", "show", "text", "problems"),
    row: data({ row: listOf("cell"), "share?": share }, { call: ["...row"] }),
    column: data({ column: listOf("cell"), "share?": share }, { call: ["...column"] }),
    tabs: data({ tabs: listOf("cell"), "share?": share }, { call: ["...tabs"] }),
    show: data({ show: handle("view", { of: "part" }), "share?": share }, { call: ["show"] }),
    text: data({ text: ref("part"), "share?": share }, { call: ["text"] }),
    problems: data({ problems: ref("part"), "share?": share }, { call: ["problems"] }),
  },
  constructs: {
    screen: {
      opens: [name()],
      slots: {
        part: { kind: "decl", args: [program("part")], required: true },
        wire: {
          kind: "decl",
          args: [
            handle("out", { of: "part" }),
            handle(["in", "param"], { of: "part" }),
            opt(data({ "delay?": "boolean" })),
          ],
        },
        layout: { kind: "decl", args: [data("cell")], once: true, required: true },
      },
      check(record, ctx) {
        (record.wire ?? []).forEach((call, index) => checkWire(call, index, ctx));
        checkCell(record.layout, [0], new Set(), ctx);
      },
    },
  },
});

export const { row, column, tabs, show, text, problems } = screen.shapes;
