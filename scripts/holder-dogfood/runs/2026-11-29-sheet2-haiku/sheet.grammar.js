import { defineGrammar, name, ref, data, listOf, oneOf, program } from "kit/define";
import { sheetDialect } from "./sheet.dialect.js";

export const sheet = defineGrammar(sheetDialect, {
  root: "sheet",
  shapes: {
    // A box holds text, or across boxes, or down boxes: one key each, so a box cannot hold both.
    box: oneOf("textBox", "acrossBox", "downBox"),
    textBox: {
      text: "string",
      face: ref("faces"),                                        // a face the sheet holds, by its value
      size: data("number", { above: 0 }),                        // points
      weight: data("number", { min: 100, max: 900, whole: true }),
      "margin?": data("number", { min: 0 }),                     // millimetres
    },
    acrossBox: { across: listOf("box"), "margin?": data("number", { min: 0 }) },
    downBox: { down: listOf("box"), "margin?": data("number", { min: 0 }) },
  },
  constructs: {
    sheet: {
      opens: [name()],
      slots: {
        face: { kind: "decl", args: [program("faces", { dialect: "face" })] },
        paper: { kind: "decl", args: [data({ width: data("number", { above: 0 }) })], once: true, required: true },   // millimetres; the task gives no sheet size, so I chose one
        page: { kind: "decl", args: [data("box")], once: true, required: true },
      },
      check(record, ctx) {
        for (const node of ctx.nodes("page")) {
          if (node.shape !== "textBox") continue;
          const weights = ctx.programs[node.value.face].out.weights.value;
          if (!weights.includes(node.value.weight)) {
            ctx.error("T001", `weight ${node.value.weight} is not a weight of the face '${node.value.face}'`, {
              at: node.at,
              tip: `write one of ${weights.join(", ")}, or give that face a .cut for ${node.value.weight}`,
            });
          }
        }
      },
    },
  },
});
