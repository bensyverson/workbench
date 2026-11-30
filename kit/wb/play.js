// Plays an opened target in the page's own session (kit/page/host's createSession) with frames fed by hand, so what
// the page would report (H codes) comes out beside what the run reports (N codes), and says which parts stopped and
// which views ran.

import { createSession } from "../page/host/session.js";
import { RunError } from "../run/index.js";
import { takesFrames } from "../run/clock.js";
import { loadDiagnostic, diagnostic } from "./diagnostic.js";
import { watchViews } from "./views.js";
import { PLAY_SECONDS } from "./limits.js";

/** @typedef {import("./diagnostic.js").Diagnostic} Diagnostic */

/** Display frames a second of workbench time. */
const FRAME_RATE = 60;
/** The run codes that stop their part (kit/run). */
const STOPS = new Set(["N002", "N003", "N004", "N015", "N018"]);

/**
 * `seconds`: the workbench time to play; `expired`: asked before each frame, true cuts the play where it is;
 * `uncaught`: asked after the play, the messages of what the face heard thrown outside any call (a rejection, a timer).
 * @typedef {{ seconds?: number, seed?: number, expired?: () => boolean, uncaught?: () => string[] }} PlayOptions
 */

/** @typedef {{ name: string, state: "running" | "stopped", at: string | null, code?: string }} PartState */

/**
 * What a play found. `played` is null when the target did not build, so nothing ran; its `seconds` (reached) and `of`
 * (asked) are null for a workbench with no clock; `cut` says why it ended early.
 * @typedef {object} Report
 * @property {string} target
 * @property {{ seconds: number | null, of: number | null, seed: number, inputs: number, cut: "wall_guard" | "halted" | null } | null} played
 * @property {Diagnostic[]} diagnostics
 * @property {PartState[]} parts
 * @property {import("./views.js").ViewState[]} views
 */

/** The parts a person wrote: every part but the page. @param {any} composed @returns {any[]} */
const userParts = (composed) => composed.parts.filter((/** @type {any} */ p) => p.name !== "page");

/**
 * A part stopped and not rebuilt since: its last stopping diagnostic is of the revision it is still at.
 * @param {any} run @param {string} name @returns {PartState}
 */
function partState(run, name) {
  const stop = run.diagnostics.findLast((/** @type {any} */ d) => d.part === name && d.severity === "error" && d.param === undefined && STOPS.has(d.code));
  return stop && stop.revision === run.snapshot(name).revision
    ? { name, state: "stopped", at: stop.T, code: stop.code }
    : { name, state: "running", at: null };
}

/** @param {any} d  a run's or a page's diagnostic @param {string} source */
const ran = (d, source) => diagnostic({ code: d.code, severity: d.severity === "warning" ? "warning" : "error", source, part: d.part, T: d.T, file: d.file, line: d.line, message: d.message, fix: d.fix });

/**
 * @param {import("./open.js").Opened} opened @param {PlayOptions} options @param {import("../page/host/load.js").LoadEnv} env
 * @returns {Promise<Report>}
 */
export async function play(opened, options, env) {
  const { loaded, roots, target } = opened;
  const seconds = options.seconds ?? PLAY_SECONDS;
  const seed = options.seed ?? 0;
  const expired = options.expired ?? (() => false);
  const diagnostics = loaded.diagnostics.map((d) => loadDiagnostic(d, roots));
  /** @type {Report} */
  const report = { target, played: null, diagnostics, parts: [], views: [] };
  const composed = loaded.composed;
  const runnable = composed && userParts(composed).every((p) => loaded.runtimes.some((r) => r.dialect.name === p.dialect));
  if (!runnable) return report;

  /** @type {Array<(ms: number) => void>} */
  let waiting = [];
  /** @type {any[]} */
  const staged = [];
  /** @type {ReturnType<typeof createSession>} */
  let session;
  try {
    session = createSession(loaded, { requestFrame: (cb) => waiting.push(cb), run: { seed }, onStage: (refusals) => { staged.push(...refusals); } });
  } catch (e) {
    // a composition the scheduler refuses to start does not build either
    if (!(e instanceof RunError)) throw e;
    diagnostics.push(...e.diagnostics.map((d) => ran(d, "run")));
    return report;
  }
  const views = await watchViews(loaded, session, { env, roots, said: diagnostics });
  const clocked = takesFrames(composed.clock);
  // with no clock one frame of any length runs the instant at 0
  const count = clocked ? Math.max(1, Math.round(seconds * FRAME_RATE)) : 1;
  const frameMs = clocked ? (seconds * 1000) / count : 1000 / FRAME_RATE;
  /** @type {"wall_guard" | "halted" | null} */
  let cut = null;
  // the page builds its controls panel as it mounts, which lists an H011 for each Control that cannot write back
  session.forms();
  session.page.unlock();
  session.start();
  for (let i = 0; i <= count; i++) {
    if (i > 0 && expired()) { cut = "wall_guard"; break; }
    const due = waiting;
    waiting = [];
    // a page whose frame threw asks for no more of them
    if (!due.length) break;
    for (const cb of due) cb(i * frameMs);
    views.flush();
  }
  const page = session.page;
  if (page.status().halted) cut = "halted";
  report.played = { seconds: clocked ? page.run.seconds : null, of: clocked ? seconds : null, seed, inputs: 0, cut };
  diagnostics.push(...page.run.diagnostics.map((d) => ran(d, "run")));
  diagnostics.push(...[...page.diagnostics, ...staged].map((d) => ran(d, "page")));
  diagnostics.push(...views.diagnostics);
  // a turn, so a rejection or a zero-delay timer the play left behind is heard
  await new Promise((resolve) => setTimeout(resolve, 0));
  // as the page lists them (main.js's error and unhandledrejection)
  diagnostics.push(...[...new Set(options.uncaught?.() ?? [])].map((message) => diagnostic({ code: "LOAD", severity: "error", source: "page", message })));
  report.parts = userParts(composed).map((p) => partState(page.run, p.name));
  report.views = views.states();
  session.stop();
  return report;
}
