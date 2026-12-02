// What an integrator runs to dispatch each request's blind leg. Prints nothing itself.

import { tmpdir } from "node:os";
import { join } from "node:path";

/** @import { Request } from "./types.d.ts" */

/** The default folder the legs' sessions go under. */
export const defaultResults = () => join(tmpdir(), "request-suite");

/** A word for a POSIX shell, quoted only when it must be. @param {string} s */
export const quote = (s) => (/^[\w@%+=:,./-]+$/.test(s) ? s : `'${s.replaceAll("'", "'\\''")}'`);

/**
 * The commands for one request: the leg's folder, its prompt, how it calls eval and where it leaves its last message.
 * Paths are relative to the repo root, where they run.
 * @param {Request} request @param {string} results  the folder holding one session folder per request
 */
export function legCommands(request, results) {
  const session = join(results, request.id);
  return {
    session,
    answer: join(session, "answer.md"),
    prompt: join(session, "prompt.md"),
    setup: `mkdir -p ${quote(session)}`,
    build: `node scripts/slice-trial/build.js ${quote(request.file)} ${quote(request.request)} --out ${quote(join(session, "prompt.md"))}`,
    eval: `node scripts/slice-trial/eval.js ${quote(request.file)} ${quote(session)} <code file>`,
  };
}

/** What the dispatch of every leg says, once. @param {string} results */
export function dispatchNote(results) {
  return [
    "Each leg is blind: give it only its prompt file, the eval line and the answer file, and a place to write code files.",
    "It reads the prompt, calls eval by writing code to a file and running the eval line, and at the end writes its final message to answer.md.",
    `Run every command from the repo root. Sessions go under ${results}; then: node scripts/request-suite/run.js score ${quote(results)}`,
  ];
}

/** @param {Request[]} requests @param {string} results @returns {string[]} the lines of `plan` */
export function planLines(requests, results) {
  const lines = [...dispatchNote(results), ""];
  for (const r of requests) {
    const c = legCommands(r, results);
    lines.push(
      `request   ${r.id}  [${r.kind}]  ${r.file}`,
      `text      ${r.request}`,
      ...(r.expectFail ? [`expected  to fail today (${r.expectFail.code}): ${r.expectFail.reason}`] : []),
      `setup     ${c.setup}`,
      `prompt    ${c.build}`,
      `eval      ${c.eval}`,
      `answer    ${c.answer}`,
      "",
    );
  }
  return lines;
}
