import { defineDialect, list, struct, vector } from "kit/define";

// What is set with when no font is wired, so a Program alone still shows its text.
const STANDIN = { advance: new Array(95).fill(600), line: 1200, ascent: 900, fallback: 600, family: "monospace" };

export const setterDialect = defineDialect({
  name: "setter",
  numberType: "f64",
  types: { spot: vector(2, "f64") },
  objects: { Params: { label: "the params ($)", members: {} }, In: { label: "the inputs (inp)", members: {} } },
  globals: { $: "Params", inp: "In" },
  inputs: { object: "In", name: "inp" },
  params: { object: "Params", name: "$" },
  environment(program) {
    const kinds = { number: "f64", string: "str", boolean: "bool" };
    const members = {};
    for (const [n, p] of Object.entries(program.params ?? {})) members[n] = kinds[typeof p.value];
    return { objects: { Params: { members } } };
  },
  frames: {
    fu: { dims: 1, note: "font design units: thousandths of the type size" },
    desk: {
      dims: 2,
      note: "points on the proof sheet; origin at the sheet's top left, y down",
      extent: (record) => {
        const { measure, height, margin } = record.params;
        return { min: [0, 0], max: [measure.max + 2 * margin.max, height.max + 2 * margin.max] };
      },
    },
  },
  ports: {
    in: {
      metrics: {
        seam: "{ advance: list<f64@fu, 95>, line: f64@fu, ascent: f64@fu, fallback: f64@fu, family: str }",
        default: STANDIN,
        note: "the font's metrics table: advance[i] is the width of character code 32 + i; fallback for other characters; line is baseline to baseline; ascent is line top to baseline; family is a CSS font-family",
      },
      write: { seam: "Event<{ value: str }>", note: "replaces the text being set" },
    },
    out: {
      pages: { seam: "f64", from: "pages", note: "how many pages the text takes" },
      lines: { seam: "f64", from: "lines", note: "how many lines the text takes" },
    },
  },
  state: {
    source: "str",
    text: "str",
    key: "str",
    family: "str",
    leadPt: "f64",
    ascentPt: "f64",
    words: list(struct({ page: "f64", x: "f64", y: "f64", w: "f64", t: "str" })),
    pages: "f64",
    lines: "f64",
    perPage: "f64",
    broken: "f64",
    loosest: "f64",
    ragged: "f64",
  },
  text(s) {
    const rows = new Map();
    for (const w of s.words) {
      const at = `p${w.page + 1} y${Math.round(w.y)}`;
      rows.set(at, rows.has(at) ? `${rows.get(at)} ${w.t}` : w.t);
    }
    return `${s.pages} pages, ${s.lines} lines, ${s.broken} broken words, loosest justified space x${s.loosest.toFixed(2)}, raggedness ${Math.round(s.ragged)} pt\n` +
      [...rows].slice(0, 40).map(([at, t]) => `${at}: ${t}`).join("\n");
  },
});
