// argv to what was asked for.

import { PLAY_SECONDS, WALL_GUARD_SECONDS, MAX_WALL_GUARD_SECONDS } from "../../kit/wb/limits.js";
import { PRIMER, RUN_HELP } from "./help.js";

/** @typedef {{ target: string, seconds: number, seed: number, wallGuard: number, json: boolean }} RunRequest */
/** @typedef {{ help: string } | { bad: string, remedy: string, json: boolean } | { run: RunRequest }} Asked */

const VERBS = Object.freeze({ run: RUN_HELP });

/** Each of run's flags that takes a value: where it goes, which values it takes and what to say of another. */
const VALUES = Object.freeze({
  "--for": { key: "seconds", ok: (/** @type {number} */ n) => Number.isFinite(n) && n > 0, takes: "seconds above 0" },
  "--seed": { key: "seed", ok: (/** @type {number} */ n) => Number.isSafeInteger(n) && n >= 0, takes: "a whole number, 0 or more" },
  "--wall-guard": { key: "wallGuard", ok: (/** @type {number} */ n) => n > 0 && n <= MAX_WALL_GUARD_SECONDS, takes: `seconds above 0, at most ${MAX_WALL_GUARD_SECONDS}` },
});

/** @param {string[]} argv @returns {Asked} */
export function asked(argv) {
  const [verb, ...rest] = argv;
  const json = argv.includes("--json");
  if (verb === undefined || verb === "--help" || verb === "-h") return { help: PRIMER };
  if (!Object.hasOwn(VERBS, verb)) return { bad: `there is no verb "${verb}": wb has ${Object.keys(VERBS).join(", ")}`, remedy: "wb --help", json };
  if (rest.includes("--help") || rest.includes("-h")) return { help: VERBS[/** @type {keyof typeof VERBS} */ (verb)] };
  /** @param {string} why */
  const bad = (why) => ({ bad: why, remedy: `wb ${verb} --help`, json });
  const run = { target: "", seconds: PLAY_SECONDS, seed: 0, wallGuard: WALL_GUARD_SECONDS, json: false };
  /** @type {string[]} */
  const targets = [];
  for (let i = 0; i < rest.length; i++) {
    const arg = rest[i];
    if (arg === "--") { targets.push(...rest.slice(i + 1)); break; }
    if (!arg.startsWith("-")) { targets.push(arg); continue; }
    if (arg === "--json") { run.json = true; continue; }
    const eq = arg.indexOf("=");
    const name = eq < 0 ? arg : arg.slice(0, eq);
    if (!Object.hasOwn(VALUES, name)) return bad(`${verb} has no flag ${name}`);
    const flag = VALUES[/** @type {keyof typeof VALUES} */ (name)];
    const given = eq < 0 ? rest[++i] : arg.slice(eq + 1);
    if (given === undefined || given === "" || given.startsWith("--")) return bad(`${name} takes a value: ${flag.takes}`);
    const value = Number(given);
    if (!flag.ok(value)) return bad(`${name} takes ${flag.takes}, not "${given}"`);
    run[/** @type {"seconds" | "seed" | "wallGuard"} */ (flag.key)] = value;
  }
  if (targets.length !== 1) return bad(`${verb} takes one target, a glue file; ${targets.length} were given`);
  return { run: { ...run, target: targets[0] } };
}
