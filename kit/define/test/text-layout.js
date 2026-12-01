// A text workbench for the CPU tier's string stage A (project/2026-12-01-strings-design-draft.md): a Dialect declared in
// the test, never DMG's or fields' vocabulary (the AGENTS.md ruling "Serve more than the founding examples"), with the
// slots a word layout and a scanner need: a word's code units, a word's width from an advance table, a string built
// from codes, and one Bench slot that must refuse text. `numberType` makes the f32 variant. A fixture, not a test file.
import { defineDialect, defineGrammar, lambda, exact, list, name } from "../index.js";

/**
 * @param {{ numberType?: "f64" | "f32", library?: Record<string, any> }} [o]
 */
export function textDialect(o = {}) {
  const n = o.numberType ?? "f64";
  return defineDialect({
    name: "textLayout", numberType: n, text: () => "",
    spaces: { page: { pure: true } },
    targets: { js: { accepts: "*", compare: exact() } },
    library: o.library ?? {},
    slots: {
      scan: { params: ["str"], returns: list(n, 256), space: "page", tier: "cpu" },
      width: { params: ["str", list(n, 128)], returns: n, space: "page", tier: "cpu" },
      label: { params: [list(n, 256)], returns: "str", space: "page", tier: "cpu" },
      peek: { params: ["str"], returns: n, space: "page" },
    },
  });
}

/**
 * Lowers one Program: lambdas by slot (source text) and helper units by name (arrow source text).
 * @param {{ scan?: string, width?: string, label?: string, peek?: string, fns?: Record<string, string>, numberType?: "f64" | "f32", library?: Record<string, any> }} p
 */
export function lowerText(p) {
  const g = defineGrammar(textDialect({ numberType: p.numberType, library: p.library }), {
    root: "doc",
    constructs: { doc: { opens: [name()], slots: {
      fn: { kind: "unit", unit: "fn" },
      scan: { kind: "decl", args: [lambda("scan")], once: true },
      width: { kind: "decl", args: [lambda("width")], once: true },
      label: { kind: "decl", args: [lambda("label")], once: true },
      peek: { kind: "decl", args: [lambda("peek")], once: true },
    } } },
  });
  const record = { name: "p", ...Object.fromEntries(["scan", "width", "label", "peek"].filter((k) => k in p).map((k) => [k, /** @type {any} */ (p)[k]])), units: Object.entries(p.fns ?? {}).map(([n, src]) => ({ name: n, kind: "fn", src })) };
  return g.lower(record);
}

/** The errors of a lowering, as `CODE message`. @param {any} low @returns {string[]} */
export const errorsOf = (low) => low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error").map((/** @type {any} */ d) => `${d.code} ${d.message}`);

/** The kernel of the lowering's first lambda, and every helper kernel by name. @param {any} low */
export function kernelsOf(low) {
  const kernel = /** @type {import("../../ir/ir.js").Kernel} */ (low.lambdas[0].result.kernel);
  const helpers = Object.fromEntries(low.helpers.filter((/** @type {any} */ h) => h.kind === "fn" && h.result.kernel).map((/** @type {any} */ h) => [h.name, h.result.kernel]));
  return { kernel, helpers };
}
