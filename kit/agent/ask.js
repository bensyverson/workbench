// A request from the person to its end: the prompt, one eval tool, the call to `sample` (handed in), what each failure
// does, and undo. One request at a time, each on its own, of the workbench open when it was made. A page draws `state`.

import { createEvalTool } from "./tool.js";
import { requestPrompt } from "./request.js";

/** @import { LoadEnv } from "../core/load.js" */
/** @import { Core } from "./scope.js" */
/** @import { Step } from "./tool.js" */

/**
 * What a page does about a `sample` error: `hide` the feature for the view, `tell` the person and keep the control,
 * say nothing (`silent`), or call it the page's own `bug`.
 * @typedef {"hide" | "tell" | "silent" | "bug"} FailureAct
 */

/** Every `SampleErrorCode`. */
export const SAMPLE_FAILURES = /** @type {Readonly<Record<string, FailureAct>>} */ (Object.freeze({
  not_granted: "hide",
  sampling_disabled: "hide",
  not_declared: "hide",
  capability_disabled: "hide",
  capability_removed: "hide",
  // the request is a page tool: with no tools there is nothing to offer
  tools_unavailable: "hide",
  rate_limited: "tell",
  session_expired: "tell",
  image_rejected: "tell",
  refused: "tell",
  empty_completion: "tell",
  invalid_json: "tell",
  upstream_error: "tell",
  cancelled: "silent",
  invalid_request: "bug",
  prompt_too_large: "bug",
  transform_error: "bug",
  queue_overflow: "bug",
  // the page passes no images
  images_unavailable: "bug",
}));

/** What the person is told, by code. */
const NOTICES = /** @type {Readonly<Record<string, string>>} */ ({
  rate_limited: "Claude is not taking more requests for now. Try again later.",
  session_expired: "Your Claude session has expired. Sign in again, then ask.",
  image_rejected: "Claude did not accept an image. Try again.",
  refused: "Claude declined this request. Ask for something different.",
  empty_completion: "Claude wrote no answer. Ask for something simpler.",
  invalid_json: "Claude's answer could not be read. Try again.",
  upstream_error: "The connection to Claude failed, so the answer may be unfinished. Try again.",
});
const USAGE_LIMIT = "You have reached your Claude usage limit. Try again after it resets.";
/** Said when the feature is taken away from a request that had changed the text. */
const GONE = "Claude is no longer available here. This request had changed the text.";

/**
 * A rejected `sample`, as the page treats it. Anything that is no error of the contract's is an `upstream_error`.
 * `text` is what may stay on screen.
 * @param {unknown} error
 * @returns {{ act: FailureAct, code: string, notice: string | null, text: string }}
 */
export function failureOf(error) {
  const given = /** @type {{ code?: unknown, reason?: unknown, text?: unknown }} */ (error ?? {});
  const code = typeof given.code === "string" && Object.hasOwn(SAMPLE_FAILURES, given.code) ? given.code : "upstream_error";
  const act = SAMPLE_FAILURES[code];
  const notice = act === "tell" ? (code === "rate_limited" && given.reason === "usage_limit" ? USAGE_LIMIT : NOTICES[code])
    : act === "bug" ? `This page has a bug, so Claude could not finish the request (${code}).`
    : null;
  // a refused answer is withdrawn
  return { act, code, notice, text: code !== "refused" && typeof given.text === "string" ? given.text : "" };
}

/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(/** @type {{ message?: unknown }} */ (e)?.message ?? e));

/**
 * One request as the page shows it. `applied` counts the undo steps it added.
 * @typedef {object} Request
 * @property {number} id  which request this is
 * @property {string} words
 * @property {"running" | "done" | "stopped" | "failed"} phase
 * @property {Step[]} steps
 * @property {string} answer
 * @property {boolean} truncated  the answer was cut short
 * @property {string | null} notice  what to tell the person
 * @property {number} applied
 * @property {boolean} undoing
 * @property {boolean} undone
 * @property {string | null} undoWhy  why the last undo was refused
 */

/**
 * `shown`: whether there is to be a panel at all. `gone`: the feature was taken away, so there is nothing to ask with;
 * the panel is then shown only for a request that changed the text.
 * @typedef {{ shown: boolean, gone: boolean, canAsk: boolean, request: (Request & { canUndo: boolean }) | null }} RequestsState
 */

/** @typedef {(input: string, options: { tools: ReturnType<typeof createEvalTool>["tool"][], signal: AbortSignal, onText: (update: { text: string }) => void }) => Promise<{ text: string, truncated: boolean }>} Sample */

/**
 * @param {object} given
 * @param {Core} given.core
 * @param {LoadEnv} given.env  the Core's own
 * @param {Sample} given.sample  what `claude.use("sample")` resolved, where it reports tools
 * @param {() => Promise<string>} given.readme  kit/workbench/README.md's text, for the prompt
 * @param {() => void} [given.onChange]  `state` differs
 * @param {(message: string) => void} [given.log]  where a page bug's own words go
 */
export function createRequests({ core, env, sample, readme, onChange = () => {}, log = (message) => console.error(message) }) {
  /** @type {{ controller: AbortController, request: Request, undoRequest: ReturnType<typeof createEvalTool>["undoRequest"] | null } | null} */
  let current = null;
  /** The platform said this view has no feature: for good. */
  let hidden = false;
  let disposed = false;
  let asks = 0;
  let opened = core.opened;
  const changed = () => { if (!disposed) onChange(); };

  const unsubscribe = core.subscribe((change) => {
    if (change !== "status") return;
    if (core.opened !== opened) {
      opened = core.opened;
      current?.controller.abort();
      current = null;
    }
    changed();
  });

  /** A workbench file is open, which a preset is not: what createEvalTool takes. */
  const fileOpen = () => core.loaded?.program?.kind === "file" && core.text !== null;
  const busy = () => current !== null && (current.request.phase === "running" || current.request.undoing);
  /** @param {Request} r */
  const canUndo = (r) => r.applied > 0 && !r.undone && !r.undoing && r.phase !== "running";

  /** @returns {RequestsState} */
  function state() {
    // what the request changed is not left without its word and its Undo
    const kept = !hidden || (current?.request.applied ?? 0) > 0;
    const shown = kept && fileOpen();
    return {
      shown,
      gone: hidden,
      canAsk: shown && !hidden && core.status !== "loading" && !busy(),
      request: current && kept ? { ...current.request, steps: [...current.request.steps], canUndo: canUndo(current.request) } : null,
    };
  }

  /** Asks; resolves when the request has ended. Does nothing while another runs. @param {string} words */
  async function ask(words) {
    const asked = words.trim();
    if (disposed || !asked || !state().canAsk) return;
    const controller = new AbortController();
    const { signal } = controller;
    /** @type {Request} */
    const request = { id: ++asks, words: asked, phase: "running", steps: [], answer: "", truncated: false, notice: null, applied: 0, undoing: false, undone: false, undoWhy: null };
    const mine = { controller, request, undoRequest: /** @type {ReturnType<typeof createEvalTool>["undoRequest"] | null} */ (null) };
    current = mine;
    changed();
    /** Still the one in front: another workbench drops it. */
    const live = () => current === mine && !disposed;
    /** @param {Partial<Request>} outcome */
    const end = (outcome) => {
      if (!live()) return;
      Object.assign(request, outcome);
      changed();
    };

    /** @type {Set<Promise<unknown>>} */
    const running = new Set();
    /** @type {string} */
    let prompt;
    /** @type {ReturnType<typeof createEvalTool>["tool"]} */
    let tool;
    try {
      // a fetch that never ends does not outlast Stop
      const aborted = new Promise((resolve) => { if (signal.aborted) resolve(null); else signal.addEventListener("abort", () => resolve(null), { once: true }); });
      const guide = await Promise.race([readme(), aborted]);
      if (!live() || guide === null || signal.aborted) return end({ phase: "stopped" });
      prompt = requestPrompt(core, { readme: /** @type {string} */ (guide), request: asked });
      const made = createEvalTool({
        core, env, signal,
        onStep: (step) => {
          request.steps.push(step);
          request.applied += step.applied;
          if (live()) changed();
        },
      });
      mine.undoRequest = made.undoRequest;
      tool = {
        ...made.tool,
        execute(input, context) {
          const run = made.tool.execute(input, context);
          running.add(run);
          return run;
        },
      };
    } catch (e) {
      return end(signal.aborted ? { phase: "stopped" } : { phase: "failed", notice: `The request could not be sent: ${messageOf(e)}` });
    }

    /** @type {Partial<Request>} */
    let outcome = {};
    let takenAway = false;
    try {
      const result = await sample(prompt, {
        tools: [tool],
        signal,
        onText: ({ text }) => { if (live() && request.phase === "running") { request.answer = text; changed(); } },
      });
      outcome = { phase: "done", answer: result.text, truncated: result.truncated };
    } catch (e) {
      const failure = failureOf(e);
      takenAway = failure.act === "hide" && live();
      if (failure.act === "bug") log(`sample: ${failure.code}: ${messageOf(e)}`);
      outcome = { phase: failure.act === "silent" ? "stopped" : "failed", answer: failure.text, notice: failure.notice };
    }
    // nothing writes once the call is over, and a write still being made is counted before the request is said to be
    controller.abort();
    await Promise.allSettled(running);
    // only now is every write counted. Said at once, since another workbench may have dropped this request meanwhile
    if (takenAway) {
      hidden = true;
      if (request.applied) outcome.notice = GONE;
      changed();
    }
    end(outcome);
  }

  /** Stops the request that runs, if one does. */
  function stop() {
    if (current?.request.phase === "running") current.controller.abort();
  }

  /** Takes back everything the request's calls put in force. */
  async function undo() {
    const mine = current;
    if (!mine?.undoRequest || !canUndo(mine.request)) return;
    const { request } = mine;
    Object.assign(request, { undoing: true, undoWhy: null });
    changed();
    /** @type {string | null} */
    let why = null;
    try {
      const done = await mine.undoRequest();
      if (!done.ok) why = done.why;
    } catch (e) { why = messageOf(e); }
    Object.assign(request, { undoing: false, undone: why === null, undoWhy: why });
    if (current === mine) changed();
  }

  /** Aborts what runs and stops listening to the Core. */
  function dispose() {
    disposed = true;
    current?.controller.abort();
    current = null;
    unsubscribe();
  }

  return { get state() { return state(); }, ask, stop, undo, dispose };
}
