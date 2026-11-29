import { defineGrammar, name, data, ref, program, handle, listOf } from "kit/define";
import { sheetDialect } from "./lang.dialect.js";

// Checks one box and everything inside it. `where` is the box's place in .page(…).
function checkBox(box, where, ctx) {
  const holds = ["text", "show", "across", "down"].filter((key) => box[key] !== undefined);
  const boxes = box.across ?? box.down;

  if (box.text !== undefined && boxes !== undefined) {
    ctx.error("E001", `the box at ${where} holds both text and boxes.`, {
      tip: "keep one: move the text into a box of its own inside across: [...] or down: [...], with its face and points",
    });
  } else if (holds.length > 1) {
    ctx.error("E002", `the box at ${where} has ${holds.join(" and ")}.`, {
      tip: "give a box only one of text, show, across or down; put the others in boxes of their own",
    });
  }

  if (boxes !== undefined && boxes.length === 0) {
    ctx.error("E003", `the box of boxes at ${where} holds nothing.`, {
      tip: "write at least one box in the list, such as { width: 80, height: 20 }, or remove across/down to leave the box blank",
    });
  }

  if (box.text !== undefined) {
    if (box.face === undefined || box.points === undefined) {
      ctx.error("E004", `the text box at ${where} needs both a face and a size.`, {
        tip: "write face: <a face you gave to .face()> and points: <size> beside text",
      });
    } else {
      checkSize(box, where, ctx);
    }
  } else if (box.face !== undefined || box.points !== undefined) {
    ctx.error("E005", `the box at ${where} has face or points but no text.`, {
      tip: "add text: \"...\", or remove face and points (a view is written show: <face>.view.<view> alone)",
    });
  }

  for (const key of ["across", "down"]) {
    (box[key] ?? []).forEach((inner, i) => checkBox(inner, `${where}.${key}[${i}]`, ctx));
  }
}

// Holds a text box's points to the sizes its face's Program declares.
function checkSize(box, where, ctx) {
  const held = ctx.programs[box.face];
  if (held === undefined || held.dialect !== "face") return;   // the kit or the root check reports it
  const sizes = held.record.sizes;                             // guess: [smallest, largest]
  if (sizes === undefined) {
    ctx.error("E006", `the text at ${where} is set in '${box.face}', which declares no sizes.`, {
      tip: `add .sizes(<smallest>, <largest>) to the face("${box.face}") Program`,
    });
    return;
  }
  const [smallest, largest] = sizes;
  if (box.points < smallest || box.points > largest) {
    ctx.error("E007", `the text at ${where} is ${box.points} pt, but face '${box.face}' is made for ${smallest} to ${largest} pt.`, {
      tip: `write points: a number from ${smallest} to ${largest}, or widen .sizes(…) on the face("${box.face}") Program`,
    });
  }
}

export const sheet = defineGrammar(sheetDialect, {
  root: "sheet",
  shapes: {
    box: {
      width: data("number", { above: 0 }),       // mm
      height: data("number", { above: 0 }),      // mm
      "margin?": data("number", { min: 0 }),     // mm, outside the box, all four sides
      "text?": "string",
      "face?": ref("face"),                      // the face the text is set in
      "points?": data("number", { above: 0 }),   // pt
      "show?": handle("view", { of: "face" }),   // a face's view, in place of text
      "across?": listOf("box"),                  // left to right
      "down?": listOf("box"),                    // top to bottom
    },
  },
  constructs: {
    sheet: {
      opens: [name()],
      slots: {
        face: { kind: "decl", args: [program("face")], required: true },
        page: {
          kind: "decl", args: [data("box")], once: true, required: true,
          check(call, ctx) { checkBox(call.args[0], "page", ctx); },
        },
      },
      check(record, ctx) {
        for (const [part, entry] of Object.entries(record.face ?? {})) {
          if (entry.dialect !== "face") {
            ctx.error("E008", `'${part}' is a ${entry.dialect} Program, not a typeface.`, {
              at: { slot: "face", name: part },
              tip: `give .face() a Program that starts face("<name>"), from import { face } from "face"`,
            });
          }
        }
      },
    },
  },
});
