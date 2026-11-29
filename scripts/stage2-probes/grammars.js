// Shared by today.js (leaf hovFva, project/2026-11-29-programs-and-handles-as-values-draft.md). Not kept code.
// `voice` stands for any package another language holds a Program of; `host` for a language that would hold one.
import { defineDialect, defineGrammar, exact, name, ref, data, oneOf, listOf } from "../../kit/define/index.js";

const leafKeys = { numberType: "f64", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, text: () => "" };

export const voiceDialect = defineDialect({ ...leafKeys, name: "voice", state: { level: "f64" },
  objects: { In: { label: "the inputs (inp)", members: {} } }, globals: { inp: "In" }, inputs: { object: "In", name: "inp" },
  ports: { out: { level: { seam: "f64", from: "level", note: "the level" } }, in: { gain: { seam: "f64", default: 1, note: "a gain" } } } });
export const voice = defineGrammar(voiceDialect, { root: "voice", constructs: { voice: { opens: [name()], slots: {
  tone: { kind: "decl", args: [data("number", { min: 0 })] },
} } } });

export const hostDialect = defineDialect({ name: "host" });

/** What each check was handed, for case 3. @type {Record<string, unknown>} */
export const SEEN = {};

const handleData = { part: ref("part"), side: "string", name: "string" };

export const host = defineGrammar(hostDialect, { root: "host", constructs: { host: {
  opens: [name()],
  slots: {
    part: { kind: "decl", args: [data("string")] },
    partObj: { kind: "decl", args: [data({ "name?": "string" })] },
    named: { kind: "decl", args: [name("part"), data("string")] },
    wire: { kind: "decl", args: [data("string"), data("string")],
      check(/** @type {any} */ call, /** @type {any} */ ctx) { SEEN.slot = { call: Object.keys(call), ctx: Object.keys(ctx), program: Object.keys(ctx.program ?? {}) }; } },
    link: { kind: "decl", args: [data(handleData), data(handleData)] },
    tree: { kind: "decl", args: [data({ items: listOf(oneOf("string", { items: listOf("string") })) })], once: true },
    // a table and its columns: a language with no Programs in it
    table: { kind: "decl", args: [name("table"), data({ columns: "string[]" })] },
    sort: { kind: "decl", args: [data({ table: ref("table"), column: "string" })] },
    sortChecked: { kind: "decl", args: [data({ table: ref("table"), column: "string" })] },
  },
  check(/** @type {any} */ record, /** @type {any} */ ctx) {
    SEEN.root = { record: Object.keys(record), ctx: Object.keys(ctx) };
    for (const [i, s] of (record.sortChecked ?? []).entries()) {
      const columns = record.table?.[s.table]?.columns ?? [];
      if (!columns.includes(s.column)) ctx.error("G001", `table '${s.table}' has no column '${s.column}'`, { at: { slot: "sortChecked", index: i }, tip: `its columns: ${columns.join(", ")}` });
    }
  },
} } });

/** A hand-written call form whose first argument may be an options object: the ambiguity of case 7a. @param {...any} args */
export const box = (...args) => {
  const first = args[0];
  const options = first !== null && typeof first === "object" && !Array.isArray(first) ? args.shift() : {};
  return { ...options, items: args };
};
