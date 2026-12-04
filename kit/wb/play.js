// Plays an opened target in the page's own session (kit/page/host's createSession) with frames fed by hand, so what
// the page would report (H codes) comes out beside what the run reports (N codes), and says which parts stopped and
// which views ran.

import { createSession } from "../page/host/session.js";
import { replayBuild, withoutRuntime } from "../core/load.js";
import { RunError } from "../run/index.js";
import { takesFrames } from "../run/clock.js";
import { isPagePart } from "../workbench/index.js";
import { loadDiagnostic, diagnostic } from "./diagnostic.js";
import { watchViews } from "./views.js";
import { placer } from "./place.js";
import { asking, readRun, tapRefusal, BadRequest } from "./read.js";
import { judgeInputs } from "./inputs.js";
import { PLAY_SECONDS } from "./limits.js";

/** @typedef {import("./diagnostic.js").Diagnostic} Diagnostic */

/** Display frames a second of workbench time. */
const FRAME_RATE = 60;

/**
 * `seconds`: the workbench time to play; `expired`: asked before each frame, true cuts the play where it is;
 * `uncaught`: asked after the play, the messages of what the face heard thrown outside any call (a rejection, a timer).
 * `inputs`: what is sent, each as `--input` takes it (inputs.js). What to read of the run is read.js's `state`, `taps`
 * and `at`; with no `seconds`, an `at` or an input past the default is played to.
 * @typedef {{ seconds?: number, seed?: number, inputs?: string[], expired?: () => boolean, uncaught?: () => string[] } & import("./read.js").ReadOptions} PlayOptions
 */

/** @typedef {{ name: string, state: "running" | "stopped", at: string | null, code?: string }} PartState */

/**
 * What a play found. `played` is null when nothing ran: the target did not build, or a part's package has no runtime
 * (`unrunnable` names those). Its `seconds` (reached) and `of` (asked) are null for a workbench with no clock; `cut`
 * says why it ended early.
 * @typedef {object} Report
 * @property {string} target
 * @property {{ seconds: number | null, of: number | null, seed: number, inputs: number, cut: "wall_guard" | "halted" | null } | null} played
 * @property {Diagnostic[]} diagnostics
 * @property {PartState[]} parts
 * @property {string[]} [unrunnable]
 * @property {import("./views.js").ViewState[]} views
 * @property {import("./read.js").Read} [read]  only when something was asked to be read
 */

/** The parts a person wrote: every part but the page. @param {any} composed @returns {any[]} */
const userParts = (composed) => composed.parts.filter((/** @type {any} */ p) => !isPagePart(p));

/**
 * What the face heard thrown outside any call, each once, as the page lists it (main.js's error and
 * unhandledrejection). A turn is given first, so a rejection or a zero-delay timer left behind is heard.
 * @param {PlayOptions["uncaught"]} uncaught
 */
export async function heardOutside(uncaught) {
  await new Promise((resolve) => setTimeout(resolve, 0));
  return [...new Set(uncaught?.() ?? [])].map((message) => diagnostic({ code: "LOAD", severity: "error", source: "page", message }));
}

/** @param {any} run @param {string} name @returns {PartState} */
function partState(run, name) {
  const stop = run.stopped(name);
  return stop ? { name, state: "stopped", at: stop.T, code: stop.code } : { name, state: "running", at: null };
}

/**
 * @param {any} d  a run's or a page's diagnostic @param {string} source
 * @param {import("./place.js").Place} [place]  where it is, when it does not say itself
 */
const ran = (d, source, place = {}) => diagnostic({ code: d.code, severity: d.severity === "warning" ? "warning" : "error", source, part: d.part, port: d.port, member: d.member, T: d.T, file: d.file ?? place.file, line: d.line ?? place.line, message: d.message, fix: d.fix });

/**
 * Why each argument edit sent did not apply: the run only keeps a failed rebuild in its builds. Judging asked whether
 * it would from the start, so this is one that fails by what was sent before it. @param {any} run @returns {Diagnostic[]}
 */
function unapplied(run) {
  const inputs = run.log.inputs;
  return run.builds.filter((/** @type {any} */ b) => !b.ok && inputs[b.input]?.kind === "rebuild")
    .flatMap((/** @type {any} */ b) => b.diagnostics.map((/** @type {any} */ d) => diagnostic({ code: d.code ?? "H012", severity: "error", source: "run", part: b.part, T: inputs[b.input].T, message: `an argument edit did not apply: ${d.message}` })));
}

/**
 * @param {import("./open.js").Opened} opened @param {PlayOptions} options @param {import("../core/load.js").LoadEnv} env
 * @returns {Promise<Report>}
 */
export async function play(opened, options, env) {
  const { loaded, roots, target } = opened;
  const seed = options.seed ?? 0;
  const expired = options.expired ?? (() => false);
  const diagnostics = loaded.diagnostics.map((d) => loadDiagnostic(d, roots, loaded));
  /** @type {Report} */
  const report = { target, played: null, diagnostics, parts: [], views: [] };
  const composed = loaded.composed;
  if (!composed) return report;
  const missing = withoutRuntime(loaded);
  if (missing.length) return { ...report, unrunnable: missing };
  const sent = await judgeInputs(options.inputs ?? [], loaded, seed, env, expired);
  const asked = asking(options, composed, loaded.runtimes);
  const clocked = takesFrames(composed.clock);
  if (!clocked && asked?.seconds && !sent) throw new BadRequest(`the clock is "none", so the instant at 0 is the only one, and --at ${asked.at} is not it`, "leave --at out, or give --at 0");
  if (!clocked && sent && asked?.seconds && asked.seconds > sent.last) throw new BadRequest(`the clock is "none", and --at ${asked.at} is after the last input`, "give --at an instant up to the last --input's <T>");
  const seconds = options.seconds ?? Math.max(PLAY_SECONDS, asked?.seconds ?? 0, sent?.last ?? 0);
  if (clocked && asked?.seconds && asked.seconds > seconds) throw new BadRequest(`--at ${asked.at} is after the ${seconds} s played`, "raise --for <seconds>, or leave it out: --at past the default is played to");
  const late = clocked ? sent?.specs.find((s) => s.seconds > seconds) : undefined;
  if (late) throw new BadRequest(`--input ${late.spec}: it is stamped after the ${seconds} s played`, "raise --for <seconds>, or leave it out: an input past the default is played to");

  /** @type {Array<(ms: number) => void>} */
  let waiting = [];
  /** @type {any[]} */
  const staged = [];
  /** @type {ReturnType<typeof createSession>} */
  let session;
  // an argument edit's inputs carry the text they were built from, which a param after them builds from
  const build = sent ? await replayBuild(loaded, { inputs: sent.entries }, env) : null;
  try {
    session = createSession(loaded, { requestFrame: (cb) => waiting.push(cb), run: { seed, ...(asked ? { taps: asked.taps } : {}), ...(sent ? { inputs: sent.entries } : {}), ...(build ? { build } : {}) }, onStage: (refusals) => { staged.push(...refusals); } });
  } catch (e) {
    // a composition the scheduler refuses to start does not build either
    if (!(e instanceof RunError)) throw tapRefusal(e, asked, composed, loaded.runtimes) ?? e;
    diagnostics.push(...e.diagnostics.map((d) => ran(d, "run")));
    return report;
  }
  const views = await watchViews(loaded, session, { env, roots, said: diagnostics });
  // with no clock one frame of any length runs the instant at 0, and one more follows each input stamped after it
  const stamps = clocked ? [] : sent?.later ?? [];
  const count = clocked ? Math.max(1, Math.round(seconds * FRAME_RATE)) : 1 + stamps.length;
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
    // nothing but an input moves a run with no clock past the instant at 0
    if (!clocked && i > 1) session.page.run.runUntil(stamps[i - 2]);
    for (const cb of due) cb(i * frameMs);
    views.flush();
  }
  const page = session.page;
  // the frames can end a float short of an instant asked, or an input stamped, at the end of the play
  if (!cut && !page.status().halted && clocked && sent && page.run.seconds < sent.last) page.run.runUntil(sent.lastStamp);
  if (!cut && clocked && asked?.seconds && page.run.seconds < asked.seconds) page.run.runUntil(/** @type {number} */ (asked.at));
  if (page.status().halted) cut = "halted";
  report.played = { seconds: clocked ? page.run.seconds : null, of: clocked ? seconds : null, seed, inputs: sent?.specs.length ?? 0, cut };
  const placeOf = placer(loaded, roots);
  diagnostics.push(...page.run.diagnostics.map((d) => ran(d, "run", placeOf(d))));
  diagnostics.push(...[...page.diagnostics, ...staged].map((d) => ran(d, "page")));
  if (sent) diagnostics.push(...unapplied(page.run));
  diagnostics.push(...views.diagnostics);
  diagnostics.push(...await heardOutside(options.uncaught));
  report.parts = userParts(composed).map((p) => partState(page.run, p.name));
  report.views = views.states();
  // last, since reading at an instant takes the run back to it
  if (asked) report.read = readRun(session, asked, cut !== null);
  session.stop();
  return report;
}
