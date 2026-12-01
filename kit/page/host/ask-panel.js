// The box a person asks Claude for a change in, fixed to the bottom of the window: a view of kit/agent's requests. It
// is made only where the page was given `sample` with tools, and shown only while a workbench file is open. All the
// model wrote goes in as text.

import { h, setText } from "./dom.js";
import { createRequests } from "../../agent/ask.js";

/** @import { LoadEnv } from "../../core/load.js" */
/** @import { Core } from "../../agent/scope.js" */
/** @import { Sample, RequestsState } from "../../agent/ask.js" */

/** The CSS variable the page leaves room by (host.css): the panel's height. */
const ROOM = "--ask-room";

/**
 * What `claude.use("sample")` gives, where it can run page tools; else null, and the page has no box. `claude` is the
 * artifact's `window.claude`, which a page served elsewhere does not have.
 * @param {any} claude @returns {Promise<Sample | null>}
 */
export async function findSample(claude) {
  if (typeof claude?.use !== "function") return null;
  try {
    const sample = await claude.use("sample");
    if (!sample) return null;
    return (await sample.limits())?.tools ? sample : null;
  } catch {
    return null;
  }
}

/** @param {number} applied @param {boolean} error */
const outcomeOf = (applied, error) => {
  if (error) return applied ? "error after changing the text" : "error, no change to the text";
  return applied ? "changed the text" : "no change to the text";
};

/** @param {import("../../agent/tool.js").Step} step @param {number} n */
const stepView = (step, n) => h("details", { class: "ask-step" },
  h("summary", null, `Step ${n}: ${outcomeOf(step.applied, step.error)}`),
  h("div", { class: "ask-part" }, "Code it ran"),
  h("pre", null, step.code),
  h("div", { class: "ask-part" }, "What it was told"),
  h("pre", null, step.result));

/**
 * @param {{ parent: any, core: Core, env: LoadEnv, sample: Sample, readme: () => Promise<string> }} given
 *   `parent`: where the panel goes; `readme`: kit/workbench/README.md's text, for the prompt
 */
export function createAskPanel({ parent, core, env, sample, readme }) {
  const words = h("p", { class: "ask-words" });
  const steps = h("div", { class: "ask-steps" });
  const answer = h("div", { class: "ask-answer" });
  const note = h("p", { class: "ask-note", role: "status" });
  const why = h("span", { class: "ask-why bad" });
  const done = h("span", { class: "ask-undone dim" }, "Undone.");
  const undoButton = h("button", { class: "ask-undo-button btn sm", type: "button", onclick: () => { requests.undo(); } }, "Undo this request");
  const undo = h("div", { class: "ask-undo" }, undoButton, done, why);
  const log = h("div", { class: "ask-log" }, words, steps, answer, note, undo);
  const box = h("textarea", {
    class: "ask-box", rows: 2, "aria-label": "your request", placeholder: "Ask Claude to change this workbench",
    onkeydown: (/** @type {KeyboardEvent} */ e) => {
      // 229: Safari's Enter that ends a composition says isComposing false
      if (e.key !== "Enter" || e.shiftKey || e.isComposing || e.keyCode === 229) return;
      e.preventDefault();
      if (!e.repeat) requests.ask(box.value);
    },
  });
  const go = h("button", { class: "ask-go btn", type: "button", onclick: () => { requests.ask(box.value); } }, "Ask");
  const stop = h("button", { class: "ask-stop btn", type: "button", onclick: () => requests.stop() }, "Stop");
  const thinking = h("span", { class: "ask-state dim", role: "status" }, "Thinking…");
  const form = h("div", { class: "ask-form" }, box, go, stop, thinking);
  const root = h("section", { class: "ask", "aria-label": "Ask Claude", "data-own-keys": "" }, log, form);

  /** What of the request is drawn: which one, how many of its steps, and whether its end has been seen. */
  const drawn = { id: 0, steps: 0, ended: false };

  /** @param {RequestsState["request"]} request */
  function drawLog(request) {
    log.hidden = !request;
    if (!request) return;
    const follow = log.scrollHeight - log.scrollTop - log.clientHeight < 8;
    if (request.id !== drawn.id) {
      Object.assign(drawn, { id: request.id, steps: 0, ended: false });
      steps.replaceChildren();
    }
    // only added to, so a step a person has opened stays open
    for (; drawn.steps < request.steps.length; drawn.steps += 1) steps.append(stepView(request.steps[drawn.steps], drawn.steps + 1));
    setText(words, request.words);
    setText(answer, request.answer);
    answer.hidden = !request.answer;
    const said = [request.notice, request.truncated ? "The answer was cut short: ask for less at a time." : null].filter(Boolean).join(" ");
    setText(note, said);
    note.hidden = !said;
    undo.hidden = !(request.canUndo || request.undoing || request.undone);
    undoButton.hidden = request.undone;
    undoButton.disabled = request.undoing;
    done.hidden = !request.undone;
    setText(why, request.undoWhy ?? "");
    why.hidden = !request.undoWhy;
    if (follow) log.scrollTop = log.scrollHeight;
    if (request.phase === "done" && !drawn.ended) {
      drawn.ended = true;
      // a draft typed meanwhile is the person's
      if (box.value.trim() === request.words) box.value = "";
    }
  }

  const room = () => document.documentElement.style.setProperty(ROOM, `${root.hidden ? 0 : root.offsetHeight}px`);
  function draw() {
    const { shown, gone, canAsk, request } = requests.state;
    const running = request?.phase === "running";
    root.hidden = !shown;
    form.hidden = gone;
    drawLog(request);
    go.disabled = !canAsk;
    stop.hidden = !running;
    thinking.hidden = !running;
    room();
  }

  const requests = createRequests({ core, env, sample, readme, onChange: draw });
  parent.append(root);
  // a step opened, the box resized or the window narrowed changes the height with no change of the request's
  const watch = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(room);
  watch?.observe(root, { box: "border-box" });
  draw();

  return {
    element: root,
    dispose() {
      watch?.disconnect();
      requests.dispose();
      root.remove();
      document.documentElement.style.setProperty(ROOM, "0px");
    },
  };
}

/**
 * The panel on `parent`, or null where there is no `sample` to ask with.
 * @param {{ claude: unknown, parent: any, core: Core, env: LoadEnv, readme: () => Promise<string> }} given
 */
export async function mountAsk({ claude, ...given }) {
  const sample = await findSample(claude);
  return sample ? createAskPanel({ ...given, sample }) : null;
}
