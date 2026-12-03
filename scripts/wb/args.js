// argv to what was asked for.

import { helpFor, TOPICS } from "../../kit/wb/topics.js";

import { WALL_GUARD_SECONDS, MAX_WALL_GUARD_SECONDS } from "../../kit/wb/limits.js";
import { PRIMER, RUN_HELP, CHECK_HELP, SHOW_HELP, PREVIEW_HELP, HELP_HELP } from "./help.js";

/**
 * `seconds`, `at` and `state` are as kit/wb's play takes them, and absent when not given. For preview, `view`, `state`
 * (a preview state's name), `size` and `png` are as kit/wb's preview takes them.
 * @typedef {{ verb: "run" | "check" | "show" | "preview", target: string, view?: string, size?: { width: number, height: number }, png?: string, seconds?: number, seed: number, wallGuard: number, json: boolean, state?: boolean | string | string[], taps: string[], inputs: string[], at?: string }} Request
 */
/** @typedef {{ help: string } | { bad: string, remedy: string, json: boolean } | { run: Request }} Asked */

const VERBS = Object.freeze({ run: RUN_HELP, check: CHECK_HELP, show: SHOW_HELP, preview: PREVIEW_HELP, help: HELP_HELP });

/** Each flag a verb takes beside --json and --wall-guard. */
const FLAGS = Object.freeze({
  run: ["--for", "--seed", "--state", "--tap", "--at", "--input"],
  check: ["--for", "--seed"],
  show: [],
  preview: ["--state", "--size", "--png"],
});

/** What a target is, by verb. */
const TARGET = Object.freeze({ run: "a glue file", check: "a glue file, a package folder or <package>/<example file>", show: "a glue file, a package folder or <package>/<example file>", preview: "a glue file, a package folder or <package>/<example file>" });

/** Each flag that takes a number: where it goes, which values it takes and what to say of another. */
const VALUES = Object.freeze({
  "--for": { key: "seconds", ok: (/** @type {number} */ n) => Number.isFinite(n) && n > 0, takes: "seconds above 0" },
  "--seed": { key: "seed", ok: (/** @type {number} */ n) => Number.isSafeInteger(n) && n >= 0, takes: "a whole number, 0 or more" },
  "--wall-guard": { key: "wallGuard", ok: (/** @type {number} */ n) => n > 0 && n <= MAX_WALL_GUARD_SECONDS, takes: `seconds above 0, at most ${MAX_WALL_GUARD_SECONDS}` },
});

/** The flags whose value is text that kit/wb judges, and what each takes. */
const TEXTS = Object.freeze({ "--tap": "<part>.out.<output>", "--at": "an instant, <T>", "--input": "'<T>:<part>.in.<input>=<json>', '<T>:<part>.param.<name>=<value>', '<T>:<part>.arg.<address>=<value>' or '<T>:page.out.<control>=<json>'" });

/** The flags of preview whose value is text. */
const PREVIEW_TEXTS = Object.freeze({ "--state": "a preview state's name, <name>", "--png": "a file, <file>.png", "--size": "<width>x<height> in whole pixels from 1 to 4000" });

/** `--size`'s two whole numbers, or null. @param {string} text */
function sizeOf(text) {
  const [, width, height] = /^(\d+)x(\d+)$/.exec(text) ?? [];
  const sides = [Number(width), Number(height)];
  return sides.every((n) => n >= 1 && n <= 4000) ? { width: sides[0], height: sides[1] } : null;
}

/** @param {string[]} argv @returns {Asked} */
export function asked(argv) {
  const [verb, ...rest] = argv;
  const json = argv.includes("--json");
  if (verb === undefined || verb === "--help" || verb === "-h") return { help: PRIMER };
  if (!Object.hasOwn(VERBS, verb)) return { bad: `there is no verb "${verb}": wb has ${Object.keys(VERBS).join(", ")}`, remedy: "wb --help", json };
  if (rest.includes("--help") || rest.includes("-h")) return { help: VERBS[/** @type {keyof typeof VERBS} */ (verb)] };
  if (verb === "help") return helped(rest.filter((a) => a !== "--json"), json);
  const command = /** @type {Request["verb"]} */ (verb);
  /** @param {string} why */
  const bad = (why) => ({ bad: why, remedy: `wb ${verb} --help`, json });
  /** @type {Request} */
  const run = { verb: command, target: "", seed: 0, wallGuard: WALL_GUARD_SECONDS, json: false, taps: [], inputs: [] };
  /** @type {string[]} */
  const targets = [];
  for (let i = 0; i < rest.length; i++) {
    const arg = rest[i];
    if (arg === "--") { targets.push(...rest.slice(i + 1)); break; }
    if (!arg.startsWith("-")) { targets.push(arg); continue; }
    if (arg === "--json") { run.json = true; continue; }
    const eq = arg.indexOf("=");
    const name = eq < 0 ? arg : arg.slice(0, eq);
    if (name !== "--wall-guard" && !(/** @type {readonly string[]} */ (FLAGS[command])).includes(name)) return bad(`${verb} has no flag ${name}`);
    if (command === "preview" && Object.hasOwn(PREVIEW_TEXTS, name)) {
      const takes = PREVIEW_TEXTS[/** @type {keyof typeof PREVIEW_TEXTS} */ (name)];
      const given = eq < 0 ? rest[++i] : arg.slice(eq + 1);
      if (given === undefined || given === "" || given.startsWith("--")) return bad(`${name} takes ${takes}`);
      if (name === "--state") run.state = given;
      else if (name === "--png") run.png = given;
      else {
        const size = sizeOf(given);
        if (!size) return bad(`--size takes ${takes}, not "${given}"`);
        run.size = size;
      }
      continue;
    }
    if (name === "--state") {
      // its part is joined to it, so a bare --state takes nothing of what follows
      if (eq >= 0 && eq === arg.length - 1) return bad("--state=<part> names a part, and none was given");
      // every part named is read; a bare --state asks for them all, whatever else names one
      run.state = eq < 0 || run.state === true ? true : [...(Array.isArray(run.state) ? run.state : []), arg.slice(eq + 1)];
      continue;
    }
    if (Object.hasOwn(TEXTS, name)) {
      const given = eq < 0 ? rest[++i] : arg.slice(eq + 1);
      if (given === undefined || given === "" || given.startsWith("--")) return bad(`${name} takes ${TEXTS[/** @type {keyof typeof TEXTS} */ (name)]}`);
      if (name === "--tap") run.taps.push(given);
      else if (name === "--input") run.inputs.push(given);
      else run.at = given;
      continue;
    }
    const flag = VALUES[/** @type {keyof typeof VALUES} */ (name)];
    const given = eq < 0 ? rest[++i] : arg.slice(eq + 1);
    if (given === undefined || given === "" || given.startsWith("--")) return bad(`${name} takes a value: ${flag.takes}`);
    const value = Number(given);
    if (!flag.ok(value)) return bad(`${name} takes ${flag.takes}, not "${given}"`);
    run[/** @type {"seconds" | "seed" | "wallGuard"} */ (flag.key)] = value;
  }
  if (command === "preview") {
    if (targets.length !== 2) return bad(`preview takes a target and a view; ${targets.length} were given`);
    return { run: { ...run, target: targets[0], view: targets[1] } };
  }
  if (targets.length !== 1) return bad(`${verb} takes one target, ${TARGET[command]}; ${targets.length} were given${run.state === true ? " (a part is joined to its flag: --state=<part>)" : ""}`);
  if (run.at !== undefined && !run.state && !run.taps.length) return bad("--at says when --state and --tap read: give one of them with it");
  return { run: { ...run, target: targets[0] } };
}

/** `wb help <topic, verb or CODE>`. @param {string[]} words @param {boolean} json @returns {Asked} */
function helped(words, json) {
  const listed = `the verbs are ${Object.keys(VERBS).join(", ")}; the topics are ${Object.keys(TOPICS).join(", ")}; a code is a letter and three digits, as a diagnostic prints it`;
  if (!words.length) return { help: `${HELP_HELP}\n${listed}\n` };
  const [what] = words;
  const text = Object.hasOwn(VERBS, what) ? VERBS[/** @type {keyof typeof VERBS} */ (what)] : helpFor(what);
  if (words.length === 1 && text !== null) return { help: text };
  return { bad: `there is no help for "${words.join(" ")}": ${listed}`, remedy: "wb help", json };
}
