import { defineGrammar, name, data, ref, listOf } from "kit/define";
import { pageDialect } from "./lang.dialect.js";

// What a box may hold: exactly one of these keys.
const CONTENTS = ["flow", "continues", "across", "down"];

// Boxes in reading order (a box, then what it holds, first to last), each with its place.
function boxes(box, path, found) {
  if (box === null || typeof box !== "object") return found;
  found.push({ box, path });
  for (const key of ["across", "down"]) {
    if (Array.isArray(box[key])) box[key].forEach((child, i) => boxes(child, `${path}.${key}[${i}]`, found));
  }
  return found;
}

function checkPage(record, ctx) {
  const declared = Object.keys(record.flow ?? {});
  const at = { slot: "layout" };
  const started = {};          // flow name -> path of the box that says flow: for it
  const continuedEarly = {};   // flow names already reported by G006
  let unknownName = false;

  if (record.layout === undefined) return;   // B005 says it

  for (const { box, path } of boxes(record.layout, "layout", [])) {
    const has = CONTENTS.filter((key) => box[key] !== undefined);
    const text = has.filter((key) => key === "flow" || key === "continues");
    const inner = has.filter((key) => key === "across" || key === "down");

    if (text.length > 0 && inner.length > 0) {
      ctx.error("G001", `the box at ${path} holds both a flow (${text[0]}) and other boxes (${inner[0]}).`,
        { at, tip: `keep ${inner[0]}: [...] and move ${text[0]}: "${box[text[0]]}" into a box of its own inside that list, or remove ${inner[0]}` });
    } else if (has.length === 0) {
      ctx.error("G002", `the box at ${path} holds nothing.`,
        { at, tip: `add flow: "<flow name>", or across: [<boxes>], or down: [<boxes>]` });
    } else if (has.length > 1) {
      ctx.error("G003", `the box at ${path} has ${has.join(" and ")}; a box takes one of them.`,
        { at, tip: text.length > 1 ? `keep flow: where the text starts, continues: where it carries on, not both` : `keep across: (side by side) or down: (stacked); put the other in a box inside it` });
    }

    for (const key of inner) {
      if (Array.isArray(box[key]) && box[key].length === 0) {
        ctx.error("G004", `the box at ${path} has an empty ${key}: list.`,
          { at, tip: `write at least one box in it, such as ${key}: [{ share: 1, flow: "<flow name>" }]` });
      }
    }

    for (const key of text) {
      const flow = box[key];
      if (!declared.includes(flow)) { unknownName = true; continue; }   // B003 says it
      if (key === "flow") {
        if (started[flow] !== undefined) {
          ctx.error("G005", `flow '${flow}' is held by two boxes, ${started[flow]} and ${path}.`,
            { at, tip: `if the second box carries the same text on, write continues: "${flow}" there; otherwise declare another flow with .flow("<name>") and hold that` });
        } else {
          started[flow] = path;
        }
      } else if (started[flow] === undefined) {
        continuedEarly[flow] = true;
        ctx.error("G006", `the box at ${path} continues flow '${flow}', which no earlier box holds.`,
          { at, tip: `write flow: "${flow}" in the first box of that text, and continues: "${flow}" only in later ones` });
      }
    }
  }

  // A misspelt name would also leave a flow unheld: report the spelling alone.
  if (unknownName) return;
  for (const flow of declared) {
    if (started[flow] === undefined && !continuedEarly[flow]) {
      ctx.error("G007", `flow '${flow}' is held by no box.`,
        { at: { slot: "flow", name: flow }, tip: `add a box { share: 1, flow: "${flow}" } to .layout(...), or remove .flow("${flow}")` });
    }
  }
}

export const page = defineGrammar(pageDialect, {
  root: "page",
  shapes: {
    box: {
      share: data("number", { above: 0 }),
      "style?": ref("style"),
      "flow?": ref("flow"),
      "continues?": ref("flow"),
      "across?": listOf("box"),
      "down?": listOf("box"),
    },
  },
  constructs: {
    page: {
      opens: [name()],
      slots: {
        style: { kind: "decl", args: [name("style"), data({ margin: data("number", { above: 0 }), leading: data("number", { above: 0 }) })] },
        flow: { kind: "decl", args: [name("flow")] },
        layout: { kind: "decl", args: [data("box")], once: true, required: true },
      },
      check: checkPage,
    },
  },
});
