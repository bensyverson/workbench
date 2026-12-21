// Shared by check-cad.js and check-lens.js: printing PASS / FAIL / NOTE lines for check.sh, and the text a leg's Programs say.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { decodePng, palette } from "../native/png.js";

/** @typedef {{ say: (ok: boolean, text: string) => boolean, note: (text: string) => void, readonly failed: number }} Report what a rung's checks print through */

/** @returns {Report} */
export function reporter() {
  let failed = 0;
  return {
    /** @param {boolean} ok @param {string} text */
    say(ok, text) {
      if (!ok) failed++;
      console.log(`${ok ? "PASS" : "FAIL"} ${text.replace(/\s+/g, " ").slice(0, 600)}`);
      return ok;
    },
    /** A finding, not a step: check.sh prints it and counts nothing. @param {string} text */
    note(text) {
      console.log(`NOTE ${text.replace(/\s+/g, " ").slice(0, 600)}`);
    },
    get failed() {
      return failed;
    },
  };
}

/**
 * Everything the leg's Programs say as text, one string. Each Program of the file is played (`wb bench play`, which
 * lists a file's Programs when none is named and needs no views); when that finds nothing `wanted` matches (a workbench
 * file, say), the page's own text rows are read instead (`wb run`, then `print`: it opens the file's first Program).
 * @param {string} wb @param {string} entry @param {string} cwd @param {RegExp} wanted
 * @returns {{ text: string, programs: string[], status: number, via: "play" | "run" }}
 */
export function legText(wb, entry, cwd, wanted) {
  const play = (/** @type {string[]} */ args) => spawnSync(wb, ["bench", "play", entry, ...args], { cwd, encoding: "utf8", timeout: 120000 });
  const first = play([]);
  const listed = `${first.stdout}${first.stderr}`.match(/Programs?: ([^\n]+?)\.?\s*$/m);
  const programs = listed ? listed[1].split(/,\s*/).filter((n) => /^\w+$/.test(n)) : [];
  let text = programs.length === 0 ? first.stdout : "";
  let status = programs.length === 0 ? (first.status ?? 1) : 0;
  for (const p of programs) {
    let r = play(["--program", p]);
    // A Program that computes over its first steps says so at once: play it on (the last step's text is all that is read).
    if (!wanted.test(r.stdout)) r = play(["--program", p, "--until", "5", "--last"]);
    text += `${r.stdout}\n`;
    if (r.status !== 0) status = r.status ?? 1;
  }
  if (wanted.test(text)) return { text, programs, status, via: "play" };
  const run = spawnSync(wb, ["run", entry], { cwd, input: "print\n", encoding: "utf8", timeout: 120000 });
  return { text: run.stdout, programs, status: run.status ?? 1, via: "run" };
}

/** The names of a file's Programs, as `wb bench play <file>` lists them. @param {string} wb @param {string} entry @param {string} cwd @returns {string[]} */
export function programsOf(wb, entry, cwd) {
  const r = spawnSync(wb, ["bench", "play", entry], { cwd, encoding: "utf8", timeout: 120000 });
  const listed = `${r.stdout}${r.stderr}`.match(/Programs?: ([^\n]+?)\.?\s*$/m);
  return listed ? listed[1].split(/,\s*/).filter((n) => /^\w+$/.test(n)) : [];
}

/** The `text` rows of a `wb run` print: `text <program>  <what it says>`, and the lines that follow a multi-line text, joined. @param {string} out */
export function textLines(out) {
  return out.split("\n").map((l) => l.replace(/^\s*text\s+\S+\s{2,}/, ""));
}

/** A shot that shows something: the picture holds more than a handful of colors. @param {string} leg @returns {{ ok: boolean, colors: number } | null} */
export function shotInk(leg) {
  const p = join(leg, "shot.png");
  if (!existsSync(p)) return null;
  const colors = palette(decodePng(readFileSync(p))).colors;
  return { ok: colors >= 8, colors };
}

/** Relative difference |got - want| / |want|. @param {number} got @param {number} want */
export const rel = (got, want) => Math.abs(got - want) / Math.abs(want);

/** True when `url` (an `import.meta.url`) is the script node was started on: a module's own command line runs only then, never under a test's import. @param {string} url */
export const isMain = (url) => process.argv[1] !== undefined && fileURLToPath(url) === realpathSync(process.argv[1]);
