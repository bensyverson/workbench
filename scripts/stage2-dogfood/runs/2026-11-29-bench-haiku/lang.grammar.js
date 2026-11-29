import { defineGrammar, name, program, handle, data, listOf, oneOf, enumOf, opt } from "kit/define";
import { screenDialect } from "./lang.dialect.js";

// Walks an arrangement. Collects each view placed ("<part>.<view>") and notes an arrangement that holds nothing.
function survey(node, found) {
  if (typeof node === "string") return;                       // "text" or "problems"
  if (node.side === "view") {                                 // a handle's record form
    found.views.push(`${node.part}.${node.name}`);
    return;
  }
  const kind = ["column", "row", "tabs"].find((k) => k in node);
  if (node[kind].length === 0) found.empty = true;
  for (const cell of node[kind]) survey(cell.of, found);
}

export const screen = defineGrammar(screenDialect, {
  root: "screen",
  shapes: {
    cell: { share: data("number", { above: 0 }), of: "thing" },
    thing: oneOf(handle("view", { of: "part" }), enumOf(["text", "problems"]), "arrangement"),
    arrangement: oneOf(
      { column: listOf("cell") },                             // one above another
      { row: listOf("cell") },                                // side by side
      { tabs: listOf("cell") },                               // one place, one shown at a time
    ),
  },
  constructs: {
    screen: {
      opens: [name()],
      slots: {
        hold: { kind: "decl", args: [program("part")] },
        connect: {
          kind: "decl",
          args: [handle("out", { of: "part" }), handle(["in", "param"], { of: "part" }), opt(data({ "delay?": "boolean" }))],
          check(call, ctx) {
            const from = call.args[0];
            const to = call.args[1];
            const out = ctx.programs[from.part]?.out[from.name];
            if (to.side === "param" && out?.seam?.startsWith("Event")) {
              ctx.error("X001", `${from.part}.out.${from.name} is an event, and a knob takes a value`, {
                arg: 1,
                tip: `connect the event to an input instead: write ${to.part}.in.<input>, or pick a value output`,
              });
            }
          },
        },
        arrange: {
          kind: "decl",
          args: [data("arrangement")],
          once: true,
          required: true,
          check(call, ctx) {
            const found = { views: [], empty: false };
            survey(call.args[0], found);
            if (found.empty) {
              ctx.error("X003", "an arrangement holds nothing", {
                arg: 0,
                tip: "put at least one thing in each column, row or tabs, or remove it",
              });
            }
            const twice = found.views.find((v, i) => found.views.indexOf(v) !== i);
            if (twice !== undefined) {
              ctx.error("X004", `the view ${twice} is placed twice`, {
                arg: 0,
                tip: "place each view once: keep it in one place in the arrangement",
              });
            }
          },
        },
      },
    },
  },
});
