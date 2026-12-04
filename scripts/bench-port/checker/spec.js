// The checker's data: the tasks, the harness's own codes and the report's sections.
export const TASKS = /** @type {const} */ (["lens", "scene", "synth", "grotesk"]);

/** @typedef {typeof TASKS[number]} Task */

/**
 * @typedef {object} EntrySpec
 * @property {number} n  inputs run
 * @property {number} [interp]  of those, how many also run in the interpreter
 * @property {(r: import("./random.js").Random, i: number) => any[]} cases
 * @property {(...args: any[]) => unknown} oracle
 * @property {{ label?: string, cases?: () => any[][], original?: ((...args: any[]) => unknown) | null, fresh?: boolean }} [timing]
 *   what is timed: inputs of its own (`label` says what they are; by default the first of `cases`), the function to
 *   time against (by default `oracle`; null when the original has none), and `fresh` when it changes its arguments
 * @property {{ label: string, args: () => any[] }} [limit]  one input of the size the original is really run on
 */
/** @typedef {Record<string, EntrySpec>} TaskSpec */
/** @typedef {{ group: "first" | "further", from: string, params: Array<[string, unknown]>, returns: unknown, note: string }} Signature */
/** An entry the kit's types cannot say: `open` says why, `note` gives the original's shape, and a leg proposes one. */
/** @typedef {{ group: "first" | "further", from: string, open: string, note: string }} OpenSignature */

/** The harness's codes: what is wrong with a leg's folder before and beside the kit's own diagnostics. */
export const CODES = Object.freeze({
  BP100: "no bench/ folder, or no .js file in it",
  BP101: "a file does not parse as a module",
  BP102: "an import that is not a relative import of another file in bench/ (Bench only: no other code can be called)",
  BP103: "a top-level statement other than an import, a const, or a function declaration",
  BP104: "a name declared twice (every file's top-level names share one namespace here)",
  BP105: "an import other than `{ <name> }` of a name the named file declares",
  BP106: "a name read from another file without importing it",
  BP120: "proposals.js does not load, or a proposal is malformed",
  BP180: "REPORT.md is missing, lacks a section or has no difficulty score",
});

/** REPORT.md's sections, in order: a heading line holds the words shown. */
export const REPORT_SECTIONS = Object.freeze(["Difficulty", "What I built", "What I guessed", "misled", "could not be expressed", "What I bent", "Checker runs"]);

/** The largest relative difference from the original a result may have (absolute below 1 in size). */
export const TOLERANCE = 1e-9;
/** A failing difference below this is called near, in the report: probably another algorithm or order of arithmetic. */
export const NEAR = 1e-4;
/** How many traps or thrown errors end an entry's run. */
export const GIVE_UP = 3;
