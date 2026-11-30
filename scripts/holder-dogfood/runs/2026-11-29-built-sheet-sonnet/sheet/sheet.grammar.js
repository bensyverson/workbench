import { defineGrammar, name, data, ref, listOf, program } from "kit/define";
import { sheetDialect } from "./sheet.dialect.js";

const checkBoxes = (record, ctx) => {
  for (const node of ctx.nodes("box")) {
    const b = node.value;
    const refuse = (code, message, tip) => ctx.error(code, message, { at: node.at, tip });
    const holds = ["text", "across", "down"].filter((k) => k in b);
    if (holds.includes("text") && holds.length > 1)
      refuse("T001", "a box holds either text or boxes, not both", "keep text here, or move it into a box of its own inside across: [ … ] or down: [ … ]");
    else if (holds.length === 2)
      refuse("T002", "a box lays its boxes across or down, not both", "keep one, and put the other list in a box inside it: down: [ { across: [ … ] }, … ]");
    else if (holds.length === 0)
      refuse("T003", "this box holds nothing", "give it text, face, size and weight, or across: [ … ] or down: [ … ]");
    if ("margin" in b && b.margin < 0)
      refuse("T004", `a margin is zero or more millimeters, not ${b.margin}`, "write margin: 0, or a positive number of millimeters");
    const missing = ["face", "size", "weight"].filter((k) => !(k in b));
    if ("text" in b && missing.length)
      refuse("T005", `a text box needs ${missing.join(", ")}`, "write { text: \"…\", face: <a face of .face(…)>, size: <points>, weight: <weight> }");
    if (!("text" in b) && missing.length < 3)
      refuse("T006", "face, size and weight go on a box that holds text", "write them on each text box inside this one");
    if ("face" in b && "weight" in b && b.face in ctx.programs) {   // an unheld face is already B003
      const weights = ctx.programs[b.face].out.weights.value;
      if (!weights.includes(b.weight))
        refuse("T007", `face '${b.face}' has no weight ${b.weight}`,
          weights.length ? `write weight: ${weights.join(" or ")}, or add .cut({ weight: ${b.weight}, slant: false }) to '${b.face}'`
            : `add .cut({ weight: ${b.weight}, slant: false }) to '${b.face}'`);
    }
  }
};

// sheet("<name>").width(<mm>).face(<face Program>)….box({ … })
export const sheet = defineGrammar(sheetDialect, {
  root: "sheet",
  shapes: {
    box: {
      "margin?": "number",
      "text?": "string",
      "face?": ref("face"),
      "size?": data("number", { above: 0 }),
      "weight?": "number",
      "across?": listOf("box", { min: 1 }),
      "down?": listOf("box", { min: 1 }),
    },
  },
  constructs: { sheet: {
    opens: [name()],
    slots: {
      width: { kind: "decl", args: [data("number", { above: 0 })], once: true, required: true },
      face: { kind: "decl", args: [program("face", { dialect: "face" })], required: true },
      box: { kind: "decl", args: [data("box")], once: true, required: true },
    },
    check: checkBoxes,
  } },
});
